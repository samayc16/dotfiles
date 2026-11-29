# Plan: a Verilator testbench in C++

## What gets built and why

One verification environment for a synchronous FIFO, grown in six stages into a small reusable testbench library (`include/vtb/`), then pointed at a fixed-point systolic array.

Stage 1 writes a `constexpr` golden model. Stage 2 Verilates the FIFO the learner wrote in the SystemVerilog track and drives it from a RAII harness. Stage 3 adds a generic scoreboard and proves it on deliberately broken RTL. Stage 4 replaces directed stimulus with seeded constrained random that runs until functional coverage closes, and finds a bug the directed test missed. Stage 5 turns the arrangement around: a SystemVerilog testbench calls the same model through DPI-C, behind a defensive C ABI. Stage 6 models a systolic matrix engine in fixed point with `std::mdspan`, and measures Verilator `--threads` against running independent seeds in parallel.

The learner is a design-verification engineer: fluent in SystemVerilog and UVM, comfortable in C, newer to modern C++. The track never explains FIFOs, scoreboards, coverage or reset. It spends its words on the C++ and Verilator mechanics, why each design choice is made, and what goes wrong without it.

Every C++ feature arrives because the testbench needs it: templates and concepts for a model that matches parameterized RTL; RAII for simulation lifetimes; ADL customization points for a generic scoreboard; `<random>` portability for reproducible seeds; `extern "C"` and ownership conventions for DPI; `mdspan` and fixed point for datapath models; threads for regression throughput.

## The finished project

The workspace, `~/learn/workspace/cpp-verilator/`, with the stage that adds each file:

```text
CMakeLists.txt           1, extended in 2, 5, 6
compile_commands.json    symlink made by check.sh
include/vtb/             the testbench library
  fifo_model.hpp         1  Fifo<T, Depth>, Step
  sim.hpp                2  Sim<Dut>, plusarg()
  scoreboard.hpp         3  Scoreboard<Model, Dut>
  random.hpp             4  Rng, randomize_with
  coverage.hpp           4  Coverage<Sample>
  dpi.hpp                5  ScopeGuard, known()
  fixed.hpp              6  Fixed<I, F>, fixed_cast
  matmul.hpp             6  matmul over mdspan
rtl/
  fifo.sv                2  from the SV track
  systolic/pe.sv         6  provided
  systolic/systolic.sv   6  provided
tb/
  fifo_tb.cpp            2, edited in 3 and 4
  fifo_view.hpp          3  FifoView, observe()
  fifo_stimulus.hpp      4  FifoIn, Mix, bins
  dpi/fifo_dpi.cpp       5  the extern "C" bridge
  ports.hpp              6  wide-port fields
  systolic_tb.cpp        6  parallel jobs, throughput
tests/                   learn's checks, read-only
build/                   the learner's own builds
```

How the parts connect in stages 2 to 4, where C++ drives the RTL:

```text
Rng -> Mix + constraints -> FifoIn
  FifoIn -> Sim<Vfifo> -> fifo.sv (Verilated)
  FifoIn -> Fifo<u8,5>::step()
observe(Vfifo) and observe(Fifo)
  -> Scoreboard -> report, exit code
Coverage.sample(count, push, pop) every cycle
  -> closed()? stop : continue
```

Stage 5, where SystemVerilog drives the model:

```text
tests/dpi/tb_dpi.sv
  -- import "DPI-C" -->  fifo_dpi.cpp
                         (extern "C", live handles)
                         -> std::variant<Fifo<u32,D>>
  <-- export tb_error --  (context, or ScopeGuard)
```

Stage 6, scale:

```text
jthread x J
  -> Sim<Vsystolic> (own context, --threads T)
       <- ports.hpp <- Rng
  -> matmul<Fixed<2,6>, Fixed<4,12>>(A, B)
  -> compare N*N results
```

## Stages

- **[01-model](01-model/README.md)**: the learner builds `Fifo<T, Depth>` with RTL edge semantics. Concepts: class templates, non-type parameters, concepts, `static_assert`, a `std::array` ring, `std::optional`, `constexpr` tests. Checks: compile-time FIFO cases, constraint checks, a compile-fail test for depth 0, a 200 000-step differential test against `std::deque`.
- **[02-verilate](02-verilate/README.md)**: the `Sim<Dut>` harness, a directed `fifo_tb`, the `verilate()` target. Concepts: `VerilatedContext`, `unique_ptr`, destruction order, the eval loop, FST and VCD, `fatalOnError`, CMake. Checks: harness timing read back from a VCD, reset, `$finish`, `$error`, `plusarg`, the directed test, one mutant, the learner's own CMake.
- **[03-scoreboard](03-scoreboard/README.md)**: `Scoreboard<Model, Dut>`, `FifoView`, the lockstep loop. Concepts: ADL customization points, requires-expressions, CTAD, `std::formatter` and `std::formattable`, a custom `==`, mutation testing. Checks: scoreboard unit tests on toy types, concept checks, the report format, six mutants that must fail.
- **[04-constrained-random](04-constrained-random/README.md)**: `Rng`, `randomize_with`, `Coverage`, a random `fifo_tb`. Concepts: engines versus distributions, seeds, lambdas and folds, `std::expected`, a `Generator` concept, `std::function`, coverage crosses. Checks: pinned RNG values, the constraint budget, the coverage report, closure for seeds 1 to 5, byte-identical reruns, the seventh mutant.
- **[05-dpi-c](05-dpi-c/README.md)**: the `extern "C"` bridge and `dpi.hpp`. Concepts: the C ABI, the DPI type mapping, `chandle` lifetimes, open arrays, `export`, `context` and `svScope`, `ScopeGuard`, `std::variant` dispatch. Checks: `known()` and `ScopeGuard` units, the provided SV testbench passes and catches mutants, a misuse testbench under ASan.
- **[06-scale](06-scale/README.md)**: `Fixed`, `matmul`, wide-port helpers, a parallel `systolic_tb`. Concepts: arithmetic on template parameters, `conditional_t`, saturation, hidden friends, `<=>`, `mdspan`, `VlWide`, `jthread`, `--threads`, `verilator_gantt`. Checks: constexpr and exhaustive fixed-point tests, saturation order, ports, the array at N = 4 and 8, two RTL mutants, ThreadSanitizer.

## Toolchain

Verified on 2026-11-28 on macOS (Apple silicon).

| tool | version |
|---|---|
| Apple clang + libc++ | 21.0.0 (clang-2100.1.1.101) |
| GCC + libstdc++ | 16.2.0 (`g++-16`) |
| Verilator | 5.054 (Homebrew) |
| CMake, CTest | 4.5.1 |
| GNU Make | 3.81 (macOS) |
| lz4 | 1.11.1 |
| Surfer | 0.7.0 |
| xctrace | 16.0 |

- **Apple clang**: builds everything, with `-std=c++26`.
- **GCC 16**: used only to confirm that the RNG mapping is portable.
- **Verilator**: `verilate()`, `--build`, `--binary`, DPI, `--threads`, `--prof-exec`.
- **GNU Make 3.81**: what `verilator --build` runs.
- **lz4**: needed for FST tracing.
- **Surfer**: FST and VCD waveforms, and `profile_exec.vcd`.
- **xctrace**: C++ profiling on macOS (Time Profiler).
- **Installed but unused**: Icarus Verilog 13.0, z3.
- **Not present**: gprof, perf (Linux only), gtkwave, ninja, ccache.

Verilator's headers and examples are in its install, not under `~/learn/docs` (`learn docs sv` finds the examples):

```sh
V=$(verilator --getenv VERILATOR_ROOT)
ls $V/include $V/include/vltstd $V/examples
```

The offline Verilator guide in `~/learn/docs/sv/verilator` is the 5.055 development branch, slightly ahead of the installed 5.054.

### libc++ features

Each item was compiled and run with Apple clang 21, `-std=c++26`.

Present:

- **Formatting**: `std::format`, `std::print` and `println`, range formatting, `std::formattable`.
- **Containers and views**: `std::mdspan` with `m[i, j]`, `layout_left` and `layout_right`; `std::flat_map`; `std::ranges::to`, `fold_left`, `views::zip`, `views::repeat`.
- **Vocabulary types**: `std::expected` with its monadic operations; `constexpr` `std::optional`, `std::vector`, `std::string`, `std::bitset`.
- **Numerics**: `std::add_sat`, `sub_sat`, `mul_sat`, `saturate_cast`.
- **Threads**: `std::jthread`, `std::latch`, `std::barrier`, `std::hardware_destructive_interference_size` (256).
- **Language**: deducing `this`, pack indexing, `= delete("reason")`, `std::source_location`.

Missing:

- **Headers**: `<inplace_vector>`, `<generator>`, `<linalg>`, `<stacktrace>`, and `import std;`.
- **Library**: `std::submdspan`, `std::move_only_function`, `std::function_ref`.
- **Views**: `enumerate`, `chunk`, `slide`, `stride`, `adjacent`, `pairwise`, `cartesian_product`, `concat`, `zip_transform`.
- **`constexpr <cmath>`**: `std::abs(double)` and `std::ldexp` are rejected in constant expressions.

### Verilator facts the READMEs use

Each was reproduced in a scratch build.

- **FST on Homebrew**: fails with `fatal error: 'lz4.h' file not found` in both the CMake and `--build` flows. In CMake, `find_path` and `find_library` plus `target_include_directories` and `target_link_directories` fix it; with `--build`, `-CFLAGS -I` and `-LDFLAGS -L` on Homebrew's prefix.
- **C++26 warnings**: `verilated.h` and `verilated.cpp` 5.054 trigger `-Wdeprecated-missing-comma-variadic-parameter` (P3176; GCC calls it `-Wdeprecated-variadic-comma-omission`). `-Wextra` on a target also warns inside the Verilator runtime sources. Per-source warning flags plus `SYSTEM BEFORE` Verilator includes give a clean build.
- **`--timing` in the make flow**: `--timing` (and `--binary`) append `-std=gnu++20` after the user's `-CFLAGS` when the design has delays, and `-MAKEFLAGS CFG_CXXFLAGS_COROUTINES=-std=c++26` overrides it. A design without delays gets no `-std` at all. CMake's `verilate()` asks only for `cxx_std_20` as a minimum, so `CMAKE_CXX_STANDARD 26` wins.
- **`verilate()` timing**: it runs Verilator at configure time (lint errors appear during `cmake -S`) and again at build time when the RTL changes.
- **Shared prefixes**: the same `PREFIX` works in several targets, so one testbench builds against many mutants.
- **Macros**: both flows define `VM_TRACE_FST`, `VM_TRACE_VCD`, `VM_PREFIX_INCLUDE` and `VM_PREFIX_INCLUDE_DPI`.
- **Errors**: under the default `fatalOnError(true)` an RTL `$error` aborts inside `eval()` with `Aborting...`; with `false`, `gotFinish()` and `gotError()` are set and control returns.
- **Traces**: a second `dump()` at one time prints `dump call ignored`; the trace classes close themselves in their destructors.
- **DPI**: the generated `__Dpi.h` gives the type mapping in the stage 5 README; a mismatched definition is `conflicting types`; `noexcept` cannot be added to the definitions; an export called without a scope is a fatal error with a precise message; Verilator always passes `bval = 0` and rejects `'z` DPI arguments; open arrays sit in memory by index, so a descending range is walked from `svLeft`; `svSetScope` does not dereference its argument, so `ScopeGuard` is unit-testable with fake scopes.
- **Threads**: independent `VerilatedContext`s on `std::jthread`s are clean under ThreadSanitizer, and a deliberately shared counter is reported as a data race.
- **Measured on a 10-core laptop**: seed-level parallelism scales about 1, 3.1 and 4.7 with 1, 4 and 8 jobs, while `--threads 2` and `4` on a 16×16 array give about 1.1×; `verilator_gantt` predicted 3.62× and measured 1.27× for the parallel sections.

## How the tests accumulate

`tests/` is a standalone CMake project owned by `learn`. It compiles the learner's headers and testbench sources from the workspace:

```text
tests/
  CMakeLists.txt     -DVTB_STAGE=<n>: stages 1..n
  check.hpp          CHECK, CHECK_EQ, ✓/✗ lines
  expect.sh          exit code + output regexes
  stage1/  model_static.cpp
           model_diff.cpp
           fail_depth0.cpp
  stage2/  sim_test.cpp
           plusarg_test.cpp
  stage3/  scoreboard_test.cpp
           fifo_view_test.cpp
  stage4/  random_test.cpp
           coverage_test.cpp
  stage5/  dpi_test.cpp
  stage6/  fixed_test.cpp
           fixed_exhaustive.cpp
           fail_fixed0.cpp
           matmul_test.cpp
           ports_test.cpp
  rtl/     counter.sv (LIMIT, ERROR_AT)
           fifo_bug_overflow.sv
           fifo_bug_underflow.sv
           fifo_bug_full_both.sv
           fifo_bug_wrap.sv
           fifo_bug_count_both.sv
           fifo_bug_late_dout.sv
           fifo_bug_both_at_one.sv
  dpi/     tb_dpi.sv
           tb_dpi_misuse.sv
  systolic/
           pe_bug_wrap.sv
           systolic_bug_skew.sv
```

- **Names and labels**: tests are named `s<stage>.<name>` and labelled `stage<N>`. The stage N check runs every label from `stage1` to `stageN`, so earlier stages run again.
- **Compile-time tests**: they are build steps. Compile-fail tests are CTest tests that run the compiler and expect failure plus `static assertion failed`.
- **Sanitizers**: C++ unit tests build with `-Wall -Wextra -Werror` on learner code, plus ASan and UBSan; the DPI testbenches with ASan and UBSan; one stage 6 target with ThreadSanitizer.
- **Testbench targets**: `tb/*.cpp` from the workspace, built against `rtl/fifo.sv` and each mutant with the same `PREFIX Vfifo` (targets `fifo_tb_bug_<name>`), and against `tests/rtl/counter.sv` for the harness tests.
- **The learner's CMake**: from stage 2 on, `check.sh` also configures and builds the learner's own `CMakeLists.txt` in `build/own` and runs the targets the README names, so "it builds by hand" is part of passing.
- **Build time**, measured for ten Verilated targets (the FIFO testbench on the reference and seven mutants, the DPI testbench, an 8×8 array): 25 s clean on 10 cores, 2.5 s after touching `tb/fifo_tb.cpp`. `build/check` persists between checks.

The stage N run, as `check.sh` performs it:

```sh
cmake -S tests -B build/check -DVTB_STAGE=N
cmake --build build/check -j
ctest --test-dir build/check \
  -L '^stage[1-N]$' --output-on-failure
```

`check.sh` itself is shared (`_lib/check.sh`), and each stage's `check.sh` sets `VTB_STAGE` and sources it. In order, it:

1. exits 127 if `cmake` 3.28+, `verilator` 5.0+ or a C++26 compiler is missing;
2. re-syncs `tests/` from the repo, so editing it cannot make a check pass;
3. configures and builds, printing the first compiler errors and the `]d` hint on failure;
4. runs ctest as above;
5. builds and runs the learner's own CMake targets (stage 2 on);
6. links `compile_commands.json` to `build/check/compile_commands.json` if absent;
7. exits 0 or 1.

## What the build-out needs

- **`learn` support for `"kind": "project"`**, shared with the other project tracks: one workspace per track, starter files copied only when absent, `tests/` refreshed per stage, `learn solution` showing the stage's reference, and starting a stage from the reference of earlier stages.
- **Shared files**: `_lib/check.sh`, `_lib/tests/` (the tree above), `tests/check.hpp`, `tests/expect.sh`, and a `_verify.sh` like the SystemVerilog track's. It runs every stage's checks against that stage's reference (must pass) and against the previous stage's reference (must fail).
- **`check.hpp`**: adapt `learn/tracks/cpp-koans/_lib/koan_test.hpp`, adding a `CHECK_EQ` that prints both sides with `std::format`.
- **Test framework**: CTest plus the tiny `check.hpp`. Catch2 v2.13.6 is on disk at `~/learn/vendor/cpp/test/catch.hpp`, from the Exercism C++ track that `fetch.sh` clones, and compiles as C++26 with clang in about 2 s per translation unit. It would tie the track to that checkout and to an old major version, and `constexpr` `static_assert` tests need no framework at all.
- **Per stage**: a `starter/` tree (files copied into the workspace), the read-only test files, a cumulative `solution/` (every learner file as of that stage), four hints in the koans' graduated style, and `check.sh`.
- **Stage 1 files**: starter `include/vtb/fifo_model.hpp` (skeleton with TODOs) and `CMakeLists.txt` (C++26, a `vtb` INTERFACE library, compile commands, the lz4 lookup, the warning recipe).
- **Stage 2 files**: `rtl/fifo.sv` (the learner's passed SV exercise 13, else the reference), starter `sim.hpp` and `fifo_tb.cpp`, `tests/rtl/counter.sv`, `fifo_bug_overflow.sv`.
- **Stage 3 files**: starter `fifo_view.hpp` and the other five stage 3 mutants.
- **Stage 4 files**: starter `fifo_stimulus.hpp` and `fifo_bug_both_at_one.sv`.
- **Stage 5 files**: `tests/dpi/tb_dpi.sv` and `tb_dpi_misuse.sv`, lint-clean under `-Wall`, and a starter `fifo_dpi.cpp` with the prototypes as comments.
- **Stage 6 files**: `rtl/systolic/pe.sv` and `systolic.sv`, the two RTL mutants, and a starter `ports.hpp`. A working RTL prototype exists in the scratch build: output-stationary, internal skew, saturating 16-bit accumulators, `out_valid` 2N−1 ticks after `in_last`.
- **Linux (Arch) verification** of everything above that only ran on macOS; see the open questions.

## Open design questions

1. **Stage 2's `rtl/fifo.sv`**: copying the learner's own FIFO is motivating, but a subtly wrong FIFO that passed the SV track's checks would then fail here for reasons outside this track. Copy theirs only after it passes a quick lockstep run against the stage 1 reference model, and fall back otherwise?
2. **Mutant visibility**: in the workspace (`tests/rtl/`, readable like any test suite) or only in the repo, passed to the build by path? Visible is simpler and honest; hidden keeps stage 3's discovery intact.
3. **CMake ownership**: the checks build from their own `tests/CMakeLists.txt` and only smoke-test the learner's `CMakeLists.txt`. The alternative, the learner's CMake doing `add_subdirectory(tests)`, is more realistic but lets a broken build file fail every stage.
4. **Pinned RNG values**: `s4.rng` fixes the mapping to `lo + bits() % span`. That makes seeds portable by construction; the cost is that a better mapping (Lemire's) becomes a stretch goal.
5. **FST or VCD in the checks**: the harness timing test reads a VCD because it is text, while the learner's default is FST. Keep both, or drop FST to avoid the Homebrew lz4 step?
6. **Machine-specific numbers**: the throughput and Gantt figures in the stage 6 README are labelled as the reference machine's, and the checks never compare speed. Is an informational throughput line enough, or should one soft check require `+jobs=4` to beat `+jobs=1`?
7. **Not verified on Linux**: FST without the lz4 lines, the GCC warning flag inside the Verilator runtime, ASan and TSan with Verilator under GCC, `perf`, and GNU Make 4.x with `--build`. The stage 6 README mentions `perf record -g` without having run it here.
8. **README length**: stages 2 to 6 are long because each carries two to four compiled examples plus an exact interface, now also reflowed for a narrow pane. Stage 5 could split into DPI basics and the misuse-proof boundary.
9. **Starting from the reference**: stages 3 and 4 edit `tb/fifo_tb.cpp`. If a learner starts stage 4 from the stage 3 reference, their own `fifo_tb.cpp` must be kept somewhere (a `.mine` copy?) rather than overwritten.
