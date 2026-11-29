// Stage 4: the FIFO's stimulus: one cycle of inputs, a random generator, and the coverage
// model. Replace every TODO.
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
        (void)rng;
        return {};  // TODO
    }
};

// TODO: the cross of count 0..depth with the operation: bins named "count=<c> push",
// "count=<c> pop" and "count=<c> both". Idle edges aren't binned.
inline void add_fifo_bins(vtb::Coverage<FifoSample>& cov, std::size_t depth) {
    (void)cov, (void)depth;
}
