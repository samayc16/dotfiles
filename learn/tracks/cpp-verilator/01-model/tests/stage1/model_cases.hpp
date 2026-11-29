// The stage 1 cases, as constexpr functions: model_static runs them at run time (one line
// each), model_constexpr runs the same functions inside the compiler.
#pragma once
#include <array>
#include <cstddef>
#include <cstdint>
#include <vtb/fifo_model.hpp>

namespace cases {

// Fill past full, then drain: first in, first out, and the extra pushes are refused.
template <std::size_t D>
constexpr bool order() {
    vtb::Fifo<int, D> f;
    for (int i = 0; i < static_cast<int>(D) + 2; ++i) {
        const bool took = f.push(100 + i);
        if (took != (i < static_cast<int>(D))) return false;
    }
    if (!f.full() || f.size() != D || f.front() != 100) return false;
    for (int i = 0; i < static_cast<int>(D); ++i)
        if (f.pop() != 100 + i) return false;
    return f.empty() && !f.pop().has_value() && !f.front().has_value();
}

// 100 steps at depth 3: the ring wraps many times and keeps its order.
constexpr bool wraps() {
    vtb::Fifo<std::uint8_t, 3> f;
    std::uint8_t next_in = 0, next_out = 0;
    for (int i = 0; i < 100; ++i) {
        const bool push = i % 3 != 2, pop = i % 2 == 1;
        const auto before = f.front();
        const auto s = f.step(push, next_in, pop);
        if (s.popped && before != next_out++) return false;
        if (s.pushed) ++next_in;
    }
    return f.size() == static_cast<std::size_t>(next_in - next_out);
}

// Push and pop together on a full FIFO: pops, does not push.
constexpr bool both_when_full() {
    vtb::Fifo<int, 2> f;
    (void)f.push(10);
    (void)f.push(11);
    const auto s = f.step(true, 12, true);
    return s == vtb::Step{false, true} && f.size() == 1 && f.front() == 11;
}

// Push and pop together on an empty FIFO: pushes, does not pop.
constexpr bool both_when_empty() {
    vtb::Fifo<int, 2> f;
    const auto s = f.step(true, 7, true);
    return s == vtb::Step{true, false} && f.size() == 1 && f.front() == 7;
}

// Push and pop together in between: both happen, the size stays, front moves on.
constexpr bool both_in_between() {
    vtb::Fifo<int, 3> f;
    (void)f.push(1);
    (void)f.push(2);
    const auto s = f.step(true, 3, true);
    return s == vtb::Step{true, true} && f.size() == 2 && f.front() == 2;
}

// step() without push or pop changes nothing.
constexpr bool idle_step() {
    vtb::Fifo<int, 2> f;
    (void)f.push(5);
    const auto s = f.step(false, 9, false);
    return s == vtb::Step{false, false} && f.size() == 1 && f.front() == 5;
}

// reset() empties, and no old entry comes back.
constexpr bool reset_empties() {
    vtb::Fifo<int, 3> f;
    (void)f.push(1);
    (void)f.push(2);
    f.reset();
    if (!f.empty() || f.pop().has_value()) return false;
    (void)f.push(3);
    return f.size() == 1 && f.front() == 3;
}

// A 128-bit beat as the element type.
constexpr bool wide_beats() {
    using Beat = std::array<std::uint32_t, 4>;
    vtb::Fifo<Beat, 2> f;
    (void)f.push(Beat{1, 2, 3, 4});
    return f.front() == Beat{1, 2, 3, 4} && f.pop() == Beat{1, 2, 3, 4} && f.empty();
}

}  // namespace cases
