# Stage 2 · Verilate and drive the FIFO

At the end of this stage `build/fifo_tb` runs the FIFO RTL under your RAII harness `vtb::Sim<Vfifo>`: reset, a clock with a fixed timing contract, a directed test, and an FST waveform on request.

## Where this shows up for real

Verilator turns synthesizable RTL into a C++ class, and you write `main()`. Most open-source cores and many internal flows run their tests this way: much faster than an event-driven simulator for this kind of code, free on every CI machine, and the testbench is ordinary C++.

The price is that nothing schedules the testbench. You own time, the clock, the order of evaluation and the cleanup.

So the harness is worth writing once. Hand-rolled Verilator mains get the same things wrong:

- an input and the clock changed before one `eval()`, so the edge samples the new value;
- `final()` never called, so `final` blocks never run;
- the process exiting on an RTL `$error` before the trace is closed, so the waveform of the failure is cut short;
- the old global `Verilated::` API, which breaks once a second model shares the process.

A class whose destructor does the cleanup fixes the last three on every path out, including an early `return 1`.

## What you'll learn

- **`VerilatedContext` and the generated model**: what Verilator generates and who owns what.
- **`std::unique_ptr` and destruction order**: the context outlives the model; the trace closes first.
- **The eval loop**: time, edges and settling as a race-free discipline you control.
- **Tracing from C++**: FST or VCD waveforms that survive a failing run.
- **`$finish`, `$error` and `fatalOnError`**: how the RTL ends a run, and how to keep control.
- **CMake `verilate()` and `verilator --build`**: two ways to build, and the flags that bite.

## Concepts, worked through

The example drives an accumulator that calls `$finish` once its sum passes 1000. It is not the FIFO.

```systemverilog
module acc #(parameter int W = 16) (
    input  logic clk, rst_n, en,
    input  logic [7:0] x,
    output logic [W-1:0] sum
);
  always_ff @(posedge clk or negedge rst_n)
    if (!rst_n) sum <= '0;
    else if (en) sum <= sum + W'(x);
  always_ff @(posedge clk)
    if (sum > W'(1000)) begin
      $display("acc: sum=%0d passed 1000", sum);
      $finish;
    end
endmodule
```

```cpp
#include <cstdint>
#include <memory>
#include <print>
#include <Vacc.h>
#include <verilated.h>
#include <verilated_vcd_c.h>

int main(int argc, char** argv) {
    auto ctx = std::make_unique<VerilatedContext>();
    // +verilator+seed+N and your own +plusargs
    ctx->commandArgs(argc, argv);
    // before the model exists, so it builds trace code
    ctx->traceEverOn(true);
    auto dut = std::make_unique<Vacc>(ctx.get(), "TOP");
    auto vcd = std::make_unique<VerilatedVcdC>();
    dut->trace(vcd.get(), 99);
    vcd->open("acc.vcd");

    auto eval_dump = [&] {
        dut->eval();
        vcd->dump(ctx->time());
    };
    // period 10: inputs at +1, rise at +5, fall at +10
    auto tick = [&] {
        ctx->timeInc(1);
        eval_dump();
        ctx->timeInc(4);
        dut->clk = 1;
        eval_dump();
        ctx->timeInc(5);
        dut->clk = 0;
        eval_dump();
    };

    dut->clk = 0;
    dut->rst_n = 0;
    dut->en = 0;
    dut->x = 0;
    eval_dump();
    tick();
    tick();
    dut->rst_n = 1;

    std::uint64_t cycles = 0;
    while (!ctx->gotFinish() && cycles < 1'000) {
        dut->en = 1;
        dut->x = static_cast<std::uint8_t>(cycles * 7);
        tick();
        ++cycles;
    }
    std::println("stopped after {} cycles at t={}",
                 cycles, ctx->time());
    std::println("sum={} finish={}", dut->sum,
                 ctx->gotFinish());
    dut->final();
    vcd->close();
    return ctx->gotFinish() ? 0 : 1;
}
```

Build it with Verilator's own make flow:

```sh
verilator --cc --exe --build -j 0 \
  --trace-vcd -Wall -CFLAGS -std=c++26 \
  acc.sv main.cpp
./obj_dir/Vacc
```

The build shows deprecation warnings from Verilator's own sources (explained below). The run prints `acc: sum=1071 passed 1000`, Verilator's `- acc.sv:12: Verilog $finish`, then `stopped after 19 cycles at t=210` and `sum=1197 finish=true`.

**What Verilator generates.** `Vacc.h` declares class `Vacc` with the ports as public reference members:

| port width | C++ member type |
|---|---|
| up to 8 bits | `CData&` |
| up to 16 | `SData&` |
| up to 32 | `IData&` |
| up to 64 | `QData&` |
| wider | `VlWide<N>&` (32-bit words) |

It has `eval()`, `final()` and `trace()`, and its constructor takes the context: `Vacc(VerilatedContext*, const char* name = "TOP")`. The context owns time, plusargs, the finish and error flags and the thread pool. One context is one independent simulation.

**Ownership and destruction order.** The model points into its context, and the trace is attached to the model, so they must go in the order trace, model, context.

Members are destroyed in reverse order of declaration, so declare `ctx_`, `dut_`, `trace_` in that order and the class gets it right on every path. `VerilatedFstC` and `VerilatedVcdC` close their file in their own destructors, so a `unique_ptr` to one is already RAII. Delete copy and move explicitly: a simulation has identity.

**The eval loop.** `eval()` evaluates whatever changed since the previous `eval()`; an edge is `clk` differing from its value at the last `eval()`.

Set `din` and raise `clk` before one `eval()`, and the flop samples the new `din`: deterministic, but not what the waveform suggests. Keep input changes and edges in separate evaluations.

Time moves only with `timeInc()`, in time-precision units (1 ps by default). Dump once per timestamp; a second dump prints:

```text
%Warning: previous dump at t=20, requesting
t=20, dump call ignored
```

**Tracing.** Three steps, in order: `traceEverOn(true)` before the model is built; the model Verilated with `--trace-fst` (CMake `TRACE_FST`) or `--trace-vcd`; then `dut->trace(tfp, 99)` and `open()`.

Both build flows define `VM_TRACE_FST` and `VM_TRACE_VCD` as 0 or 1, so one harness compiles with either or neither. The preprocessor is the right tool here, because the trace class only exists when its runtime is built in.

FST files are a fraction of VCD's size, but on Homebrew FST needs `lz4.h`, which Apple clang does not search for. The build fails with `fatal error: 'lz4.h' file not found` until the lz4 include and library directories are added; the starter `CMakeLists.txt` has the `find_path` and `find_library` lines. VCD needs nothing extra.

**Ending a run.** `$finish` sets `ctx->gotFinish()`, which your loop must check.

An `$error`, a failed assertion or `$fatal` under the default `fatalOnError(true)` prints `%Error: e.sv:3: Verilog $stop` and `Aborting...` and exits from inside `eval()`: no destructors, no closed trace. With `ctx->fatalOnError(false)` the same failure sets `gotFinish()` and `gotError()` and returns to you.

Call `final()` before the model goes; it runs SystemVerilog `final` blocks.

**Building with CMake.** `verilate()` adds the generated C++ and the Verilator runtime to a target. This version builds with no warnings:

```cmake
cmake_minimum_required(VERSION 3.28)
project(acc_sim LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 26)
# clangd reads it: K and grd work on Vacc members
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)
find_package(verilator REQUIRED
             HINTS $ENV{VERILATOR_ROOT})

add_executable(acc_sim main.cpp)
# Warnings for our code only: the Verilator
# runtime sources in this target aren't ours.
set_source_files_properties(main.cpp
  PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra")
# Verilator 5.054 writes C varargs as `...`
# without a comma, deprecated in C++26 (P3176).
target_compile_options(acc_sim PRIVATE
  -Wno-deprecated-missing-comma-variadic-parameter)
verilate(acc_sim SOURCES acc.sv
  TOP_MODULE acc PREFIX Vacc TRACE_VCD
  VERILATOR_ARGS -Wall)
# Verilator's headers as system headers, so
# -Wextra on main.cpp reports only our code.
target_include_directories(acc_sim SYSTEM BEFORE
  PRIVATE ${VERILATOR_ROOT}/include)
```

`verilate()` runs Verilator during `cmake` configure, to learn the file list, so RTL lint errors appear there; it runs again at build time when the RTL changes. `-Wall` inside `VERILATOR_ARGS` is Verilator's lint. GCC names the deprecation warning `-Wdeprecated-variadic-comma-omission`.

## Your task

Write `include/vtb/sim.hpp` and `tb/fifo_tb.cpp`; both starters compile, with TODOs. Then add the `fifo_tb` target to `CMakeLists.txt`, at the line the starter marks for stage 2:

```cmake
# Stage 2: the FIFO testbench.
add_executable(fifo_tb tb/fifo_tb.cpp)
target_compile_definitions(fifo_tb PRIVATE
  VTB_FIFO_DEPTH=${FIFO_DEPTH}
  VTB_FIFO_WIDTH=${FIFO_WIDTH})
target_include_directories(fifo_tb PRIVATE tb)
verilate(fifo_tb SOURCES rtl/fifo.sv
  TOP_MODULE fifo PREFIX Vfifo TRACE_FST
  VERILATOR_ARGS -Wall
  -GDEPTH=${FIFO_DEPTH} -GW=${FIFO_WIDTH})
vtb_target(fifo_tb tb/fifo_tb.cpp)
```

`vtb_target()` is defined in the starter `CMakeLists.txt`: it links the `vtb` library and applies the warning recipe and the lz4 paths from the worked example.

This stage also adds `rtl/fifo.sv`, a working FIFO with the SystemVerilog track's ports, built with `W=8`, `DEPTH=5`. If you passed that track's exercise 13, you may copy your own over it:

```sh
cp ~/learn/workspace/systemverilog/13-sync-fifo/fifo.sv \
  rtl/fifo.sv
```

The interface, with the starter's TODOs filled in:

```cpp
namespace vtb {

template <class D>
concept ClockedDut =
    requires(D& d) {
        d.clk = 1;
        d.rst_n = 1;
        d.eval();
        d.final();
    } &&
    std::constructible_from<D, VerilatedContext*,
                            const char*>;

struct SimOptions {
    std::string trace_path;  // empty: no waveform
    int argc = 0;
    char** argv = nullptr;   // for commandArgs()
    std::uint64_t half_period = 5;  // at least 2
};

template <ClockedDut Dut>
class Sim {
public:
    explicit Sim(const SimOptions& opt = {});
    ~Sim();  // final(); the trace then closes
    Sim(const Sim&) = delete;
    Sim& operator=(const Sim&) = delete;

    Dut* operator->();
    Dut& dut();
    const Dut& dut() const;
    VerilatedContext& context();

    // eval() now: no time step, no dump
    void settle();
    // one clock period (rule 3)
    void tick();
    // rst_n low for `cycles` ticks, then high
    void reset(unsigned cycles = 2);
    // tick until finished() or max; ticks done
    std::uint64_t run(std::uint64_t max_cycles);
    // $finish, $stop or an RTL error
    bool finished() const;
    // $error, $fatal or a failed assertion
    bool failed() const;
    std::uint64_t cycle() const;  // ticks so far
    std::uint64_t time() const;   // context time
};

// "+name=value" in argv gives "value"
std::optional<std::string_view> plusarg(
    int argc, char** argv, std::string_view name);

}  // namespace vtb
```

Rules for `Sim`:

1. The constructor calls `commandArgs` (when `argc > 0`), `fatalOnError(false)` and `traceEverOn(!trace_path.empty())`, builds the model, sets `clk = 0` and `rst_n = 1`, evaluates, and dumps at time 0.
2. A `trace_path` on a model built without tracing throws `std::invalid_argument`. `sim.hpp` compiles with `VM_TRACE_FST`, `VM_TRACE_VCD`, or neither set.
3. `tick()` from time t, with `h = half_period`: advance 1, eval, dump (inputs set since the last tick appear 1 unit after the falling edge); at t + h set `clk = 1`, eval, dump; at t + 2h set `clk = 0`, eval, dump; then `cycle()` + 1.
4. `reset(n)`, with n ≥ 1: `rst_n = 0` and `settle()` (the asynchronous reset acts at once), n ticks, `rst_n = 1`, `settle()`.
5. `run(max)` counts the tick in which `$finish` ran, and returns 0 if the simulation had already finished.
6. The destructor calls `final()` and never throws. Members are declared context, model, trace.

Rules for `tb/fifo_tb.cpp`:

1. `+trace=<path>` turns the waveform on; read it with `vtb::plusarg` before `Sim` is built. Fill `SimOptions` by assignment (`opt.argc = argc;`): GCC's `-Wextra` warns when a designated initializer skips a leading member, and the checks build with `-Werror`.
2. CMake defines `VTB_FIFO_DEPTH` and `VTB_FIFO_WIDTH` from the same variables that set `-GDEPTH` and `-GW`. `#error` if either is missing, and `static_assert(VTB_FIFO_WIDTH == 8)`.
3. A directed test with expected values written by hand: empty after reset; fill with `din` = 1, 2, … to `full` and `count == DEPTH` with `dout == 1`; a push while full changes nothing; drain in order; a pop while empty changes nothing; push and pop together when full and when empty.
4. A failed expectation prints `cycle <n>: <what>: got <x>, expected <y>`. Exit 0 only if every expectation held and `!sim.failed()`.

The waveform of `sim.reset()`, a push of 1, a push of 2 and a pop, as the reference harness writes it:

```text
t=0   clk=0 rst_n=1
t=1   rst_n=0            (asynchronous)
t=5   clk=1
t=10  clk=0
t=15  clk=1
t=20  clk=0
t=21  rst_n=1 push=1 din=1
t=25  clk=1 count=1 dout=1
t=30  clk=0
t=31  din=2
t=35  clk=1 count=2
t=40  clk=0
t=41  push=0 pop=1
t=45  clk=1 count=1 dout=2
t=50  clk=0
```

## What the checks test

Stage 1's checks run first. The stage 2 checks are in `tests/stage2/`; `tests/rtl/counter.sv` is a provided counter that counts rising edges while `en` is high, with `LIMIT` and `ERROR_AT` parameters. The checks build every model with VCD tracing, so `sim.hpp` must handle `VM_TRACE_VCD` as well as FST.

- **s2.sim_construct**: `ClockedDut<Vcounter>` holds and `ClockedDut<int>` doesn't; `Sim` is neither copyable nor movable; after construction time is 0, cycle 0, `clk == 0` and `rst_n == 1`. A failure usually means the concept is too strict, copy isn't deleted, or the constructor doesn't set the inputs.
- **s2.sim_timing**: with `en = 1`, three ticks give `time() == 30` and a count of 3; then `en = 0` and a fourth tick. In the VCD, `clk` rises at 5, 15, 25 and 35 and falls at 10, 20, 30 and 40; `en` rises at 1 and falls at 31; and there is no `dump call ignored` warning. A failure usually means an input and the clock change in one eval, or `settle()` dumps.
- **s2.sim_reset**: three ticks, then `reset(3)`: the count is 0 at t=31 (before any edge), stays 0 through the reset ticks, `rst_n` falls at 31 and rises at 61, `time()` is 60 after `reset()`, and one more tick counts 1. A failure usually means `rst_n` isn't settled before ticking.
- **s2.sim_finish**: the counter calls `$finish` at `LIMIT=37`; `run(1000)` right after `reset(1)` returns 37, `finished()` is true and `failed()` false, and a second `run(5)` returns 0. A failure usually means the loop ignores `gotFinish()`, or is off by one.
- **s2.sim_error**: the counter `$error`s at 5; `run(100)` returns 5, `finished()` and `failed()` are true, the process exits normally (no `Aborting...`), and the VCD's last timestamp is the time of the last tick. A failure usually means `fatalOnError` is still on.
- **s2.sim_trace_off**: a `trace_path` on a model built without tracing throws `std::invalid_argument`. A failure usually means rule 2 is missing.
- **s2.plusarg**: `+trace=w.fst` gives `w.fst`, `+seed=7` gives `7`, `+tracer=1` doesn't match `trace=`, and an absent name gives `std::nullopt`. A failure usually means the prefix was matched without the `=`.
- **s2.fifo_directed**: your `fifo_tb` on `rtl/fifo.sv` exits 0, and `+trace=s2.vcd` writes a non-empty file. A failure usually means an expectation is wrong; draw the cycle.
- **s2.fifo_catches_overflow**: your `fifo_tb` on `tests/rtl/fifo_bug_overflow.sv`, which accepts a push when full, exits 1 with a `cycle <n>` line. A failure usually means nothing checks a push while full.
- **s2.own_cmake**: your `CMakeLists.txt` configures in `build/own` and builds target `fifo_tb`. A failure usually means the target name, or the `-G` and `-D` values, differ from the snippet above.

## Run it by hand

```sh
cd ~/learn/workspace/cpp-verilator
cmake -S . -B build
cmake --build build -j --target fifo_tb
ln -sf build/compile_commands.json .
./build/fifo_tb +trace=wave.fst
surfer wave.fst
```

The symlink lets clangd find the generated `Vfifo.h`, so `K` on `sim->count` shows `CData&`. In Surfer the signals are under `TOP.fifo`; in nvim, `<leader>ro` lists the CMake tasks.

The same build without CMake. Paths must be absolute, because the generated makefile runs inside `obj_dir`:

```sh
B=$(brew --prefix)
verilator --cc --exe --build -j 0 \
  --trace-fst -Wall -GDEPTH=5 -GW=8 \
  -CFLAGS "-std=c++26 -I$PWD/include" \
  -CFLAGS "-DVTB_FIFO_DEPTH=5" \
  -CFLAGS "-DVTB_FIFO_WIDTH=8" \
  -CFLAGS "-I$B/include" -LDFLAGS "-L$B/lib" \
  rtl/fifo.sv tb/fifo_tb.cpp
./obj_dir/Vfifo +trace=wave.fst
```

## When it goes wrong

- **`fatal error: 'lz4.h' file not found`**: FST on Homebrew without the lz4 paths. Keep the starter's `find_path` and `find_library` lines, or use `TRACE_VCD`.
- **`dump call ignored`**: two dumps at one timestamp, usually a `settle()` that dumps.
- **`Verilog $stop`, then `Aborting...`, and a short waveform**: `fatalOnError(false)` is missing.
- **`din` changes exactly on the rising edge**: an input and `clk` changed before the same `eval()`.
- **A crash in `~VerilatedContext`**: member order. `grd` on the members and check they are declared context, model, trace.
- **Expectations off by one cycle**: after `tick()` you see the state after the edge. Write the cycle out, like the waveform above, before writing the check.
- **`Exiting due to N warning(s)` during `cmake`**: Verilator lint, at configure time.
- **`missing initializer for member`** (GCC, on `SimOptions`): a designated initializer that skips a leading member; assign the fields instead.
- **To debug**: `<leader>db` on the failing check, `<leader>dc`, "Debug an executable…", `build/fifo_tb`. `grd` on `sim->count` opens the generated `Vfifo.h`; `]d` walks compiler errors.

## Go deeper

The Verilator guide (`learn docs sv`) is a set of RST files:

```text
~/learn/docs/sv/verilator/docs/guide/
```

- **connecting.rst**: "Connecting to C++" and "Wrappers and Model Evaluation Loop".
- **verilating.rst**: every `verilate()` option.
- **faq.rst**: "How do I generate waveforms (traces) in C++?" and the FST question after it.
- **exe_verilator.rst**: `--build`, `--binary`, `--trace-fst`.
- **exe_sim.rst**: the `+verilator+` run-time arguments.

The guide follows Verilator's development branch, so an option may be newer than the installed 5.054.

cppreference, under `~/learn/docs/cppreference/reference/en/`:

```text
cpp/memory/unique_ptr.html
cpp/language/destructor.html
cpp/language/raii.html
```

Verilator's examples and headers sit in its install. `learn docs sv` finds the examples; from a shell:

```sh
V=$(verilator --getenv VERILATOR_ROOT)
ls $V/examples $V/include
```

- **examples/make_tracing_c/sim_main.cpp**: comments every context call.
- **examples/cmake_tracing_c/CMakeLists.txt**: the smallest `verilate()` project.
- **include/verilated.h, line 513**: `class VerilatedContext` and its whole API.

A Verilator 4 testbench to compare with yours:

```text
~/learn/projects/sv/picorv32/testbench.cc
```

List what your harness fixes in its 40 lines: the global `Verilated::` API, `new` without `delete`, `exit(0)` skipping `final()` and the destructors, plusargs compared with `strcmp`. Its `Makefile`, line 81, shows the make flow.

Stretch goals (unchecked):

- Two `Sim<Vfifo>` in one process, with independent time.
- Build with `--x-initial unique` and run with `+verilator+rand+reset+2` to see the FIFO memory randomized at time 0.
- Measure the cost of tracing compiled in but switched off.
