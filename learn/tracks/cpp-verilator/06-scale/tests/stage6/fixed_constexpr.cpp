// Stage 6: the Fixed cases again, run by the compiler.
#include <cstdio>
#include "fixed_cases.hpp"
static_assert(cases::sizes());
static_assert(cases::rounding());
static_assert(cases::saturation());
static_assert(cases::product());
static_assert(cases::casts());
static_assert(cases::ordering());
int main() {
    std::puts("  ✓ every Fixed case also holds in constant evaluation");
    return 0;
}
