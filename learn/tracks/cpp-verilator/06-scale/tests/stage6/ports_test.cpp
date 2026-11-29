// Stage 6: fields of integer and VlWide ports.
#include <cstdint>
#include <verilated.h>
#include "check.hpp"
#include "ports.hpp"

int main() {
    QData q = 0;
    vtb::put_field(q, 2, 8, 0xab);
    CHECK_EQ(q, QData{0xab0000});
    vtb::put_field(q, 7, 8, 0x80);
    CHECK_EQ(vtb::get_field(q, 7, 8), std::uint64_t{0x80});
    CHECK_EQ(vtb::get_field(q, 2, 8), std::uint64_t{0xab});
    vtb::put_field(q, 2, 8, 0x01);
    CHECK_EQ(q, QData{0x8000000000010000});

    IData i32 = 0xffffffff;
    vtb::put_field(i32, 1, 8, 0);
    CHECK_EQ(i32, IData{0xffff00ff});

    VlWide<12> w{};
    for (int k = 0; k < 12; ++k) w[k] = 0;
    vtb::put_field(w, 5, 16, 0xbeef);  // bits 95:80, the upper half of word 2
    CHECK_EQ(w[2], EData{0xbeef0000});
    CHECK_EQ(vtb::get_field(w, 5, 16), std::uint64_t{0xbeef});
    vtb::put_field(w, 1, 24, 0x123456);  // bits 47:24: straddles words 0 and 1
    CHECK_EQ(w[0], EData{0x56000000});
    CHECK_EQ(w[1], EData{0x00001234});
    CHECK_EQ(vtb::get_field(w, 1, 24), std::uint64_t{0x123456});
    vtb::put_field(w, 15, 24, 0xffffff);  // the top field, bits 383:360
    CHECK_EQ(w[11], EData{0xffffff00});
    CHECK_EQ(vtb::get_field(w, 5, 16), std::uint64_t{0xbeef});

    CHECK_EQ(vtb::sign_extend(0x8000, 16), std::int64_t{-32768});
    CHECK_EQ(vtb::sign_extend(0x7fff, 16), std::int64_t{32767});
    CHECK_EQ(vtb::sign_extend(0xffffff, 24), std::int64_t{-1});
    CHECK_EQ(vtb::sign_extend(0x3, 2), std::int64_t{-1});
    return check_finish();
}
