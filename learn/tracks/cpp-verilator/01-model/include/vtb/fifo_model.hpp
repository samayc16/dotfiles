// Stage 1: the golden model of the synchronous FIFO. Replace every TODO; the stage README
// has the rules (README.md in the workspace, <leader>lr in nvim).
#pragma once
#include <array>
#include <concepts>
#include <cstddef>
#include <optional>

namespace vtb {

// TODO: T must be copyable and default-constructible (std::semiregular) and comparable
// with == (std::equality_comparable).
template <class T>
concept FifoElement = true;

struct Step {
    bool pushed;  // this edge wrote din
    bool popped;  // this edge dropped the oldest entry
    bool operator==(const Step&) const = default;
};

template <FifoElement T, std::size_t Depth>
class Fifo {
    // TODO: reject Depth == 0 with a static_assert and your own message.

public:
    using value_type = T;
    static constexpr std::size_t depth = Depth;

    // false, and no change, when full
    constexpr bool push(const T& v) {
        (void)v;
        return false;  // TODO
    }

    // std::nullopt when empty
    constexpr std::optional<T> pop() {
        return std::nullopt;  // TODO
    }

    // the oldest entry: the RTL's dout
    constexpr std::optional<T> front() const {
        return std::nullopt;  // TODO
    }

    // One rising edge: decide push and pop from the state BEFORE the edge, then apply both.
    constexpr Step step(bool push, const T& din, bool pop) {
        (void)push, (void)din, (void)pop;
        return {false, false};  // TODO
    }

    constexpr void reset() {}  // TODO
    constexpr std::size_t size() const { return 0; }  // TODO
    constexpr bool empty() const { return true; }  // TODO
    constexpr bool full() const { return false; }  // TODO

private:
    // TODO: a std::array<T, Depth> ring buffer plus the indices you need.
};

}  // namespace vtb
