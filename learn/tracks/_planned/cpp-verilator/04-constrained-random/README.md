# Stage 4 · Constrained random until coverage closes

At the end of this stage `fifo_tb +seed=N` drives seeded, constrained-random stimulus, samples
functional coverage every cycle, stops when every bin is hit, reproduces any run from its seed on any
machine, and catches the bug your directed test missed.

## Where this shows up for real

In SystemVerilog this is `randomize() with { ... }`, a `covergroup` and a regression of thousands of
seeds. A C++ testbench needs the same three things without a constraint solver, and gets them in a
few hundred lines because the hard parts are discipline, not algorithms.

The seed is the test case. A regression farm runs a thousand seeds; seed 731 fails on a Linux CI
machine; you rerun seed 731 on a Mac and it must do exactly the same thing, cycle for cycle. The
trap: the C++ random *engines* (`std::mt19937_64`) are specified bit for bit, but the
*distributions* (`std::uniform_int_distribution`) are not. The same engine and seed give the same
raw numbers everywhere and different dice rolls on libc++ and libstdc++. So the testbench maps
engine bits to ranges itself.

Coverage turns "it ran for a while" into a stopping condition: the run ends when every bin you
declared has been hit, or fails with a list of holes. Here the bins cross the FIFO's occupancy with
the operation on that edge. One of those crosses is the condition for the seventh mutant, a FIFO
that loses the written entry when push and pop meet at a count of exactly one. The directed test of
stage 3 almost certainly never produced that state; closing coverage makes it inevitable.

## What you'll learn

- **`<random>` engines versus distributions**: which part is portable, and mapping bits yourself.
- **Seeds from plusargs**: `+seed=N` makes every run a reproducible test case.
- **Constraints as lambdas and a fold expression**: `randomize_with(rng, draw, c1, c2, ...)`.
- **`std::expected`**: unsatisfiable constraints become an error value, not a hang or an exception.
- **A `Generator` concept**: interchangeable stimulus sources without virtual functions.
- **`std::function` for bins**: different lambdas stored side by side in one container.
- **Functional coverage and crosses**: what "done" means, measured.

## Concepts, worked through

**Engines are portable, distributions are not.** One program, two standard libraries:

```cpp
#include <cstdio>
#include <random>
int main() {
    std::mt19937_64 eng{42};
    std::uniform_int_distribution<int> d{0, 99};
    for (int i = 0; i < 8; ++i) std::printf("%d ", d(eng));
    std::mt19937_64 raw{42};
    std::printf("| %llu\n", static_cast<unsigned long long>(raw()));
}
```

`c++` (clang, libc++) prints `86 40 10 78 85 32 0 54 | 13930160852258120406`; `g++-16` (libstdc++)
prints `75 63 75 13 90 9 57 37 | 13930160852258120406`. The raw engine output agrees; the
distribution does not. `lo + eng() % (hi - lo + 1)` is the same everywhere; its bias (the modulo
favours small values by at most span / 2^64) is far below anything a testbench can notice.

**Generators, constraints, `std::expected` and bins.** The example generates bus bursts that must be
word-aligned and must not cross a 4 KB boundary, steers a quarter of them to the edge of a page, and
runs until three coverage bins are hit:

```cpp
#include <algorithm>
#include <concepts>
#include <cstdint>
#include <expected>
#include <functional>
#include <print>
#include <random>
#include <string>
#include <vector>

struct Burst {
    std::uint64_t addr;
    unsigned beats;  // 4-byte beats, 1 to 16
};

template <class G>
concept Generator = requires(G& g, std::mt19937_64& eng) {
    typename G::value_type;
    { g.next(eng) } -> std::same_as<typename G::value_type>;
};

struct AnyBurst {  // unconstrained draws over the whole space
    using value_type = Burst;
    Burst next(std::mt19937_64& eng) { return {eng() % 0x10000, static_cast<unsigned>(1 + eng() % 16)}; }
};
static_assert(Generator<AnyBurst> && !Generator<int>);

// Constraint solving by rejection: draw, test every predicate, retry within a budget.
template <Generator G, class... Cs>
    requires(std::predicate<Cs&, const typename G::value_type&> && ...)
std::expected<typename G::value_type, std::string> randomize(G& gen, std::mt19937_64& eng, Cs... cs) {
    for (int attempt = 0; attempt < 10'000; ++attempt) {
        auto t = gen.next(eng);
        if ((cs(t) && ...)) return t;  // a fold over &&: every constraint holds
    }
    return std::unexpected("no solution in 10000 draws");
}

struct Bin {
    std::string name;
    std::function<bool(const Burst&)> hit;  // type-erased, so different lambdas share one vector
    unsigned hits = 0;
};

int main(int argc, char** argv) {
    std::mt19937_64 eng{argc > 1 ? std::stoull(argv[1]) : 1};
    AnyBurst gen;
    auto aligned = [](const Burst& b) { return b.addr % 4 == 0; };
    auto in_4k = [](const Burst& b) { return b.addr / 4096 == (b.addr + 4 * b.beats - 1) / 4096; };
    auto near_edge = [](const Burst& b) { return b.addr % 4096 >= 4096 - 64; };

    std::vector<Bin> bins{{"single beat", [](const Burst& b) { return b.beats == 1; }},
                          {"16 beats", [](const Burst& b) { return b.beats == 16; }},
                          {"ends at a 4K edge", [](const Burst& b) { return (b.addr + 4 * b.beats) % 4096 == 0; }}};
    int n = 0;
    for (; n < 100'000 && !std::ranges::all_of(bins, [](const Bin& b) { return b.hits > 0; }); ++n) {
        auto b = n % 4 ? randomize(gen, eng, aligned, in_4k) : randomize(gen, eng, aligned, in_4k, near_edge);
        if (!b) { std::println("{}", b.error()); return 1; }
        for (auto& bin : bins) bin.hits += bin.hit(*b);
    }
    std::println("covered after {} bursts:", n);
    for (const auto& bin : bins) std::println("  {:<18} {:>4}", bin.name, bin.hits);
    std::println("contradiction: {}", randomize(gen, eng, aligned, [](const Burst& b) { return b.addr % 2 == 1; }).error());
}
```

`./burst 1` prints `covered after 32 bursts:`, the three bins, then
`contradiction: no solution in 10000 draws`, identically on every run; `./burst 2` closes after 29.

The **`Generator` concept** says what a stimulus source is (a `value_type` and `next(engine)`)
without a base class, so a sequential source and a random one plug into the same `randomize` and
are inlined. **Constraints** are predicates; the pack `Cs... cs` takes any number of lambdas and
`(cs(t) && ...)` expands to `c1(t) && c2(t) && c3(t)`. **Rejection** gives the distribution an SV
solver promises for plain `rand` variables, uniform over legal values when the draws are uniform,
but costs about 1 / P(legal) draws: when constraints are tight, draw from a narrower space instead
(construct, don't filter). **`std::expected<T, E>`** carries either a value or an error; check with
`if (!b)` and read `b.error()`; `*b` on an error is undefined. An unsatisfiable set returns quickly
with a message rather than looping forever. **`std::function`** erases each lambda's distinct type
so the bins live in one `std::vector`; a template parameter cannot, because every lambda has its own
type. The price is an indirect call per sample, irrelevant here.

| tool | role |
|---|---|
| `std::mt19937_64` + your own range mapping | portable, reproducible random bits |
| `template <Generator G>` | any stimulus source, no virtual calls |
| `class... Cs` + `(cs(t) && ...)` | any number of constraints |
| `std::expected<T, std::string>` | a result or a reason |
| `std::function<bool(const S&)>` | heterogeneous bins in one container |

## Your task

New files: `include/vtb/random.hpp`, `include/vtb/coverage.hpp`, `tb/fifo_stimulus.hpp`. Edit
`tb/fifo_tb.cpp`.

```cpp
// include/vtb/random.hpp
namespace vtb {
class Rng {
public:
    explicit Rng(std::uint64_t seed);       // a std::mt19937_64 seeded with `seed`
    std::uint64_t seed() const;
    std::uint64_t bits();                   // the next raw engine output
    std::uint64_t uniform(std::uint64_t lo, std::uint64_t hi);  // lo + bits() % (hi - lo + 1)
    bool percent(unsigned p);               // uniform(0, 99) < p
};

template <class G>
concept Generator = requires(G& g, Rng& rng) {
    typename G::value_type;
    { g.next(rng) } -> std::same_as<typename G::value_type>;
};

inline constexpr int max_draws = 1000;

template <class T, class Draw, class... Cs>
    requires std::is_invocable_r_v<T, Draw&, Rng&> && (std::predicate<Cs&, const T&> && ...)
std::expected<T, std::string> randomize_with(Rng& rng, Draw draw, Cs... constraints);
}  // namespace vtb

// include/vtb/coverage.hpp
namespace vtb {
template <class Sample>
class Coverage {
public:
    Coverage& bin(std::string name, std::function<bool(const Sample&)> hit, std::uint64_t at_least = 1);
    void sample(const Sample& s);           // every bin whose predicate holds counts one hit
    bool closed() const;                    // every bin reached at_least (true with no bins)
    double percent() const;                 // closed bins / bins * 100 (100 with no bins)
    std::string report() const;
};
}  // namespace vtb

// tb/fifo_stimulus.hpp
struct FifoIn { bool push; bool pop; std::uint8_t din; };
struct FifoSample { std::size_t count; bool push; bool pop; };   // count before the edge
struct Mix {                                // a Generator: push and pop with fixed percentages
    using value_type = FifoIn;
    unsigned push_pct, pop_pct;
    FifoIn next(vtb::Rng& rng);
};
void add_fifo_bins(vtb::Coverage<FifoSample>& cov, std::size_t depth);
```

Rules:

1. `uniform(lo, hi)` is exactly `lo + bits() % (hi - lo + 1)`, except that the full range
   `[0, 2^64 - 1]` returns `bits()` (the `+ 1` would wrap to 0), and `lo > hi` throws
   `std::invalid_argument`.
2. `randomize_with` calls `draw(rng)` at most `max_draws` times and returns the first value that
   satisfies every constraint, or `std::unexpected("no solution in 1000 draws")`.
3. `report()`: the first line is `std::format("coverage: {:.1f}% of {} bins\n", percent(), n)`,
   then one line per bin in declaration order,
   `std::format("  {:<28} {:>7} / {}{}\n", name, hits, at_least, closed ? "" : " HOLE")`.
4. `add_fifo_bins` declares the cross of `count` 0 to `depth` with the operation, named
   `count=<c> push`, `count=<c> pop` and `count=<c> both` (18 bins at depth 5; idle cycles are not
   binned). `push` means push without pop.
5. `fifo_tb` takes its seed from `+seed=N` (decimal, or hex with `0x`; default 1), and draws every
   cycle through `randomize_with` with the constraint `din != 0`: unwritten memory reads as 0 in
   Verilator, so a zero never written can't hide a read of a stale slot.
6. Run phases of `Mix` generators of your choice until coverage closes, the scoreboard reports a
   mismatch (stop there, so the failure is at the end of the waveform), or 20 000 cycles pass.
7. Hash the stimulus: start at `0xcbf29ce484222325`, and every cycle
   `h = (h ^ (push | pop << 1 | din << 2)) * 0x100000001b3` (unsigned 64-bit).
8. Print `seed <seed in decimal> cycles <n> stimulus hash 0x<16 hex digits>`, then the coverage
   report, then the scoreboard report. Exit 0 only if the scoreboard passed, coverage closed and
   `!sim.failed()`.

A passing run of the reference (your cycle count and hash will differ with your phases):

```text
seed 7 cycles 209 stimulus hash 0x80cd5c03d126584f
coverage: 100.0% of 18 bins
  count=0 both                       1 / 1
  count=0 push                       1 / 1
  ...
scoreboard: 209 checks, 0 mismatches
```

A bin still open at the end reads `  count=1 both                       0 / 1 HOLE`.

## What the checks test

Stages 1 to 3 run first; the stage-3 mutant checks now run your random testbench with `+seed=1`.

| check (`ctest -R`) | verifies | a failure usually means |
|---|---|---|
| `s4.rng` | `Rng{7}`: the first eight `uniform(0, 99)` are `15 50 78 46 21 28 9 18` (the same with libc++ and libstdc++); a million `uniform(3, 9)` stay in range and hit both ends; `uniform(0, UINT64_MAX)` equals the `bits()` sequence; `uniform(5, 4)` throws; `percent(0)` never, `percent(100)` always | a distribution used; the full-range case divides by zero |
| `s4.randomize` | results satisfy every constraint over 1000 trials; contradictory constraints return the error after exactly `max_draws` draws (counted by the draw lambda); no constraints returns the first draw | the budget ignored, or the loop never ends |
| `s4.generator` | `Generator<Mix>`; a type whose `next` returns `int` is not a `Generator` | `next` returns something other than `value_type` |
| `s4.coverage` | hits, `at_least`, `closed()` and `percent()` with no bins; `report()` text exact for a two-bin example | report columns |
| `s4.fifo_closes` | seeds 1 to 5 on `rtl/fifo.sv`: exit 0, `coverage: 100.0%`, 0 mismatches, at most 20 000 cycles | a phase mix that never reaches `count=5 both` |
| `s4.reproducible` | two runs with `+seed=42` print byte-identical output; `+seed=43` prints a different hash | an unseeded engine, time-based seeding, a distribution |
| `s4.mutant_both_at_one` | the seventh mutant (push and pop at count 1 drop the write) fails with seeds 1, 2 and 3 | bins missing from the cross |
| `s3.mutant_*` | the six stage-3 mutants still fail | a stop condition that hides mismatches |

## Run it by hand

```sh
cmake --build build -j --target fifo_tb
./build/fifo_tb +seed=7
for s in $(seq 1 20); do ./build/fifo_tb +seed=$s | head -1; done      # a tiny regression
cmake -S tests -B build/check -DVTB_STAGE=4 && cmake --build build/check -j --target fifo_tb_bug_both_at_one
./build/check/fifo_tb_bug_both_at_one +seed=1 +trace=bug.fst && surfer bug.fst
```

To rerun a failing seed from a regression log, copy the seed from its first line. Running
`./build/fifo_tb +seed=0x2a` and `+seed=42` must print the same thing.

## When it goes wrong

- **Same seed, different output**: something is unseeded (`std::random_device`, the time), a
  distribution crept in, or the engine is shared between two `Rng`s. `grr` on the engine member shows
  every use.
- **Coverage stuck below 100%**: read the `HOLE` lines. `count=5 both` needs a phase that fills the
  FIFO and then pushes and pops together; `count=0 pop` needs a draining phase.
- **`randomize_with` returns the error**: the constraints contradict each other, or the draw almost
  never satisfies them. Print a few rejected draws.
- **`requires` failure on `randomize_with`**: a constraint takes its argument by non-`const`
  reference, or `draw` doesn't return `T`; the note names it.
- **The mutant passes for seed 2 only**: your stop rule ends the run before the cross closes, or a
  phase never revisits count 1.
- In nvim, `<leader>th` shows what `auto` deduced for `randomize_with`'s result
  (`std::expected<FifoIn, std::string>`); `<leader>db` on the `return std::unexpected` line catches
  the run that gives up.

## Go deeper

- cppreference: `cpp/numeric/random.html` (the "random number engines" versus "distributions"
  sections), `cpp/numeric/random/mersenne_twister_engine.html` (the 10000th value of `mt19937` is
  required to be 4123659995; this machine agrees), `cpp/numeric/random/uniform_int_distribution.html`,
  `cpp/utility/expected.html`, `cpp/language/fold.html`, `cpp/utility/functional/function.html`.
- The SystemVerilog track's exercise 20 (`~/dotfiles/learn/tracks/systemverilog/20-constraints/`,
  `txn_pkg.sv`): the same kind of constraints solved by Verilator's SMT solver (z3). Write two of them
  as lambdas and compare the distributions you get.
- Verilator's guide, `simulating.rst`, "Coverage Analysis" and "Covergroup Coverage": with
  `--coverage`, Verilator 5.054 translates SystemVerilog covergroups (value and transition bins,
  crosses) itself, and `verilator_coverage` reports them. Where the coverage model belongs, in the
  RTL-side SV or the C++ testbench, is a design choice worth arguing both ways.
- Stretch (unchecked): replace the modulo with Lemire's multiply-shift mapping and keep the pinned
  values by versioning the mapping; add `at_least = 10` to the full and empty bins; run 200 seeds in
  parallel with `xargs -P` and print the slowest to close.
