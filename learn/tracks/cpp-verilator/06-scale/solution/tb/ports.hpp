// Fields of a Verilated port. Ports up to 64 bits are plain unsigned integers; wider ports are
// VlWide<Words>: 32-bit words, least significant first. Field `index` of `width` bits occupies
// bits [index*width + width-1 : index*width], and may straddle two words.
#pragma once
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <verilated.h>

namespace vtb {

namespace detail {
template <class P>
constexpr std::uint64_t get_bit(const P& port, std::size_t bit) {
    if constexpr (std::unsigned_integral<P>) return (static_cast<std::uint64_t>(port) >> bit) & 1u;
    else return (port[bit / 32] >> (bit % 32)) & 1u;
}
template <class P>
constexpr void put_bit(P& port, std::size_t bit, std::uint64_t one) {
    if constexpr (std::unsigned_integral<P>) {
        const P mask = static_cast<P>(P{1} << bit);
        port = static_cast<P>(one ? (port | mask) : (port & ~mask));
    } else {
        const std::uint32_t mask = std::uint32_t{1} << (bit % 32);
        port[bit / 32] = one ? (port[bit / 32] | mask) : (port[bit / 32] & ~mask);
    }
}
}  // namespace detail

template <class Port>
void put_field(Port& port, std::size_t index, std::size_t width, std::uint64_t value) {
    for (std::size_t b = 0; b < width; ++b) detail::put_bit(port, index * width + b, (value >> b) & 1u);
}

template <class Port>
std::uint64_t get_field(const Port& port, std::size_t index, std::size_t width) {
    std::uint64_t v = 0;
    for (std::size_t b = 0; b < width; ++b) v |= detail::get_bit(port, index * width + b) << b;
    return v;
}

constexpr std::int64_t sign_extend(std::uint64_t v, std::size_t width) {
    return static_cast<std::int64_t>(v << (64 - width)) >> (64 - width);
}

}  // namespace vtb
