// The FIFO's stimulus: one cycle of inputs, a random generator, and the coverage model.
#pragma once
#include <cstddef>
#include <cstdint>
#include <format>
#include <vtb/coverage.hpp>
#include <vtb/random.hpp>

struct FifoIn {
    bool push, pop;
    std::uint8_t din;
};

struct FifoSample {  // count is the state before the edge
    std::size_t count;
    bool push, pop;
};

// A Generator: push and pop with fixed percentages, any din.
struct Mix {
    using value_type = FifoIn;
    unsigned push_pct, pop_pct;
    FifoIn next(vtb::Rng& rng) const {
        const bool push = rng.percent(push_pct);
        const bool pop = rng.percent(pop_pct);
        return {push, pop, static_cast<std::uint8_t>(rng.uniform(0, 255))};
    }
};
static_assert(vtb::Generator<Mix>);

// The cross of occupancy (0..depth) with the operation on that edge. Idle edges aren't binned.
inline void add_fifo_bins(vtb::Coverage<FifoSample>& cov, std::size_t depth) {
    for (std::size_t c = 0; c <= depth; ++c) {
        cov.bin(std::format("count={} push", c),
                [c](const FifoSample& s) { return s.count == c && s.push && !s.pop; });
        cov.bin(std::format("count={} pop", c),
                [c](const FifoSample& s) { return s.count == c && !s.push && s.pop; });
        cov.bin(std::format("count={} both", c),
                [c](const FifoSample& s) { return s.count == c && s.push && s.pop; });
    }
}
