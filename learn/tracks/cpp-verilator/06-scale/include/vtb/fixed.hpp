// Stage 6: Fixed<IntBits, FracBits>, a signed two's complement number, IntBits (sign
// included) plus FracBits wide, binary point implied. Replace every TODO; the stage README
// has the rules.
#pragma once
#include <compare>
#include <cstdint>
#include <format>
#include <type_traits>

namespace vtb {

template <int IntBits, int FracBits>
class Fixed {
    // TODO: static_assert IntBits >= 1, FracBits >= 0 and IntBits + FracBits <= 63.

public:
    static constexpr int int_bits = IntBits;
    static constexpr int frac_bits = FracBits;
    static constexpr int width = IntBits + FracBits;
    // TODO: the smallest of std::int8_t, int16_t, int32_t, int64_t that holds width bits
    // (std::conditional_t).
    using raw_type = std::int64_t;
    // TODO: 2^(width-1) - 1 and -2^(width-1)
    static constexpr std::int64_t raw_max = 0;
    static constexpr std::int64_t raw_min = 0;

    constexpr Fixed() = default;

    // TODO: saturate to [raw_min, raw_max]
    static constexpr Fixed from_raw(std::int64_t r) {
        Fixed f;
        f.raw_ = static_cast<raw_type>(r);
        return f;
    }

    // TODO: scale by 2^FracBits, round half away from zero, saturate. (No std::round:
    // <cmath> isn't constexpr in libc++ yet.)
    static constexpr Fixed from_double(double d) {
        (void)d;
        return Fixed{};
    }

    constexpr raw_type raw() const { return raw_; }
    constexpr double to_double() const { return 0.0; }  // TODO

    // TODO: + and - saturate; * is exact and returns Fixed<IntBits + I2, FracBits + F2>.
    friend constexpr Fixed operator+(Fixed a, Fixed b) {
        (void)b;
        return a;
    }
    friend constexpr Fixed operator-(Fixed a, Fixed b) {
        (void)b;
        return a;
    }
    template <int I2, int F2>
    friend constexpr Fixed<IntBits + I2, FracBits + F2> operator*(Fixed a, Fixed<I2, F2> b) {
        (void)a, (void)b;
        return {};
    }
    friend constexpr auto operator<=>(Fixed, Fixed) = default;

private:
    raw_type raw_ = 0;
};

// TODO: move the binary point: widen exactly; narrow with an arithmetic shift (toward minus
// infinity); then saturate to To.
template <class To, int I, int F>
constexpr To fixed_cast(Fixed<I, F> v) {
    return To::from_raw(v.raw());
}

}  // namespace vtb

// TODO: "-0.5 (Q2.6 raw -32)": the value, the format and the raw integer.
template <int I, int F>
struct std::formatter<vtb::Fixed<I, F>> {
    constexpr auto parse(std::format_parse_context& ctx) { return ctx.begin(); }
    auto format(vtb::Fixed<I, F> v, auto& ctx) const {
        (void)v;
        return std::format_to(ctx.out(), "TODO");
    }
};
