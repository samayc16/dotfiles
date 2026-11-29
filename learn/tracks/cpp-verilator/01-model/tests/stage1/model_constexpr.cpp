// Stage 1: the same cases, run by the compiler. A failure is a build error naming the case.
#include <cstdio>
#include "model_cases.hpp"

static_assert(cases::order<1>());
static_assert(cases::order<2>());
static_assert(cases::order<3>());
static_assert(cases::order<5>());
static_assert(cases::order<8>());
static_assert(cases::wraps());
static_assert(cases::both_when_full());
static_assert(cases::both_when_empty());
static_assert(cases::both_in_between());
static_assert(cases::idle_step());
static_assert(cases::reset_empties());
static_assert(cases::wide_beats());

int main() {
    std::puts("  ✓ every case also holds in constant evaluation");
    return 0;
}
