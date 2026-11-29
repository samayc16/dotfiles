# Stage 2 · Verilate the FIFO and drive it from C++

At the end of this stage `build/fifo_tb` runs the FIFO RTL under your RAII harness `vtb::Sim<Vfifo>`:
reset, a clock with a fixed timing contract, a directed test, and an FST waveform on request.

## Where this shows up for real

Verilator turns synthesizable RTL into a C++ class, and you write `main()`. Most open-source cores
and many internal flows run their tests this way: much faster than an event-driven simulator for
this kind of code, free on every CI machine, and the testbench is ordinary C++. The price is that
nothing schedules the testbench: you own time, the clock, the order of evaluation and the cleanup.

So the harness is worth writing once. Hand-rolled Verilator mains get the same things wrong: an
input and the clock changed before one `eval()`, so the edge samples the new value; `final()` never
called, so `final` blocks never run; the process exiting on an RTL `$error` before the trace is
closed, so the waveform of the failure is cut short; the old global `Verilated::` API, which breaks
once a second model shares the process. A class whose destructor does the cleanup fixes the last
three on every path out, including an early `return 1`.

## What you'll learn

- **`VerilatedContext` and the generated model**: what Verilator generates and who owns what.
- **`std::unique_ptr` and destruction order**: the context outlives the model; the trace closes first.
- **The eval loop**: time, edges and settling as a race-free discipline you control.
- **Tracing from C++**: FST or VCD waveforms that survive a failing run.
- **`$finish`, `$error` and `fatalOnError`**: how the RTL ends a run, and how to keep control.
- **CMake `verilate()` and `verilator --build`**: two ways to build, and the flags that bite.

## Concepts, worked through

The example drives an accumulator that calls `$finish` once its sum passes 1000 (not the FIFO).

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
    if (sum > W'(1000)) begin $display("acc: sum=%0d passed 1000", sum); $finish; end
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
    ctx->commandArgs(argc, argv);  // +verilator+seed+N and your own +plusargs
    ctx->traceEverOn(true);        // before the model exists, so it builds trace code paths
    auto dut = std::make_unique<Vacc>(ctx.get(), "TOP");
    auto vcd = std::make_unique<VerilatedVcdC>();
    dut->trace(vcd.get(), 99);
    vcd->open("acc.vcd");

    auto eval_dump = [&] { dut->eval(); vcd->dump(ctx->time()); };
    auto tick = [&] {  // period 10: inputs settle at +1, rise at +5, fall at +10
        ctx->timeInc(1); eval_dump();
        ctx->timeInc(4); dut->clk = 1; eval_dump();
        ctx->timeInc(5); dut->clk = 0; eval_dump();
    };

    dut->clk = 0; dut->rst_n = 0; dut->en = 0; dut->x = 0;
    eval_dump();
    tick(); tick();
    dut->rst_n = 1;

    std::uint64_t cycles = 0;
    while (!ctx->gotFinish() && cycles < 1'000) {
        dut->en = 1;
        dut->x = static_cast<std::uint8_t>(cycles * 7);
        tick();
        ++cycles;
    }
    std::println("stopped after {} cycles at t={} with sum={}, finish={}", cycles, ctx->time(), dut->sum, ctx->gotFinish());
    dut->final();
    vcd->close();
    return ctx->gotFinish() ? 0 : 1;
}
```

`verilator --cc --exe --build -j 0 --trace-vcd -Wall -CFLAGS -std=c++26 acc.sv main.cpp` builds
`obj_dir/Vacc` (with deprecation warnings from Verilator's own sources, see below). It prints
`acc: sum=1071 passed 1000`, `- acc.sv:10: Verilog $finish`, then
`stopped after 19 cycles at t=210 with sum=1197, finish=true`.

**What Verilator generates.** `Vacc.h` declares class `Vacc` with the ports as public reference
members: `CData&` up to 8 bits, `SData&` to 16, `IData&` to 32, `QData&` to 64, `VlWide<N>&` (32-bit
words) beyond. It has `eval()`, `final()` and `trace()`, and its constructor takes the context:
`Vacc(VerilatedContext*, const char* name = "TOP")`. The context owns time, plusargs, the finish and
error flags and the thread pool; one context is one independent simulation.

**Ownership and destruction order.** The model points into its context and the trace is attached
to the model, so they must go trace, model, context. Members are destroyed in reverse order of
declaration, so declare `ctx_`, `dut_`, `trace_` in that order and the class gets it right on every
path. `VerilatedFstC` and `VerilatedVcdC` close their file in their destructors, so a `unique_ptr`
to one is already RAII. Delete copy and move explicitly: a simulation has identity.

**The eval loop.** `eval()` evaluates whatever changed since the previous `eval()`; an edge is `clk`
differing from its value at the last `eval()`. Set `din` and raise `clk` before one `eval()` and the
flop samples the new `din`: deterministic, but not what the waveform suggests. Keep input changes
and edges in separate evaluations. Time moves only with `timeInc()`, in time-precision units (1 ps
by default). Dump once per timestamp: a second dump prints
`%Warning: previous dump at t=20, requesting t=20, dump call ignored`.

**Tracing.** `traceEverOn(true)` before the model is built, the model Verilated with `--trace-fst`
(CMake `TRACE_FST`) or `--trace-vcd`, then `dut->trace(tfp, 99)` and `open()`. Both build flows
define `VM_TRACE_FST` and `VM_TRACE_VCD` as 0 or 1, so one harness compiles with either or neither;
the preprocessor is right here because the trace class only exists when its runtime is built in.
FST is a fraction of VCD's size, but on Homebrew it needs `lz4.h`, which Apple clang does not search
for: `fatal error: 'lz4.h' file not found` until the lz4 include and library directories are added
(the starter `CMakeLists.txt` has the `find_path`/`find_library` lines). VCD needs nothing extra.

**Ending a run.** `$finish` sets `ctx->gotFinish()`, which your loop must check. An `$error`, a
failed assertion or `$fatal` under the default `fatalOnError(true)` prints `%Error: e.sv:3: Verilog
$stop` and `Aborting...` and exits from inside `eval()`: no destructors, no closed trace. With
`ctx->fatalOnError(false)` it sets `gotFinish()` and `gotError()` and returns to you. Call `final()`
before the model goes; it runs SystemVerilog `final` blocks.

**Building with CMake.** `verilate()` adds the generated C++ and the Verilator runtime to a target.
This version builds with no warnings:

```cmake
cmake_minimum_required(VERSION 3.28)
project(acc_sim LANGUAGES CXX)
set(CMAKE_CXX_STANDARD 26)
set(CMAKE_EXPORT_COMPILE_COMMANDS ON)  # clangd reads it: K and grd work on Vacc members
find_package(verilator REQUIRED HINTS $ENV{VERILATOR_ROOT})

add_executable(acc_sim main.cpp)
# Warnings for our code only: the Verilator runtime sources compiled into this target aren't ours.
set_source_files_properties(main.cpp PROPERTIES COMPILE_OPTIONS "-Wall;-Wextra")
# Verilator 5.054 declares C varargs as `...` without a comma, which C++26 deprecates (P3176).
target_compile_options(acc_sim PRIVATE -Wno-deprecated-missing-comma-variadic-parameter)
verilate(acc_sim SOURCES acc.sv TOP_MODULE acc PREFIX Vacc TRACE_VCD VERILATOR_ARGS -Wall)
# Verilator's headers as system headers, so -Wextra on main.cpp reports only our code.
target_include_directories(acc_sim SYSTEM BEFORE PRIVATE ${VERILATOR_ROOT}/include)
```

`verilate()` runs Verilator during `cmake` configure (to learn the file list), so RTL lint errors
appear there, and again at build time when the RTL changes. `-Wall` in `VERILATOR_ARGS` is
Verilator's lint. GCC names the deprecation warning `-Wdeprecated-variadic-comma-omission`.

## Your task

Write `include/vtb/sim.hpp` and `tb/fifo_tb.cpp`, and add a `fifo_tb` target to `CMakeLists.txt`.
This stage adds `rtl/fifo.sv`: your FIFO from the SystemVerilog track if you passed exercise 13,
otherwise the reference, with unchanged ports, built with `W=8`, `DEPTH=5`.

```cpp
namespace vtb {

template <class D>
concept ClockedDut = requires(D& d) {
    d.clk = 1;
    d.rst_n = 1;
    d.eval();
    d.final();
} && std::constructible_from<D, VerilatedContext*, const char*>;

struct SimOptions {
    std::string trace_path;          // empty: no waveform
    int argc = 0;
    char** argv = nullptr;           // given to commandArgs() before the model is built
    std::uint64_t half_period = 5;   // time-precision units, at least 2
};

template <ClockedDut Dut>
class Sim {
public:
    explicit Sim(const SimOptions& opt = {});
    ~Sim();                                        // final(); the trace then closes
    Sim(const Sim&) = delete;
    Sim& operator=(const Sim&) = delete;

    Dut* operator->();
    Dut& dut();
    const Dut& dut() const;
    VerilatedContext& context();

    void settle();                                 // eval() now: no time step, no dump
    void tick();                                   // one clock period (rule 3)
    void reset(unsigned cycles = 2);               // rst_n low for `cycles` ticks, then high
    std::uint64_t run(std::uint64_t max_cycles);   // tick until finished() or max; returns ticks done
    bool finished() const;                         // $finish, $stop or an RTL error
    bool failed() const;                           // an RTL error: $error, $fatal, assertion
    std::uint64_t cycle() const;                   // ticks since construction
    std::uint64_t time() const;                    // context time
};

// "+name=value" in argv gives "value"; absent gives std::nullopt.
std::optional<std::string_view> plusarg(int argc, char** argv, std::string_view name);

}  // namespace vtb
```

Rules for `Sim`:

1. The constructor calls `commandArgs` (when `argc > 0`), `fatalOnError(false)` and
   `traceEverOn(!trace_path.empty())`, builds the model, sets `clk = 0`, `rst_n = 1`, evaluates and
   dumps at time 0. A `trace_path` on a model built without tracing throws `std::invalid_argument`.
2. `sim.hpp` compiles with `VM_TRACE_FST`, `VM_TRACE_VCD`, or neither set.
3. `tick()` from time t, with `h = half_period`: advance 1, eval, dump (inputs set since the last
   tick appear 1 unit after the falling edge); at t + h set `clk = 1`, eval, dump; at t + 2h set
   `clk = 0`, eval, dump; then `cycle()` + 1.
4. `reset(n)`, n ≥ 1: `rst_n = 0` and `settle()` (the asynchronous reset acts at once), n ticks,
   `rst_n = 1`, `settle()`.
5. `run(max)` counts the tick in which `$finish` ran, and returns 0 if already finished.
6. The destructor calls `final()` and never throws; members are declared context, model, trace.

Rules for `tb/fifo_tb.cpp`:

1. `+trace=<path>`, read with `vtb::plusarg` before `Sim` is built, turns the waveform on.
2. CMake defines `VTB_FIFO_DEPTH` and `VTB_FIFO_WIDTH` from the variables that set `-GDEPTH` and
   `-GW`; `#error` if either is missing; `static_assert(VTB_FIFO_WIDTH == 8)`.
3. A directed test with expected values written by hand: empty after reset; fill with `din` = 1, 2,
   … to `full` and `count == DEPTH` with `dout == 1`; a push while full changes nothing; drain in
   order; a pop while empty changes nothing; push and pop together when full and when empty.
4. A failed expectation prints `cycle <n>: <what>: got <x>, expected <y>`. Exit 0 only if all held
   and `!sim.failed()`.

The waveform of `sim.reset(); push 1, then 2; pop`, as the reference harness writes it:

```text
t=0  clk=0 rst_n=1        t=21 rst_n=1 push=1 din=1   t=25 clk=1 count=1 dout=1   t=30 clk=0
t=1  rst_n=0 (async)      t=31 din=2                  t=35 clk=1 count=2          t=40 clk=0
t=5  clk=1   t=10 clk=0   t=41 push=0 pop=1           t=45 clk=1 count=1 dout=2   t=50 clk=0
```

## What the checks test

Stage 1's checks run first. `tests/rtl/counter.sv` is a provided counter with `LIMIT` and
`ERROR_AT` parameters.

| check (`ctest -R`) | verifies | a failure usually means |
|---|---|---|
| `s2.sim_construct` | `ClockedDut<Vcounter>`, not `ClockedDut<int>`; `Sim` not copyable or movable; time 0, cycle 0, `clk == 0` | concept too strict; copy not deleted |
| `s2.sim_timing` | counter with `TRACE_VCD`: after 3 ticks `time() == 30`, count 3; `clk` rises at 5, 15, 25 and falls at 10, 20, 30; an input set between ticks changes at 11; no `dump call ignored` | input and clock in one eval; `settle()` dumps |
| `s2.sim_reset` | `reset(3)` zeroes a running counter before the first tick and holds it 3 ticks | `rst_n` not settled |
| `s2.sim_finish` | `$finish` at `LIMIT=37`: `run(1000)` after `reset()` returns 37, `finished()` | loop ignores `gotFinish()` |
| `s2.sim_error` | `$error` at 5: `finished()` and `failed()`, normal exit (no `Aborting...`), VCD has the last timestamp | `fatalOnError` left on |
| `s2.sim_trace_off` | `trace_path` on an untraced model throws `std::invalid_argument` | rule 1 |
| `s2.plusarg` | `+trace=w.fst` gives `w.fst`; `+tracer=1` doesn't match `trace=`; absent is `nullopt` | prefix matched without `=` |
| `s2.fifo_directed` | your `fifo_tb` on `rtl/fifo.sv` exits 0; `+trace=s2.fst` writes a non-empty file | an expectation is wrong |
| `s2.fifo_catches_overflow` | on `tests/rtl/fifo_bug_overflow.sv` (accepts a push when full): exit 1, a `cycle <n>:` line | no check of push-while-full |
| `s2.own_cmake` | `cmake -S . -B build/own` and `--build build/own --target fifo_tb` succeed | target name, `-G`/`-D` mismatch |

## Run it by hand

```sh
cd ~/learn/workspace/cpp-verilator
cmake -S . -B build && cmake --build build -j --target fifo_tb
ln -sf build/compile_commands.json .      # clangd: K on sim->count shows CData&
./build/fifo_tb +trace=wave.fst && surfer wave.fst
```

Without CMake (absolute paths: the generated makefile runs inside `obj_dir`):

```sh
verilator --cc --exe --build -j 0 --trace-fst -Wall -GDEPTH=5 -GW=8 \
  -CFLAGS "-std=c++26 -I$PWD/include -DVTB_FIFO_DEPTH=5 -DVTB_FIFO_WIDTH=8 -I$(brew --prefix)/include" \
  -LDFLAGS "-L$(brew --prefix)/lib" rtl/fifo.sv tb/fifo_tb.cpp
./obj_dir/Vfifo +trace=wave.fst
```

In Surfer the signals are under `TOP.fifo`. In nvim `<leader>ro` lists the CMake tasks.

## When it goes wrong

- **`fatal error: 'lz4.h' file not found`**: FST on Homebrew without the lz4 paths; keep the
  starter's `find_path`/`find_library` lines, or use `TRACE_VCD`.
- **`dump call ignored`**: two dumps at one time, usually a `settle()` that dumps.
- **`Verilog $stop` then `Aborting...`, and a short waveform**: `fatalOnError(false)` is missing.
- **`din` changes exactly on the rising edge**: input and `clk` changed before the same `eval()`.
- **A crash in `~VerilatedContext`**: member order; `grd` on the members.
- **Expectations off by one cycle**: after `tick()` you see the state after the edge. Write the cycle
  out like the waveform above first.
- **`Exiting due to N warning(s)` during `cmake`**: Verilator lint, at configure time.
- Debug: `<leader>db` on the failing check, `<leader>dc`, "Debug an executable…", `build/fifo_tb`;
  `grd` on `sim->count` opens the generated `Vfifo.h`; `]d` walks compiler errors.

## Go deeper

- Verilator guide (`learn docs sv`; files under `~/learn/docs/sv/verilator/docs/guide/`):
  `connecting.rst` ("Connecting to C++", "Wrappers and Model Evaluation Loop"), `verilating.rst`
  (every `verilate()` option), `faq.rst` ("How do I generate waveforms (traces) in C++?" and the FST
  question), `exe_verilator.rst` (`--build`, `--binary`), `exe_sim.rst` (`+verilator+` arguments).
  The guide follows Verilator's development branch, so an option may be newer than 5.054.
- cppreference: `cpp/memory/unique_ptr.html`, `cpp/language/destructor.html`, `cpp/language/raii.html`.
- Verilator's examples (`learn docs sv`, or `$(verilator --getenv VERILATOR_ROOT)/examples`):
  `make_tracing_c/sim_main.cpp` comments every context call; `cmake_tracing_c/CMakeLists.txt` is the
  smallest `verilate()` project. `include/verilated.h` line 513 starts `class VerilatedContext`.
- `~/learn/projects/sv/picorv32/testbench.cc`: a 40-line Verilator 4 main. List what your harness
  fixes: the global `Verilated::` API, `new` without `delete`, `exit(0)` skipping `final()` and the
  destructors, plusargs compared with `strcmp`. Its `Makefile` line 81 shows the make flow.
- Stretch (unchecked): two `Sim<Vfifo>` in one process with independent time; `--x-initial unique`
  plus `+verilator+rand+reset+2` to see the memory randomized at time 0; the cost of tracing compiled
  in but switched off.
