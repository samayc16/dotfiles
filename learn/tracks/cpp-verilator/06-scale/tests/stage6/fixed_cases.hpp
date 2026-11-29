// The stage 6 Fixed cases, as constexpr functions: fixed_static runs them at run time,
// fixed_constexpr inside the compiler.
#pragma once
#include <cstdint>
#include <type_traits>
#include <vtb/fixed.hpp>

namespace cases {
using Q = vtb::Fixed<2, 6>;
using P = vtb::Fixed<4, 12>;

constexpr bool sizes() {
    return sizeof(vtb::Fixed<2, 6>) == 1 && sizeof(vtb::Fixed<4, 12>) == 2 &&
           sizeof(vtb::Fixed<12, 12>) == 4 && sizeof(vtb::Fixed<20, 20>) == 8 &&
           Q::width == 8 && Q::int_bits == 2 && Q::frac_bits == 6 && Q::raw_max == 127 &&
           Q::raw_min == -128;
}
constexpr bool rounding() {  // half an LSB rounds away from zero; a quarter rounds to zero
    return Q::from_double(0.0078125).raw() == 1 && Q::from_double(-0.0078125).raw() == -1 &&
           Q::from_double(0.00390625).raw() == 0 && Q::from_double(-0.75).raw() == -48 &&
           Q::from_raw(-32).to_double() == -0.5;
}
constexpr bool saturation() {
    return Q::from_double(5.0).raw() == 127 && Q::from_double(-5.0).raw() == -128 &&
           Q::from_raw(1000).raw() == 127 && Q::from_raw(-1000).raw() == -128 &&
           (Q::from_double(1.5) + Q::from_double(1.5)).raw() == 127 &&
           (Q::from_double(-1.5) - Q::from_double(1.5)).raw() == -128 &&
           (Q::from_double(0.5) + Q::from_double(0.25)).raw() == 48;
}
constexpr bool product() {
    using R = decltype(Q{} * Q{});
    return std::is_same_v<R, P> &&
           std::is_same_v<decltype(Q{} * vtb::Fixed<3, 1>{}), vtb::Fixed<5, 7>> &&
           (Q::from_double(-2.0) * Q::from_double(-2.0)).raw() == 16384 &&
           (Q::from_double(-0.5) * Q::from_double(0.75)).raw() == -1536;
}
constexpr bool casts() {
    using N6 = vtb::Fixed<4, 6>;
    return vtb::fixed_cast<N6>(P::from_raw(-1)).raw() == -1 &&   // toward minus infinity
           vtb::fixed_cast<N6>(P::from_raw(127)).raw() == 1 &&   // 127 >> 6
           vtb::fixed_cast<Q>(P::from_double(5.0)).raw() == 127 &&  // saturates
           vtb::fixed_cast<P>(Q::from_raw(-37)).raw() == -37 * 64 &&  // widens exactly
           vtb::fixed_cast<vtb::Fixed<2, 14>>(Q::from_raw(127)).raw() == 127 * 256;
}
constexpr bool ordering() {
    const Q a = Q::from_double(0.5), b = Q::from_double(0.75);
    return a < b && b > a && a == Q::from_raw(32) && a != b && a <= a && b >= a && Q{} == Q::from_raw(0);
}
}  // namespace cases
