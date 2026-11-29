// Stage 3: what the scoreboard compares for the FIFO. Replace every TODO.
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

    // TODO: compare dout only when the FIFO isn't empty: it's a don't-care while empty.
    bool operator==(const FifoView&) const = default;
};

template <>
struct std::formatter<FifoView> {
    constexpr auto parse(std::format_parse_context& ctx) { return ctx.begin(); }
    // Take the context as auto&: std::formattable checks other context types too.
    auto format(const FifoView& v, auto& ctx) const {
        (void)v;
        // TODO: {count=2 full=0 empty=0 dout=0x17}, with dout=-- while empty
        return std::format_to(ctx.out(), "TODO");
    }
};

using FifoModel = vtb::Fifo<std::uint8_t, VTB_FIFO_DEPTH>;

// TODO: vtb::Scoreboard won't find this overload where it is: argument-dependent lookup
// searches the namespace of the argument's type. Move it there (the README explains).
inline FifoView observe(const FifoModel& m) {
    (void)m;
    return {};  // TODO
}

inline FifoView observe(const Vfifo& d) {
    (void)d;
    return {};  // TODO: full, empty, count and dout of the Verilated model
}
