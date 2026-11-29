// Stage 6: the systolic array against the matmul model, J independent jobs on J threads.
//   systolic_tb [+jobs=J] [+matrices=M] [+seed=S]
// The stage README has the stimulus, the output lines and the exit status. Replace the TODOs.
#include <cstdint>
#include <print>
#include <Vsystolic.h>
#include <vtb/fixed.hpp>
#include <vtb/matmul.hpp>
#include <vtb/random.hpp>
#include <vtb/sim.hpp>
#include "ports.hpp"

#ifndef VTB_N
#error "build with -DVTB_N=<n>, the same value as -GN"
#endif

int main(int argc, char** argv) {
    // TODO: +jobs, +matrices, +seed; one Sim<Vsystolic> and one Rng per job, each on its own
    // std::jthread; drive K beats per matrix, wait for out_valid, compare all N*N results.
    vtb::SimOptions opt;
    opt.argc = argc;
    opt.argv = argv;
    vtb::Sim<Vsystolic> sim{opt};
    sim.reset(1);
    std::println("TODO: systolic_tb is not written yet");
    return 1;
}
