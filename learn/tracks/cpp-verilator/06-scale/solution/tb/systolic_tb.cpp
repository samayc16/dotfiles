// The systolic array against the matmul model, J independent jobs on J threads.
//   systolic_tb [+jobs=J] [+matrices=M] [+seed=S]
// Job j runs seed S + j on its own VerilatedContext: nothing is shared, so nothing is locked.
#include <charconv>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <mdspan>
#include <memory>
#include <print>
#include <string>
#include <string_view>
#include <thread>
#include <vector>
#include <Vsystolic.h>
#include <vtb/fixed.hpp>
#include <vtb/matmul.hpp>
#include <vtb/random.hpp>
#include <vtb/sim.hpp>
#include "ports.hpp"

#ifndef VTB_N
#error "build with -DVTB_N=<n>, the same value as -GN"
#endif

namespace {

constexpr std::size_t N = VTB_N, DW = 8, AW = 16;
using In = vtb::Fixed<2, 6>;    // DW bits
using Acc = vtb::Fixed<4, 12>;  // AW bits
static_assert(In::width == DW && Acc::width == AW);

struct Result {
    std::uint64_t matrices = 0, cycles = 0, mismatches = 0, errors = 0;
    unsigned threads = 0;
};

std::uint64_t plus_number(int argc, char** argv, std::string_view name, std::uint64_t fallback) {
    auto text = vtb::plusarg(argc, argv, name);
    if (!text) return fallback;
    std::uint64_t v = fallback;
    std::from_chars(text->data(), text->data() + text->size(), v);
    return v;
}

Result run(std::uint64_t seed, std::uint64_t matrices, int argc, char** argv) {
    vtb::SimOptions opt;
    opt.argc = argc;
    opt.argv = argv;
    vtb::Sim<Vsystolic> sim{opt};
    vtb::Rng rng{seed};
    Result r;
    r.threads = sim.dut().threads();
    sim.reset(1);
    std::vector<In> a, b;
    std::vector<Acc> c(N * N);
    int reported = 0;
    for (std::uint64_t m = 0; m < matrices; ++m) {
        const std::size_t K = m == 0 ? 1 : 2 * N;
        a.assign(N * K, In{});
        b.assign(K * N, In{});
        const bool extreme = m % 8 == 7;  // only -2.0 and 1.984375: saturation guaranteed
        for (auto* v : {&a, &b})
            for (auto& x : *v)
                x = extreme ? In::from_raw(rng.percent(50) ? -128 : 127)
                            : In::from_raw(static_cast<std::int64_t>(rng.uniform(0, 255)) - 128);
        const vtb::mat<const In, std::layout_right> A(a.data(), N, K), B(b.data(), K, N);
        const vtb::mat<Acc, std::layout_right> C(c.data(), N, N);
        (void)vtb::matmul<In, Acc>(A, B, C);

        sim->clear = 1;
        sim.tick();
        sim->clear = 0;
        for (std::size_t k = 0; k < K; ++k) {
            sim->in_valid = 1;
            sim->in_last = k + 1 == K;
            for (std::size_t i = 0; i < N; ++i)
                vtb::put_field(sim->a_col, i, DW, static_cast<std::uint8_t>(A[i, k].raw()));
            for (std::size_t j = 0; j < N; ++j)
                vtb::put_field(sim->b_row, j, DW, static_cast<std::uint8_t>(B[k, j].raw()));
            sim.tick();
        }
        sim->in_valid = 0;
        sim->in_last = 0;
        std::size_t waited = 0;
        while (!sim->out_valid && waited++ < 4 * N + 8) sim.tick();
        if (!sim->out_valid) {
            std::println("seed {} matrix {}: out_valid never came", seed, m);
            ++r.errors;
            break;
        }
        for (std::size_t i = 0; i < N; ++i)
            for (std::size_t j = 0; j < N; ++j) {
                const auto dut = vtb::sign_extend(vtb::get_field(sim->c, i * N + j, AW), AW);
                const std::int64_t model = C[i, j].raw();
                if (dut == model) continue;
                ++r.mismatches;
                if (reported++ < 3)
                    std::println("seed {} matrix {} c[{}][{}]: dut={} model={}", seed, m, i, j, dut, model);
            }
        ++r.matrices;
    }
    r.cycles = sim.cycle();
    if (sim.failed()) ++r.errors;
    return r;
}

}  // namespace

int main(int argc, char** argv) {
    const auto jobs = plus_number(argc, argv, "jobs=", 1);
    const auto matrices = plus_number(argc, argv, "matrices=", 200);
    const auto seed = plus_number(argc, argv, "seed=", 1);

    std::vector<Result> results(jobs);  // sized before any thread starts; each writes its own
    const auto t0 = std::chrono::steady_clock::now();
    {
        std::vector<std::jthread> pool;
        for (std::uint64_t j = 0; j < jobs; ++j)
            pool.emplace_back([&, j] { results[j] = run(seed + j, matrices, argc, argv); });
    }  // every jthread joins here
    const std::chrono::duration<double> secs = std::chrono::steady_clock::now() - t0;

    Result total;
    for (const auto& r : results) {
        total.matrices += r.matrices;
        total.cycles += r.cycles;
        total.mismatches += r.mismatches;
        total.errors += r.errors;
        total.threads = r.threads;
    }
    std::println("N={} threads={} jobs={} matrices={} cycles={} mismatches={} {:.3f}s {:.0f} kcycles/s",
                 N, total.threads, jobs, total.matrices, total.cycles, total.mismatches, secs.count(),
                 static_cast<double>(total.cycles) / secs.count() / 1e3);
    return total.mismatches == 0 && total.errors == 0 ? 0 : 1;
}
