// Stage 6: every Q2.6 pair, and the formatter.
#include <algorithm>
#include <cstdint>
#include <format>
#include <string>
#include <string_view>
#include <vtb/fixed.hpp>
#include "check.hpp"

using Q = vtb::Fixed<2, 6>;

int exhaustive() {
    int bad_mul = 0, bad_add = 0, bad_sub = 0;
    for (int x = -128; x <= 127; ++x)
        for (int y = -128; y <= 127; ++y) {
            const Q a = Q::from_raw(x), b = Q::from_raw(y);
            if ((a * b).raw() != x * y) ++bad_mul;
            if ((a + b).raw() != std::clamp(x + y, -128, 127)) ++bad_add;
            if ((a - b).raw() != std::clamp(x - y, -128, 127)) ++bad_sub;
        }
    CHECK(bad_mul == 0, std::format("{} of 65536 products are not exact", bad_mul));
    CHECK(bad_add == 0, std::format("{} of 65536 sums don't saturate correctly", bad_add));
    CHECK(bad_sub == 0, std::format("{} of 65536 differences don't saturate correctly", bad_sub));
    return check_finish();
}

int format() {
    CHECK_EQ(std::format("{}", Q::from_double(-0.5)), std::string{"-0.5 (Q2.6 raw -32)"});
    CHECK_EQ(std::format("{}", vtb::Fixed<4, 12>::from_raw(16384)), std::string{"4 (Q4.12 raw 16384)"});
    CHECK_EQ(std::format("{}", Q::from_raw(127)), std::string{"1.984375 (Q2.6 raw 127)"});
    return check_finish();
}

int main(int argc, char** argv) {
    const std::string_view which = argc > 1 ? argv[1] : "";
    if (which == "exhaustive") return exhaustive();
    if (which == "format") return format();
    return 2;
}
