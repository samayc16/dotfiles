// The FIFO testbench: a directed sequence, checked against the golden model on every cycle.
#include <cstdint>
#include <print>
#include <string>
#include <Vfifo.h>
#include <vtb/fifo_model.hpp>
#include <vtb/scoreboard.hpp>
#include <vtb/sim.hpp>

#if !defined(VTB_FIFO_DEPTH) || !defined(VTB_FIFO_WIDTH)
#error "build with -DVTB_FIFO_DEPTH=<n> -DVTB_FIFO_WIDTH=<w>, the same values as -GDEPTH and -GW"
#endif
static_assert(VTB_FIFO_WIDTH == 8, "this testbench drives an 8-bit FIFO");

#include "fifo_view.hpp"

int main(int argc, char** argv) {
    vtb::SimOptions opt;
    opt.argc = argc;
    opt.argv = argv;
    if (auto path = vtb::plusarg(argc, argv, "trace=")) opt.trace_path = std::string{*path};
    vtb::Sim<Vfifo> sim{opt};
    FifoModel model;
    vtb::Scoreboard sb{model, sim.dut()};
    sim.reset();

    std::uint8_t din = 1;  // never repeats within a wrap, and never 0 (unwritten memory reads 0)
    // The lockstep order: drive, settle, compare the pre-edge state, then step both.
    auto cycle = [&](bool push, bool pop) {
        sim->push = push;
        sim->din = din;
        sim->pop = pop;
        sim.settle();
        sb.check(sim.cycle());
        (void)model.step(push, din, pop);
        sim.tick();
        din = static_cast<std::uint8_t>(din % 250 + 1);
    };

    constexpr int depth = VTB_FIFO_DEPTH;
    for (int i = 0; i < 2 * depth; ++i) cycle(true, false);   // fill, then push while full
    cycle(true, true);                                         // push and pop while full
    for (int i = 0; i < 2 * depth; ++i) cycle(false, true);   // drain, then pop while empty
    cycle(true, true);                                         // push and pop while empty
    for (int i = 0; i < 3; ++i) cycle(true, false);
    for (int i = 0; i < 4 * depth; ++i) cycle(true, true);    // in between, several wraps
    for (int i = 0; i < 60; ++i) cycle(i % 3 != 2, i % 2 == 1);
    sim.settle();
    sb.check(sim.cycle());

    std::print("{}", sb.report());
    return sb.passed() && !sim.failed() ? 0 : 1;
}
