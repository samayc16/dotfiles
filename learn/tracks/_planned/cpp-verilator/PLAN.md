# C++ · Build: a Verilator testbench (plan)

## What gets built and why

One verification environment for a synchronous FIFO, grown in six stages into a small reusable
testbench library (`include/vtb/`), then pointed at a fixed-point systolic array. Stage 1 writes a
`constexpr` golden model; stage 2 Verilates the FIFO the learner wrote in the SystemVerilog track and
drives it from a RAII harness; stage 3 adds a generic scoreboard and proves it on deliberately broken
RTL; stage 4 replaces directed stimulus with seeded constrained random that runs until functional
coverage closes, and finds a bug the directed test missed; stage 5 turns the arrangement around, so a
SystemVerilog testbench calls the same model through DPI-C behind a defensive C ABI; stage 6 models
a systolic matrix engine in fixed point with `std::mdspan` and measures Verilator `--threads`
against running independent seeds in parallel.

The learner is a design-verification engineer: fluent in SystemVerilog and UVM, comfortable in C,
newer to modern C++. The track therefore never explains FIFOs, scoreboards, coverage or reset, and
spends its words on the C++ and Verilator mechanics, why each design choice is made, and what goes
wrong without it. Every C++ feature arrives because the testbench needs it: templates and concepts
for a model that matches parameterized RTL, RAII for simulation lifetimes, ADL customization points
for a generic scoreboard, `<random>` portability for reproducible seeds, `extern "C"` and ownership
conventions for DPI, `mdspan` and fixed point for datapath models, threads for regression throughput.

## The finished project

```text
~/learn/workspace/cpp-verilator/
├── CMakeLists.txt             starter in stage 1; the learner adds fifo_tb (2), tb_dpi (5), systolic_tb (6)
├── compile_commands.json      symlink written by check.sh (clangd)
├── include/vtb/               the testbench library, header-only
│   ├── fifo_model.hpp         1  Fifo<T, Depth>, Step, FifoElement
│   ├── sim.hpp                2  Sim<Dut>, SimOptions, ClockedDut, plusarg()
│   ├── scoreboard.hpp         3  Scoreboard<Model, Dut>, Snapshot, Observable
│   ├── random.hpp             4  Rng, Generator, randomize_with
│   ├── coverage.hpp           4  Coverage<Sample>
│   ├── dpi.hpp                5  ScopeGuard, known(), for_each_word()
│   ├── fixed.hpp              6  Fixed<IntBits, FracBits>, fixed_cast, formatter
│   └── matmul.hpp             6  matmul over mdspan views
├── rtl/
│   ├── fifo.sv                2  the learner's SV-track FIFO, or the reference
│   └── systolic/pe.sv, systolic.sv   6  provided
├── tb/
│   ├── fifo_tb.cpp            2, edited in 3 and 4
│   ├── fifo_view.hpp          3  FifoView, observe() overloads, formatter
│   ├── fifo_stimulus.hpp      4  FifoIn, FifoSample, Mix, add_fifo_bins()
│   ├── dpi/fifo_dpi.cpp       5  the extern "C" bridge
│   ├── ports.hpp              6  put_field / get_field / sign_extend
│   └── systolic_tb.cpp        6  parallel jobs, model check, throughput
├── tests/                     learn's checks, read-only, re-synced before every check
└── build/                     the learner's own builds; check.sh uses build/check and build/own
```

How the parts connect:

```text
stages 2-4, C++ drives the RTL
  Rng -> Mix generator + constraints -> FifoIn --+--> Sim<Vfifo> --> fifo.sv (Verilated)
                                                 |                      | observe(const Vfifo&)
                                                 +--> Fifo<u8,5>::step  v
                                                        observe() --> Scoreboard --> report, exit code
  Coverage<FifoSample>.sample(count, push, pop) every cycle --> closed()? stop : continue

stage 5, SystemVerilog drives the model
  tests/dpi/tb_dpi.sv --import "DPI-C"--> fifo_dpi.cpp (extern "C", live-handle registry)
         ^                                   |--> std::variant<Fifo<u32,2>, ..., Fifo<u32,16>>
         +------ export tb_error <-----------+    (context imports, or ScopeGuard on a saved svScope)

stage 6, scale
  jthread x J --> Sim<Vsystolic> (own VerilatedContext, --threads T) <-- ports.hpp <-- Rng
                     +--> matmul<Fixed<2,6>, Fixed<4,12>>(mdspan A, mdspan B) --> compare N*N results
```

## Stages

| stage | the learner builds | concepts | checks (beyond the earlier stages') |
|---|---|---|---|
| [01-model](01-model/README.md) | `Fifo<T, Depth>` with RTL edge semantics | class templates, NTTPs, concepts, `static_assert`, `std::array` ring, `std::optional`, `constexpr` tests | compile-time FIFO cases, constraint checks, a compile-fail test for depth 0, 200 000-step differential test against `std::deque` |
| [02-verilate](02-verilate/README.md) | `Sim<Dut>` harness, a directed `fifo_tb`, the `verilate()` target | `VerilatedContext`, `unique_ptr`, destruction order, the eval loop, FST/VCD, `fatalOnError`, CMake | harness timing read back from a VCD, reset, `$finish`, `$error`, `plusarg`, the directed test, one mutant, the learner's CMake |
| [03-scoreboard](03-scoreboard/README.md) | `Scoreboard<Model, Dut>`, `FifoView`, lockstep loop | ADL customization points, requires-expressions, CTAD, `std::formatter`/`formattable`, custom `==`, mutation testing | scoreboard unit tests with toy types, concept checks, report format, six mutants must fail |
| [04-constrained-random](04-constrained-random/README.md) | `Rng`, `randomize_with`, `Coverage`, random `fifo_tb` | engines vs distributions, seeds, lambdas + folds, `std::expected`, `Generator` concept, `std::function`, coverage crosses | pinned RNG values, constraint budget, coverage report, closure for seeds 1-5, byte-identical reruns, the seventh mutant |
| [05-dpi-c](05-dpi-c/README.md) | the `extern "C"` bridge and `dpi.hpp` | C ABI, DPI type mapping, `chandle` lifetimes, open arrays, `export`/`context`/`svScope`, `ScopeGuard`, `std::variant` dispatch | `known()`/`ScopeGuard` units, provided SV testbench passes and catches mutants, misuse testbench under ASan |
| [06-scale](06-scale/README.md) | `Fixed`, `matmul`, wide-port helpers, a parallel `systolic_tb` | template arithmetic, `conditional_t`, saturation, hidden friends, `<=>`, `mdspan`, `VlWide`, `jthread`, `--threads`, `verilator_gantt` | constexpr and exhaustive fixed-point tests, saturation order, ports, the array at N = 4 and 8, two RTL mutants, ThreadSanitizer |

## Toolchain (verified on 2026-11-28, macOS on Apple silicon)

| tool | version | used for |
|---|---|---|
| Apple clang + libc++ | 21.0.0 (clang-2100.1.1.101) | everything, `-std=c++26` |
| GCC + libstdc++ | 16.2.0 (`g++-16`, Homebrew) | only to confirm the RNG mapping is portable |
| Verilator | 5.054 (Homebrew) | `verilate()`, `--build`, `--binary`, DPI, `--threads`, `--prof-exec` |
| CMake, CTest | 4.5.1 | the learner's build and the checks |
| GNU Make | 3.81 (macOS) | used by `verilator --build` |
| lz4 | 1.11.1 | FST tracing |
| Surfer | 0.7.0 | FST and VCD waveforms, `profile_exec.vcd` |
| xctrace | 16.0 | C++ profiling on macOS (Time Profiler) |
| Icarus Verilog, z3 | 13.0, installed | not used by this track |

Not present here: gprof, perf (Linux), gtkwave, ninja, ccache. Verilator's headers are in
`$(verilator --getenv VERILATOR_ROOT)/include` (`svdpi.h` under `vltstd/`) and its examples in
`.../examples`; `learn docs sv` finds the examples, they are not under `~/learn/docs`. The offline
Verilator guide (`~/learn/docs/sv/verilator`) is the 5.055 development branch, slightly ahead of the
installed 5.054.

libc++ (Apple clang 21) with `-std=c++26`, each item compiled and run here:

- **Present**: `std::format`, `std::print`/`println`, range formatting, `std::formattable`,
  `std::mdspan` with `m[i, j]` and `layout_left`/`layout_right`, `std::expected` with monadic
  operations, `std::add_sat`/`sub_sat`/`mul_sat`/`saturate_cast`, `std::flat_map`, `std::jthread`,
  `std::latch`, `std::barrier`, `std::ranges::to`, `std::ranges::fold_left`, `views::zip`,
  `views::repeat`, `constexpr` `std::optional`/`std::vector`/`std::string`/`std::bitset`, deducing
  `this`, pack indexing, `= delete("reason")`, `std::source_location`,
  `std::hardware_destructive_interference_size` (256).
- **Missing**: `std::submdspan`, `<inplace_vector>`, `<generator>`, `<linalg>`, `<stacktrace>`,
  `std::move_only_function`, `std::function_ref`, `views::enumerate`, `chunk`, `slide`, `stride`,
  `adjacent`, `pairwise`, `cartesian_product`, `concat`, `zip_transform`, `import std;`, and a
  `constexpr` `<cmath>` (`std::abs(double)`, `std::ldexp` are rejected in constant expressions).

Verilator and toolchain facts the READMEs depend on, each reproduced in a scratch build:

- FST on Homebrew fails with `fatal error: 'lz4.h' file not found` in both the CMake and `--build`
  flows; `find_path`/`find_library` plus `target_include_directories`/`target_link_directories`
  (CMake) or `-CFLAGS -I$(brew --prefix)/include -LDFLAGS -L$(brew --prefix)/lib` fixes it.
- `verilated.h` and `verilated.cpp` 5.054 trigger C++26's `-Wdeprecated-missing-comma-variadic-parameter`
  (P3176; GCC: `-Wdeprecated-variadic-comma-omission`). `-Wextra` on the target also warns inside the
  Verilator runtime sources; per-source warning flags plus `SYSTEM BEFORE` Verilator includes give a
  clean build.
- In the make flow, `--timing` (and `--binary`) append `-std=gnu++20` after the user's `-CFLAGS` when
  the design has delays; `-MAKEFLAGS CFG_CXXFLAGS_COROUTINES=-std=c++26` overrides it. A design without
  delays gets no `-std` at all. CMake's `verilate()` raises the standard with `cxx_std_20` as a
  minimum, so `CMAKE_CXX_STANDARD 26` wins.
- CMake `verilate()` runs Verilator at configure time (lint errors appear in `cmake -S`) and again at
  build time when RTL changes; the same `PREFIX` may be used in several targets, so one testbench
  builds against many mutants. Both flows define `VM_TRACE_FST`/`VM_TRACE_VCD` and
  `VM_PREFIX_INCLUDE`/`VM_PREFIX_INCLUDE_DPI`.
- With the default `fatalOnError(true)` an RTL `$error` aborts inside `eval()` (`Aborting...`); with
  `false`, `gotFinish()` and `gotError()` are set and control returns.
- A second `dump()` at the same time prints `dump call ignored`; trace classes close themselves in
  their destructors.
- DPI: the generated `__Dpi.h` gives the type mapping in the stage 5 README; a mismatched definition
  is `conflicting types`; `noexcept` cannot be added to the definitions; calling an export without a
  scope is a fatal error with a precise message; Verilator passes `bval = 0` always and rejects `'z`
  DPI arguments; open arrays sit in memory by index, so a descending range must be walked from
  `svLeft`; `svSetScope` does not dereference its argument, so `ScopeGuard` is unit-testable with
  fake scopes.
- Independent `VerilatedContext`s on `std::jthread`s are ThreadSanitizer-clean, and a deliberately
  shared counter is reported as a data race.
- Measured on a 10-core laptop: seed-level parallelism scales 1 / 3.1 / 4.7 with 1 / 4 / 8 jobs, while
  `--threads 2` and `4` on a 16×16 array give about 1.1×; `verilator_gantt` predicted 3.62× and
  measured 1.27× for the parallel sections.

## How the tests accumulate

`tests/` is a standalone CMake project, owned by `learn`, that compiles the learner's headers and
testbench sources from the workspace:

```text
tests/
├── CMakeLists.txt        cmake -S tests -B build/check -DVTB_STAGE=<n>; adds stage 1..n
├── check.hpp             CHECK(cond, msg) and CHECK_EQ(a, b): ✓/✗ lines, failure count, exit code
├── expect.sh             run a command; require an exit code and output regexes (mutants, misuse)
├── stage1/  model_static.cpp  model_diff.cpp  fail_depth0.cpp
├── stage2/  sim_test.cpp  plusarg_test.cpp
├── stage3/  scoreboard_test.cpp  fifo_view_test.cpp
├── stage4/  random_test.cpp  coverage_test.cpp
├── stage5/  dpi_test.cpp
├── stage6/  fixed_test.cpp  fixed_exhaustive.cpp  fail_fixed0.cpp  matmul_test.cpp  ports_test.cpp
├── rtl/     counter.sv (LIMIT, ERROR_AT)  fifo_bug_{overflow,underflow,full_both,wrap,count_both,late_dout,both_at_one}.sv
├── dpi/     tb_dpi.sv  tb_dpi_misuse.sv
└── systolic/  pe_bug_wrap.sv  systolic_bug_skew.sv
```

- Tests are named `s<stage>.<name>` and labelled `stage<N>`; `check.sh` for stage N runs
  `ctest --test-dir build/check -L '^stage[1-N]$' --output-on-failure`, so every earlier stage runs
  again. Compile-time tests are build steps; compile-fail tests are CTest tests that run the
  compiler and expect failure plus `static assertion failed`.
- C++ unit tests build with `-Wall -Wextra -Werror` (learner code only) and ASan + UBSan; the DPI
  testbenches with ASan + UBSan; one stage 6 target with ThreadSanitizer.
- Testbench targets compile `tb/*.cpp` from the workspace against `rtl/fifo.sv` and each mutant with
  the same `PREFIX Vfifo` (`fifo_tb_bug_<name>`), and against `tests/rtl/counter.sv` for the
  harness tests.
- From stage 2 on, `check.sh` also configures and builds the learner's own `CMakeLists.txt` in
  `build/own` and runs the targets the README names, so "it builds by hand" is part of passing.
- Build time measured here for ten Verilated targets (the FIFO testbench against the reference and
  seven mutants, the DPI testbench, an 8×8 array): 25 s clean on 10 cores, 2.5 s after touching
  `tb/fifo_tb.cpp`. `build/check` persists between checks.

`check.sh` (shared, `_lib/check.sh`, sourced by each stage's two-line `check.sh` that sets
`VTB_STAGE`): exit 127 if `cmake` 3.28+, `verilator` 5.0+ or a C++26 compiler is missing; re-sync
`tests/` from the repo (so editing it cannot make a check pass); configure, build (print the first
compiler errors and the `]d` hint on failure); run ctest; run the own-CMake step; link
`compile_commands.json` to `build/check/compile_commands.json` if absent; exit 0 or 1.

## What the build-out still needs

- **`learn` support for `"kind": "project"`** (shared with the other project tracks): one workspace
  per track, starter files copied only when absent, `tests/` refreshed per stage, `learn solution`
  showing the stage's reference, and starting a stage from the reference of earlier stages.
- **Shared files**: `_lib/check.sh`, `_lib/tests/` (the tree above), `tests/check.hpp` (adapt
  `learn/tracks/cpp-koans/_lib/koan_test.hpp`, adding `CHECK_EQ` that prints both sides with
  `std::format`), `tests/expect.sh`, and a `_verify.sh` like the SystemVerilog track's that runs every
  stage's checks against that stage's reference (must pass) and against the previous stage's
  reference (must fail).
- **Test framework**: CTest plus the tiny `check.hpp`. Catch2 v2.13.6 is on disk
  (`~/learn/vendor/cpp/test/catch.hpp`, from the Exercism C++ track that `fetch.sh` clones; it compiles
  as C++26 with clang in about 2 s per translation unit) but would tie the track to that checkout and
  to an old major version; constexpr `static_assert` tests need no framework at all.
- **Per stage**: a `starter/` tree (files copied into the workspace), the read-only test files, a
  cumulative `solution/` (every learner file as of that stage), four hints in the koans' graduated
  style, and the `check.sh`.
  - 01: starter `include/vtb/fifo_model.hpp` (skeleton with TODOs) and `CMakeLists.txt` (C++26,
    `vtb` INTERFACE library, compile commands, lz4 lookup, warning recipe).
  - 02: `rtl/fifo.sv` (copied from the learner's passed SV exercise 13, else the reference),
    starter `sim.hpp` and `fifo_tb.cpp`; `tests/rtl/counter.sv`, `fifo_bug_overflow.sv`.
  - 03: starter `fifo_view.hpp`; the remaining five stage-3 mutants.
  - 04: starter `fifo_stimulus.hpp`; `fifo_bug_both_at_one.sv`.
  - 05: `tests/dpi/tb_dpi.sv` and `tb_dpi_misuse.sv` (lint-clean under `-Wall`), starter
    `fifo_dpi.cpp` with the prototypes as comments.
  - 06: `rtl/systolic/pe.sv` and `systolic.sv` (a working prototype exists in the scratch build:
    output-stationary, internal skew, saturating 16-bit accumulators, `out_valid` 2N−1 ticks after
    `in_last`), the two RTL mutants, starter `ports.hpp`.
- **Linux (Arch) verification** of everything above that was only run on macOS (see below).

## Open design questions

1. **Stage 2's `rtl/fifo.sv`**: copying the learner's own FIFO is motivating, but a subtly wrong FIFO
   that passed the SV track's checks would then fail here for reasons outside this track. Copy theirs
   only after it passes a quick lockstep run against the stage-1 reference model, else fall back?
2. **Mutant visibility**: in the workspace (`tests/rtl/`, readable like any test suite) or only in
   the repo, passed to the build by path? Visible is simpler and honest; hidden keeps stage 3's
   discovery intact.
3. **CMake ownership**: the checks build from their own `tests/CMakeLists.txt` and only smoke-test
   the learner's `CMakeLists.txt`. The alternative, the learner's CMake `add_subdirectory(tests)`,
   is more realistic but lets a broken build file fail every stage.
4. **Pinned RNG values** in `s4.rng` fix the mapping to `lo + bits() % span`. Pinning makes seeds
   portable by construction; the cost is that a better mapping (Lemire) becomes a stretch goal.
5. **FST or VCD in the checks**: the harness timing test reads a VCD because it is text; the
   learner's default is FST. Keep both, or drop FST to avoid the Homebrew lz4 step?
6. **Machine-specific numbers** in the stage 6 README (throughput, Gantt figures) are labelled as
   the reference machine's; the checks never compare speed. Is an informational throughput line
   enough, or should one soft check require `+jobs=4` to beat `+jobs=1`?
7. **Not verified on Linux**: FST without the lz4 lines, the GCC warning flag spelling inside the
   Verilator runtime, ASan and TSan with Verilator under GCC, `perf`, and GNU Make 4.x with
   `--build`. Stage 6 also mentions `perf record -g` without having run it here.
8. **README length**: stages 2 to 6 run 270 to 370 lines (stage 1: 257) because each carries two
   to four compiled examples plus an exact interface. Split stage 5 (DPI basics, then the misuse-proof boundary) if that is too much
   for one stage.
9. **Starting from the reference**: stages 3 and 4 edit `tb/fifo_tb.cpp`. If a learner starts stage
   4 from the stage 3 reference, their own `fifo_tb.cpp` must be kept somewhere (`.mine` copy?)
   rather than overwritten.
