// Golden model of the synchronous FIFO: same depth, same edge semantics as rtl/fifo.sv.
#pragma once
#include <array>
#include <concepts>
#include <cstddef>
#include <optional>

namespace vtb {

template <class T>
concept FifoElement = std::semiregular<T> && std::equality_comparable<T>;

struct Step {
    bool pushed;  // this edge wrote din
    bool popped;  // this edge dropped the oldest entry
    bool operator==(const Step&) const = default;
};

template <FifoElement T, std::size_t Depth>
class Fifo {
    static_assert(Depth >= 1, "a FIFO needs at least one entry (Depth >= 1)");

public:
    using value_type = T;
    static constexpr std::size_t depth = Depth;

    constexpr bool push(const T& v) {
        if (full()) return false;
        buf_[(head_ + count_) % Depth] = v;
        ++count_;
        return true;
    }

    constexpr std::optional<T> pop() {
        if (empty()) return std::nullopt;
        T v = buf_[head_];
        head_ = (head_ + 1) % Depth;
        --count_;
        return v;
    }

    constexpr std::optional<T> front() const {
        if (empty()) return std::nullopt;
        return buf_[head_];
    }

    // Both decisions use the state before the edge, as the RTL does.
    constexpr Step step(bool push_req, const T& din, bool pop_req) {
        const Step s{push_req && !full(), pop_req && !empty()};
        if (s.popped) (void)pop();
        if (s.pushed) (void)push(din);
        return s;
    }

    constexpr void reset() { head_ = count_ = 0; }
    constexpr std::size_t size() const { return count_; }
    constexpr bool empty() const { return count_ == 0; }
    constexpr bool full() const { return count_ == Depth; }

private:
    std::array<T, Depth> buf_{};
    std::size_t head_ = 0;
    std::size_t count_ = 0;
};

}  // namespace vtb
