// Stage 2: a directed test of rtl/fifo.sv, with the expected values written by hand.
// The stage README lists what it must cover and print.
#include <cstdint>
#include <print>
#include <string>
#include <Vfifo.h>
#include <vtb/sim.hpp>

// TODO: #error unless VTB_FIFO_DEPTH and VTB_FIFO_WIDTH are defined (CMake passes them, from
// the same variables as -GDEPTH and -GW), and static_assert(VTB_FIFO_WIDTH == 8).

int main(int argc, char** argv) {
    vtb::SimOptions opt;
    opt.argc = argc;
    opt.argv = argv;
    // TODO: +trace=<path> turns the waveform on (vtb::plusarg).
    vtb::Sim<Vfifo> sim{opt};
    sim.reset();

    // TODO: the directed sequence. On every failed expectation print
    //   cycle <n>: <what>: got <x>, expected <y>
    std::println("TODO: the directed test is not written yet");
    return 1;  // TODO: 0 only if every expectation held and !sim.failed()
}
