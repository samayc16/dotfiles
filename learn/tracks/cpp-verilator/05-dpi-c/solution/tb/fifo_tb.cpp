// The FIFO testbench: seeded constrained-random stimulus, checked against the golden model on
// every cycle, until functional coverage closes. Run with +seed=N (+trace=wave.fst for waves).
#include <charconv>
#include <cstdint>
#include <print>
#include <string>
#include <string_view>
#include <Vfifo.h>
#include <vtb/coverage.hpp>
#include <vtb/fifo_model.hpp>
#include <vtb/random.hpp>
#include <vtb/scoreboard.hpp>
#include <vtb/sim.hpp>

#if !defined(VTB_FIFO_DEPTH) || !defined(VTB_FIFO_WIDTH)
#error "build with -DVTB_FIFO_DEPTH=<n> -DVTB_FIFO_WIDTH=<w>, the same values as -GDEPTH and -GW"
#endif
static_assert(VTB_FIFO_WIDTH == 8, "this testbench drives an 8-bit FIFO");

#include "fifo_stimulus.hpp"
#include "fifo_view.hpp"

namespace {

// +seed=N: decimal, or hex with 0x. Default 1.
std::uint64_t seed_from(int argc, char** argv) {
    auto text = vtb::plusarg(argc, argv, "seed=");
    if (!text) return 1;
    std::string_view s = *text;
    int base = 10;
    if (s.starts_with("0x") || s.starts_with("0X")) {
        s.remove_prefix(2);
        base = 16;
    }
    std::uint64_t v = 1;
    std::from_chars(s.data(), s.data() + s.size(), v, base);
    return v;
}

constexpr std::uint64_t max_cycles = 20'000;
constexpr int phase_cycles = 200;

}  // namespace

int main(int argc, char** argv) {
    vtb::SimOptions opt;
    opt.argc = argc;
    opt.argv = argv;
    if (auto path = vtb::plusarg(argc, argv, "trace=")) opt.trace_path = std::string{*path};
    vtb::Sim<Vfifo> sim{opt};
    FifoModel model;
    vtb::Scoreboard sb{model, sim.dut()};
    vtb::Rng rng{seed_from(argc, argv)};
    vtb::Coverage<FifoSample> cov;
    add_fifo_bins(cov, VTB_FIFO_DEPTH);
    sim.reset();

    // Fill-heavy, drain-heavy, balanced, and everything at once: each phase visits a corner.
    const Mix phases[] = {{80, 20}, {20, 80}, {50, 50}, {100, 100}, {70, 70}};
    std::uint64_t hash = 0xcbf29ce484222325;
    std::uint64_t cycles = 0;
    while (!cov.closed() && cycles < max_cycles && sb.mismatches() == 0) {
        const Mix& gen = phases[(cycles / phase_cycles) % std::size(phases)];
        // Unwritten memory reads 0 in Verilator, so a 0 that was never written can't hide a
        // read of a stale slot.
        auto in = vtb::randomize_with<FifoIn>(
            rng, [&](vtb::Rng& r) { return gen.next(r); }, [](const FifoIn& t) { return t.din != 0; });
        if (!in) {
            std::println("randomize failed: {}", in.error());
            return 1;
        }
        sim->push = in->push;
        sim->pop = in->pop;
        sim->din = in->din;
        sim.settle();
        sb.check(sim.cycle());
        cov.sample({model.size(), in->push, in->pop});
        (void)model.step(in->push, in->din, in->pop);
        sim.tick();
        const std::uint64_t v = std::uint64_t{in->push} | std::uint64_t{in->pop} << 1 |
                                std::uint64_t{in->din} << 2;
        hash = (hash ^ v) * 0x100000001b3;
        ++cycles;
    }
    sim.settle();
    if (sb.mismatches() == 0) sb.check(sim.cycle());

    std::println("seed {} cycles {} stimulus hash {:#018x}", rng.seed(), cycles, hash);
    std::print("{}{}", cov.report(), sb.report());
    return sb.passed() && cov.closed() && !sim.failed() ? 0 : 1;
}
