// Stage 6: Fixed's behaviour, one line per case.
#include "check.hpp"
#include "fixed_cases.hpp"
int main() {
    CHECK(cases::sizes(), "raw_type is the smallest of int8/16/32/64_t; width, raw_max, raw_min");
    CHECK(cases::rounding(), "from_double rounds half away from zero");
    CHECK(cases::saturation(), "from_double, from_raw, + and - saturate to the format");
    CHECK(cases::product(), "Fixed<I1,F1> * Fixed<I2,F2> is an exact Fixed<I1+I2, F1+F2>");
    CHECK(cases::casts(), "fixed_cast: narrow toward minus infinity, saturate, widen exactly");
    CHECK(cases::ordering(), "<=> orders by value");
    return check_finish();
}
