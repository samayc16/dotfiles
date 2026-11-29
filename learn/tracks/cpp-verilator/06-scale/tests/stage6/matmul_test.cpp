// Stage 6: the matmul model over mdspan views.
#include <array>
#include <cstddef>
#include <cstdint>
#include <format>
#include <mdspan>
#include <string>
#include <vtb/fixed.hpp>
#include <vtb/matmul.hpp>
#include "check.hpp"

using In = vtb::Fixed<2, 6>;
using Acc = vtb::Fixed<4, 12>;
using vtb::mat;
using RM = std::layout_right;

std::string raws(const Acc* c, std::size_t n) {
    std::string s;
    for (std::size_t i = 0; i < n; ++i) s += std::format("{}{}", i ? " " : "", c[i].raw());
    return s;
}

int main() {
    // identity times B is B, in the accumulator's format
    std::array<In, 9> id{}, b{};
    for (std::size_t i = 0; i < 3; ++i) id[i * 3 + i] = In::from_double(1.0);
    for (std::size_t i = 0; i < 9; ++i) b[i] = In::from_raw(static_cast<std::int64_t>(i * 29 % 256) - 128);
    std::array<Acc, 9> c{};
    auto r = vtb::matmul<In, Acc>(mat<const In, RM>(id.data(), 3, 3), mat<const In, RM>(b.data(), 3, 3),
                                  mat<Acc, RM>(c.data(), 3, 3));
    bool same = r.has_value();
    for (std::size_t i = 0; i < 9; ++i) same = same && c[i].raw() == b[i].raw() * 64;
    CHECK(same, "I * B == B");

    // a known 2x3 by 3x2 product
    const std::array<In, 6> a2{In::from_double(0), In::from_double(0.25), In::from_double(0.5),
                               In::from_double(0.75), In::from_double(1), In::from_double(1.25)};
    const std::array<In, 6> b2{In::from_double(-0.5), In::from_double(-0.375), In::from_double(-0.25),
                               In::from_double(-0.125), In::from_double(0), In::from_double(0.125)};
    std::array<Acc, 4> c2{};
    r = vtb::matmul<In, Acc>(mat<const In, RM>(a2.data(), 2, 3), mat<const In, RM>(b2.data(), 3, 2),
                             mat<Acc, RM>(c2.data(), 2, 2));
    CHECK(r.has_value(), "2x3 by 3x2 is a valid shape");
    CHECK_EQ(raws(c2.data(), 4), std::string{"-256 128 -2560 -1024"});

    // the same B stored column-major
    const std::array<In, 6> b2t{b2[0], b2[2], b2[4], b2[1], b2[3], b2[5]};
    std::array<Acc, 4> c3{};
    r = vtb::matmul<In, Acc>(mat<const In, RM>(a2.data(), 2, 3),
                             mat<const In, std::layout_left>(b2t.data(), 3, 2), mat<Acc, RM>(c3.data(), 2, 2));
    CHECK_EQ(raws(c3.data(), 4), std::string{"-256 128 -2560 -1024"});

    // saturation in the hardware's order: 4.0 + 4.0 saturates, then -3.96875
    const std::array<In, 3> a4{In::from_raw(-128), In::from_raw(-128), In::from_raw(-128)};
    const std::array<In, 3> b4{In::from_raw(-128), In::from_raw(-128), In::from_raw(127)};
    std::array<Acc, 1> c4{};
    r = vtb::matmul<In, Acc>(mat<const In, RM>(a4.data(), 1, 3), mat<const In, RM>(b4.data(), 3, 1),
                             mat<Acc, RM>(c4.data(), 1, 1));
    CHECK_EQ(c4[0].raw(), std::int16_t{16511});

    // a shape mismatch is an error, and leaves c alone
    std::array<Acc, 4> c5{Acc::from_raw(7), Acc::from_raw(7), Acc::from_raw(7), Acc::from_raw(7)};
    r = vtb::matmul<In, Acc>(mat<const In, RM>(a2.data(), 2, 3), mat<const In, RM>(b2.data(), 2, 3),
                             mat<Acc, RM>(c5.data(), 2, 2));
    CHECK(!r, "a 2x3 by 2x3 product must be refused");
    if (!r) CHECK_EQ(r.error(), std::string{"matmul: shape mismatch"});
    CHECK_EQ(raws(c5.data(), 4), std::string{"7 7 7 7"});
    return check_finish();
}
