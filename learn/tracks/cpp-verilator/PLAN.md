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
  fifo.sv                2  reference, or yours
  systolic/pe.sv         6  provided, read-only
  systolic/systolic.sv   6  provided, read-only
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

Each stage's directory holds its starter files, its support files (read-only, refreshed by `learn` on every start and check) and `solution/`, the whole project after that stage. The support files make up `tests/`, a standalone CMake project that compiles the learner's headers and testbench sources from the workspace:

```text
tests/                    (stage that adds it)
  CMakeLists.txt          1  helpers, stages 1..N
  check.hpp               1  CHECK, CHECK_EQ
  expect.sh               1  exit status + output
  stage1/                 1  model cases, diff
  stage2/                 2  Sim on a counter
  stage3/                 3  scoreboard, FifoView
  stage4/                 4  Rng, coverage, seeds
  stage5/                 5  DPI helpers
  stage6/                 6  Fixed, matmul, ports
  rtl/counter.sv          2
  rtl/fifo_bug_*.sv       2, 3, 4  seven mutants
  dpi/tb_dpi.sv           5  provided SV testbench
  dpi/tb_dpi_misuse.sv    5  misuse cases
  systolic/*.sv           6  two RTL mutants
rtl/systolic/*.sv         6  the provided array
```

- **One command**: `cmake -S tests -B build/check -DVTB_STAGE=N` adds `stage1` to `stageN`. Tests are named `s<stage>.<name>` and labelled `stage<N>`.
- **Compile-time tests**: the constexpr cases are also run as programs (one line per case), so a failing case shows its message; their `static_assert` twins are build steps. Compile-fail tests run the compiler and expect `static assertion failed`.
- **Strictness and sanitizers**: test and learner sources build with `-Wall -Wextra -Werror` (not Verilator's runtime); unit tests and the DPI testbenches with ASan and UBSan; one stage 6 target with ThreadSanitizer.
- **Testbench targets**: `tb/*.cpp` from the workspace, built against `rtl/fifo.sv` and each mutant with the same `PREFIX Vfifo` (`fifo_tb_bug_<name>`), all traced as VCD.
- **The learner's CMake**: from stage 2 on, `check.sh` also builds `fifo_tb` (stage 2), `tb_dpi` (5, and runs it) and `systolic_tb` (6) from the learner's own `CMakeLists.txt` in `build/own`.

`_lib/check.sh` does the work; each stage's `check.sh` only execs it, and it reads `LEARN_STAGE`. In order:

1. exits 127 when `cmake` 3.28+, a compiler that builds a C++26 probe (`<mdspan>`, `<print>`, `<expected>`, `std::formattable`) or, from stage 2, `verilator` 5.036+ is missing;
2. configures `build/check` (Unix Makefiles) and builds with `make -k`, so one target that doesn't compile doesn't hide the others, printing the first compiler errors;
3. runs every test of stages 1..N through ctest, one `✓ name` or `✗ name: what failed` line each, then the detail;
4. builds the learner's targets in `build/own`;
5. links `compile_commands.json` to the checks' build if the workspace has none;
6. exits 0 only if everything passed.

## Build-out status

Built and verified on 2026-11-28:

- **Every stage** has starters that compile (so a fresh stage fails on behaviour, with `✗` lines), its support files, `check.sh`, a cumulative `solution/`, and four graduated hints.
- **`verify.py cpp-verilator --require`** passes in a scratch `LEARN_HOME`: every starter fails, every reference passes and keeps the earlier stages passing. 3 minutes on a 10-core laptop, from nothing.
- **Starter and reference counts**, stage 1 to 6: the starter fails 4, 10, 10, 7, 7 and 13 checks; the reference passes 4, 14, 24, 31, 39 and 52.
- **GCC 16 with libstdc++** (on macOS): the stage 6 reference passes every check except the ThreadSanitizer target, which doesn't link with Homebrew GCC on macOS. This found two portability fixes: `SimOptions` filled by assignment (GCC's `-Wextra` warns on a designated initializer that skips a leading member), and no `std::add_sat` (libstdc++ 16 spells it `std::saturating_add`).

### CI job

A macOS runner is the simplest: Homebrew's Verilator is current, and Xcode's clang has the libc++ features the probe needs.

```yaml
cpp-verilator:
  runs-on: macos-latest
  timeout-minutes: 30
  steps:
    - uses: actions/checkout@v4
    - name: Toolchain
      run: brew install verilator cmake lz4
    - name: Every starter fails, every solution passes
      run: >
        LEARN_HOME="$RUNNER_TEMP/learn"
        python3 learn/tracks/_tools/verify.py
        cpp-verilator --require
```

It needs Verilator 5.036 or newer, CMake 3.28+, and an Apple clang whose libc++ has `<mdspan>`, `<print>` and multidimensional `operator[]`. That was verified with Apple clang 21; an image with an older Xcode is untested, and the probe in `check.sh` then exits 127 with what to install. Expect about 10 minutes on a 3-core runner (3 minutes here on 10 cores, most of it compiling about 25 Verilated models). An Ubuntu job would need GCC 15+ and a Verilator newer than the distribution's (5.020 on 24.04), built from source as `install.d/verilator.sh` does (10 to 20 minutes), so it costs far more.

## Open design questions

1. **Stage 2's `rtl/fifo.sv`** starts as the reference FIFO, and the README offers a `cp` of the learner's own from the SystemVerilog track. Copying it automatically would need `learn` to know the other track passed.
2. **Mutant visibility**: the mutants are support files in the workspace (`tests/rtl/`), readable like any test suite. The READMEs ask the learner not to read them before their testbench catches them.
3. **Pinned RNG values**: `s4.rng` fixes the mapping to `lo + bits() % span`, which makes seeds portable by construction; a better mapping (Lemire's) is a stretch goal.
4. **Machine-specific numbers**: the throughput and Gantt figures in the stage 6 README are the reference machine's, and no check compares speed.
5. **Not verified on Linux**: FST without the lz4 lines, ThreadSanitizer with GCC, `perf`, GNU Make 4.x. GCC 16 itself was checked on macOS.
6. **Old Verilator**: the checks require 5.036 (for `TRACE_VCD`); the SystemVerilog track accepts any 5.x. Supporting older versions would mean `TRACE` in the tests' CMake for older releases.
7. **README length**: stages 2 to 6 are long because each carries two to four compiled examples plus an exact interface.
