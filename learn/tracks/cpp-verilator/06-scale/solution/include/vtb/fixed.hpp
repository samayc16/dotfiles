// Fixed<IntBits, FracBits>: a signed two's complement number, IntBits (sign included) plus
// FracBits wide, binary point implied. + and - saturate; * is exact and returns the wider type.
#pragma once
#include <compare>
#include <cstdint>
#include <format>
#include <type_traits>

namespace vtb {

template <int IntBits, int FracBits>
class Fixed {
    static_assert(IntBits >= 1 && FracBits >= 0 && IntBits + FracBits <= 63,
                  "Fixed needs IntBits >= 1, FracBits >= 0 and at most 63 bits in all");

public:
    static constexpr int int_bits = IntBits;
    static constexpr int frac_bits = FracBits;
    static constexpr int width = IntBits + FracBits;
    using raw_type = std::conditional_t<
        width <= 8, std::int8_t,
        std::conditional_t<width <= 16, std::int16_t,
                           std::conditional_t<width <= 32, std::int32_t, std::int64_t>>>;
    static constexpr std::int64_t raw_max = (std::int64_t{1} << (width - 1)) - 1;
    static constexpr std::int64_t raw_min = -(std::int64_t{1} << (width - 1));

    constexpr Fixed() = default;

    static constexpr Fixed from_raw(std::int64_t r) {
        Fixed f;
        f.raw_ = static_cast<raw_type>(r > raw_max ? raw_max : r < raw_min ? raw_min : r);
        return f;
    }

    // Round half away from zero, then saturate. <cmath> isn't constexpr in libc++ yet.
    static constexpr Fixed from_double(double d) {
        const double scaled = d * static_cast<double>(std::int64_t{1} << FracBits);
        if (scaled >= static_cast<double>(raw_max)) return from_raw(raw_max);
        if (scaled <= static_cast<double>(raw_min)) return from_raw(raw_min);
        return from_raw(static_cast<std::int64_t>(scaled + (scaled < 0 ? -0.5 : 0.5)));
    }

    constexpr raw_type raw() const { return raw_; }
    constexpr double to_double() const {
        return static_cast<double>(raw_) / static_cast<double>(std::int64_t{1} << FracBits);
    }

    // Hidden friends: found only by ADL on Fixed arguments.
    friend constexpr Fixed operator+(Fixed a, Fixed b) { return from_raw(std::int64_t{a.raw_} + b.raw_); }
    friend constexpr Fixed operator-(Fixed a, Fixed b) { return from_raw(std::int64_t{a.raw_} - b.raw_); }
    template <int I2, int F2>
    friend constexpr Fixed<IntBits + I2, FracBits + F2> operator*(Fixed a, Fixed<I2, F2> b) {
        // Exact: |a * b| <= 2^(width + width2 - 2) fits the product's width.
        return Fixed<IntBits + I2, FracBits + F2>::from_raw(std::int64_t{a.raw_} * b.raw());
    }
    friend constexpr auto operator<=>(Fixed, Fixed) = default;

private:
    raw_type raw_ = 0;
};

// Move the binary point: widen exactly; narrow with an arithmetic shift (toward minus
// infinity); then saturate to the target format.
template <class To, int I, int F>
constexpr To fixed_cast(Fixed<I, F> v) {
    const std::int64_t r = v.raw();
    if constexpr (To::frac_bits >= F) {
        const int up = To::frac_bits - F;
        const std::int64_t limit = std::int64_t{1} << (62 - up);
        if (r >= limit) return To::from_raw(To::raw_max);
        if (r < -limit) return To::from_raw(To::raw_min);
        return To::from_raw(r * (std::int64_t{1} << up));
    } else {
        return To::from_raw(r >> (F - To::frac_bits));
    }
}

}  // namespace vtb

template <int I, int F>
struct std::formatter<vtb::Fixed<I, F>> {
    constexpr auto parse(std::format_parse_context& ctx) { return ctx.begin(); }
    auto format(vtb::Fixed<I, F> v, auto& ctx) const {
        return std::format_to(ctx.out(), "{} (Q{}.{} raw {})", v.to_double(), I, F,
                              std::int64_t{v.raw()});
    }
};
