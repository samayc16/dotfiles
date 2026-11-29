// Directed test of rtl/fifo.sv, with expected values written by hand.
#include <cstdint>
#include <format>
#include <print>
#include <string>
#include <Vfifo.h>
#include <vtb/sim.hpp>

#if !defined(VTB_FIFO_DEPTH) || !defined(VTB_FIFO_WIDTH)
#error "build with -DVTB_FIFO_DEPTH=<n> -DVTB_FIFO_WIDTH=<w>, the same values as -GDEPTH and -GW"
#endif
static_assert(VTB_FIFO_WIDTH == 8, "this testbench drives an 8-bit FIFO");

namespace {

constexpr unsigned depth = VTB_FIFO_DEPTH;

class Directed {
public:
    explicit Directed(vtb::Sim<Vfifo>& sim) : sim_{sim} {}

    // One cycle: drive, let the combinational outputs settle, then clock.
    void cycle(bool push, std::uint8_t din, bool pop) {
        sim_->push = push;
        sim_->din = din;
        sim_->pop = pop;
        sim_.tick();
        sim_->push = 0;
        sim_->pop = 0;
        sim_.settle();
    }

    template <class T>
    void expect(const char* what, T got, T want) {
        if (got == want) return;
        ++errors_;
        std::println("cycle {}: {}: got {}, expected {}", sim_.cycle(), what, +got, +want);
    }

    void state(unsigned count, bool full, bool empty) {
        expect("count", static_cast<unsigned>(sim_->count), count);
        expect("full", sim_->full != 0, full);
        expect("empty", sim_->empty != 0, empty);
    }

    int errors() const { return errors_; }

private:
    vtb::Sim<Vfifo>& sim_;
    int errors_ = 0;
};

}  // namespace

int main(int argc, char** argv) {
    vtb::SimOptions opt;
    opt.argc = argc;
    opt.argv = argv;
    if (auto path = vtb::plusarg(argc, argv, "trace=")) opt.trace_path = std::string{*path};
    vtb::Sim<Vfifo> sim{opt};
    Directed t{sim};

    sim.reset();
    t.state(0, false, true);

    // Fill: din = 1, 2, ... until full; dout shows the oldest entry throughout.
    for (unsigned i = 1; i <= depth; ++i) {
        t.cycle(true, static_cast<std::uint8_t>(i), false);
        t.state(i, i == depth, false);
        t.expect("dout", static_cast<unsigned>(sim->dout), 1u);
    }
    t.cycle(true, 0xee, false);  // a push while full changes nothing
    t.state(depth, true, false);

    t.cycle(true, 0xdd, true);  // push and pop while full: pops, doesn't push
    t.state(depth - 1, false, false);
    t.expect("dout", static_cast<unsigned>(sim->dout), 2u);

    // Drain: 2 .. depth come out in order.
    for (unsigned want = 2; want <= depth; ++want) {
        t.expect("dout", static_cast<unsigned>(sim->dout), want);
        t.cycle(false, 0, true);
    }
    t.state(0, false, true);
    t.cycle(false, 0, true);  // a pop while empty changes nothing
    t.state(0, false, true);

    t.cycle(true, 0x42, true);  // push and pop while empty: pushes, doesn't pop
    t.state(1, false, false);
    t.expect("dout", static_cast<unsigned>(sim->dout), 0x42u);

    std::println("directed test: {} error{}", t.errors(), t.errors() == 1 ? "" : "s");
    return t.errors() == 0 && !sim.failed() ? 0 : 1;
}
