// Stage 6: fields of a Verilated port. Ports up to 64 bits are plain unsigned integers; wider
// ones are VlWide<Words>: 32-bit words, least significant first. Field `index` of `width`
// bits occupies bits [index*width + width-1 : index*width] and may straddle two words.
// Replace every TODO.
#pragma once
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <verilated.h>

namespace vtb {

// TODO: one template for both kinds of port (if constexpr on std::unsigned_integral<Port>).
template <class Port>
void put_field(Port& port, std::size_t index, std::size_t width, std::uint64_t value) {
    (void)port, (void)index, (void)width, (void)value;
}

template <class Port>
std::uint64_t get_field(const Port& port, std::size_t index, std::size_t width) {
    (void)port, (void)index, (void)width;
    return 0;  // TODO
}

// TODO: the low `width` bits of v as a signed number.
constexpr std::int64_t sign_extend(std::uint64_t v, std::size_t width) {
    (void)width;
    return static_cast<std::int64_t>(v);
}

}  // namespace vtb
