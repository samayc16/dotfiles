// Stage 1: 200 000 random steps against a std::deque reference, at several depths.
#include <cstdint>
#include <cstdio>
#include <deque>
#include <format>
#include <random>
#include <string>
#include "check.hpp"
#include <vtb/fifo_model.hpp>

template <std::size_t D>
std::string run(std::uint64_t seed, int steps) {
    vtb::Fifo<std::uint32_t, D> f;
    std::deque<std::uint32_t> ref;
    std::mt19937_64 eng{seed};
    for (int i = 0; i < steps; ++i) {
        const auto r = eng();
        const bool push = r & 1, pop = r & 2, reset = (r & 0xfff) == 0xfff;
        const auto din = static_cast<std::uint32_t>(r >> 32);
        if (reset) {
            f.reset();
            ref.clear();
            continue;
        }
        const bool want_push = push && ref.size() < D, want_pop = pop && !ref.empty();
        const auto s = f.step(push, din, pop);
        if (s.pushed != want_push || s.popped != want_pop)
            return std::format("step {}: Step{{{:d}, {:d}}}, expected {{{:d}, {:d}}}", i,
                               s.pushed, s.popped, want_push, want_pop);
        if (want_pop) ref.pop_front();
        if (want_push) ref.push_back(din);
        if (f.size() != ref.size())
            return std::format("step {}: size {}, expected {}", i, f.size(), ref.size());
        const auto front = f.front();
        if (ref.empty() ? front.has_value() : front != ref.front())
            return std::format("step {}: front() is wrong", i);
        if (f.full() != (ref.size() == D) || f.empty() != ref.empty())
            return std::format("step {}: full()/empty() disagree with size", i);
    }
    return {};
}

int main() {
    constexpr int steps = 200'000 / 7;
    const std::string r1 = run<1>(1, steps), r2 = run<2>(2, steps), r3 = run<3>(3, steps),
                      r4 = run<4>(4, steps), r5 = run<5>(5, steps), r8 = run<8>(8, steps),
                      r16 = run<16>(16, steps);
    CHECK(r1.empty(), "depth 1, " + r1);
    CHECK(r2.empty(), "depth 2, " + r2);
    CHECK(r3.empty(), "depth 3, " + r3);
    CHECK(r4.empty(), "depth 4, " + r4);
    CHECK(r5.empty(), "depth 5, " + r5);
    CHECK(r8.empty(), "depth 8, " + r8);
    CHECK(r16.empty(), "depth 16, " + r16);
    return check_finish();
}
