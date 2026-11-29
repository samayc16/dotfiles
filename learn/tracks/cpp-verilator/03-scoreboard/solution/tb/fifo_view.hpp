// What the scoreboard compares for the FIFO: the outputs the specification defines.
#pragma once
#include <cstdint>
#include <format>
#include <string>
#include <Vfifo.h>
#include <vtb/fifo_model.hpp>

struct FifoView {
    bool full, empty;
    unsigned count;
    std::uint8_t dout;  // defined only while !empty

    // dout is a don't-care while the FIFO is empty, so it is compared only when it isn't.
    bool operator==(const FifoView& o) const {
        return full == o.full && empty == o.empty && count == o.count && (empty || dout == o.dout);
    }
};

template <>
struct std::formatter<FifoView> {
    constexpr auto parse(std::format_parse_context& ctx) { return ctx.begin(); }
    // `auto&`, not std::format_context&: std::formattable checks other context types too.
    auto format(const FifoView& v, auto& ctx) const {
        const std::string dout = v.empty ? std::string{"--"} : std::format("{:#04x}", v.dout);
        return std::format_to(ctx.out(), "{{count={} full={:d} empty={:d} dout={}}}", v.count,
                              v.full, v.empty, dout);
    }
};

using FifoModel = vtb::Fifo<std::uint8_t, VTB_FIFO_DEPTH>;

// ADL looks for observe() in the namespace of the argument's type: vtb for the model...
namespace vtb {
inline FifoView observe(const FifoModel& m) {
    return {m.full(), m.empty(), static_cast<unsigned>(m.size()), m.front().value_or(0)};
}
}  // namespace vtb

// ...and the global namespace for the Verilated model.
inline FifoView observe(const Vfifo& d) {
    return {d.full != 0, d.empty != 0, static_cast<unsigned>(d.count), d.dout};
}
