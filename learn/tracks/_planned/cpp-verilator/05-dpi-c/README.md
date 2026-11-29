# Stage 5 · DPI-C: the model behind a SystemVerilog testbench

At the end of this stage a SystemVerilog testbench checks the FIFO RTL against your C++ model through
`import "DPI-C"`: model instances live behind `chandle`s, bursts arrive as open arrays, and every
error is reported back into SV through an exported function, never as a crash.

## Where this shows up for real

A reference model written once in C++ ends up behind DPI in UVM testbenches on every simulator:
instruction-set models, codecs, crypto and ML kernels arrive as C or C++ libraries that the SV
predictor calls. Your model already runs in Verilator's C++ world; this stage puts it on the other
side of the language boundary.

That boundary is a C ABI, and designing it well is the "scalable C" skill of this stage. C has no
namespaces, overloading, exceptions, destructors or ownership in its types, so a C interface states
everything by convention: an opaque handle per object, explicit create and destroy, inputs validated
on the way in, errors reported rather than thrown, and one header both sides compile against. The
same rules make a good driver API or Python extension. Without them the failures are far from their
cause: a hand-written prototype that disagrees with the SV declaration still links; a freed
`chandle` is used again and crashes in another test; an exception unwinds through the simulator and
aborts it; an export called without a scope is a hard error; a descending-range array is read
backwards; X and Z quietly become 0.

## What you'll learn

- **`extern "C"` and the C ABI**: no mangling, no overloading, no exceptions, and why DPI needs that.
- **The DPI type mapping**: `svBit`, `svLogic`, `svBitVecVal`, `svLogicVecVal`, `chandle`, `string`,
  read from the generated header instead of guessed.
- **`chandle` lifetimes**: `unique_ptr::release()` hands ownership to SV, adoption takes it back.
- **Open arrays (`svOpenArrayHandle`)**: any length and any index range, walked in SV order.
- **`export`, `context` and `svScope`**: calling back into SV, with an RAII `ScopeGuard`.
- **Run time to compile time with `std::variant`**: a depth from SV picks a `Fifo<T, Depth>`.

## Concepts, worked through

The first example is a CRC-32 accumulator (not a FIFO) behind a `chandle`:

```systemverilog
module crc_tb;
  import "DPI-C" context function chandle crc_new(input int unsigned init);
  import "DPI-C" function void crc_free(input chandle h);
  import "DPI-C" context function int unsigned crc_update(input chandle h, input byte unsigned data[]);
  export "DPI-C" function sv_note;

  function void sv_note(input string msg);
    $display("[%0t] C says: %s", $time, msg);
  endfunction

  initial begin
    static byte unsigned msg[5:1] = '{"h", "e", "l", "l", "o"};
    static chandle crc;
    crc = crc_new(32'hffff_ffff);
    #10 $display("crc32(\"hello\") = %h", crc_update(crc, msg) ^ 32'hffff_ffff);
    crc_free(crc);
    $finish;
  end
endmodule
```

```cpp
#include <cstdint>
#include <exception>
#include <format>
#include <memory>
#include VM_PREFIX_INCLUDE_DPI  // generated prototypes: a signature mismatch becomes a compile error

namespace {
// Sets the DPI scope while it lives, then restores the previous one, on every path out.
class ScopeGuard {
public:
    explicit ScopeGuard(svScope s) : prev_{svSetScope(s)} {}
    ~ScopeGuard() { svSetScope(prev_); }
    ScopeGuard(const ScopeGuard&) = delete;
    ScopeGuard& operator=(const ScopeGuard&) = delete;

private:
    svScope prev_;
};

struct Crc {
    std::uint32_t state;
    svScope home;  // captured in a context call, so later non-context calls can still reach SV
    void add(std::uint8_t b) {
        state ^= b;
        for (int i = 0; i < 8; ++i) state = (state >> 1) ^ (0xedb88320u & (0u - (state & 1u)));
    }
};
}  // namespace

extern "C" {

void* crc_new(unsigned init) {
    try {
        return std::make_unique<Crc>(Crc{init, svGetScope()}).release();  // ownership crosses to SV
    } catch (const std::exception& e) {  // std::bad_alloc must not unwind into the simulator
        sv_note(e.what());
        return nullptr;
    }
}

void crc_free(void* h) {  // not a context import: there is no scope unless we set one
    std::unique_ptr<Crc> owned{static_cast<Crc*>(h)};  // ownership comes back and ends here
    ScopeGuard in_tb{owned->home};
    sv_note(std::format("freed, final state {:#010x}", owned->state).c_str());
}

unsigned crc_update(void* h, const svOpenArrayHandle data) {
    auto* crc = static_cast<Crc*>(h);
    const int left = svLeft(data, 1), right = svRight(data, 1);
    const int step = left <= right ? 1 : -1;  // SV order is left to right; memory order is low to high
    for (int i = left; i != right + step; i += step)
        crc->add(*static_cast<const std::uint8_t*>(svGetArrElemPtr1(data, i)));
    sv_note(std::format("{} bytes, index range [{}:{}]", svSize(data, 1), left, right).c_str());
    return crc->state;
}

}  // extern "C"
```

`verilator --binary -j 0 -Wall -CFLAGS -std=c++26 -MAKEFLAGS CFG_CXXFLAGS_COROUTINES=-std=c++26
crc_tb.sv crc_dpi.cpp && obj_dir/Vcrc_tb` prints `[10] C says: 5 bytes, index range [5:1]`,
`crc32("hello") = 3610a686` (what `zlib.crc32(b"hello")` gives), then
`[10] C says: freed, final state 0xc9ef5979`.

**`extern "C"`.** C++ encodes parameter types in symbol names so it can overload; `nm` on macOS
(which prefixes every symbol with `_`) shows `void step(void*, bool)` as `__Z4stepPvb`, and the
`extern "C"` version as plain `_step`, the name the simulator looks up. Include the header Verilator
generates, `V<prefix>__Dpi.h`, and the compiler checks each definition against the SV declaration: a
mismatch is `error: conflicting types for 'step'`. `#include VM_PREFIX_INCLUDE_DPI` names that header
for whichever top is being built, so one bridge serves several testbenches. You can't add `noexcept`
to these definitions (the generated declarations lack it and the compiler rejects the mismatch), so
catch inside, as `crc_new` does: nothing may unwind into the simulator.

**The type mapping**, as Verilator 5.054 generates it:

| SV formal (input) | C parameter | notes |
|---|---|---|
| `int`, `int unsigned`, `longint` | `int`, `unsigned int`, `long long` | by value |
| `bit` / `logic` | `svBit` / `svLogic` | `uint8_t`; `svLogic` is `sv_0 sv_1 sv_z sv_x` = 0 1 2 3 |
| `bit [31:0]` | `const svBitVecVal*` | 32-bit words, least significant first |
| `logic [31:0]` | `const svLogicVecVal*` | `{aval, bval}` per word; a set `bval` bit is X or Z |
| `chandle` / `string` | `void*` / `const char*` | the string is valid only during the call |
| `T data[]` | `const svOpenArrayHandle` | `svLeft`, `svRight`, `svSize`, `svGetArrElemPtr1` |

Verilator is two-state: it always passes `bval = 0`, an `'x` argument arrives as 0 or random
depending on `--x-assign` and `--x-initial`, and a `'z` argument fails Verilation (`Unsupported
tristate construct`). An X check in C still matters for the four-state simulators the same bridge
runs on; unit-test it with a hand-built `svLogicVecVal`.

**`chandle` lifetime.** `make_unique(...).release()` hands the pointer to SV, which owns the object by
convention until `std::unique_ptr<Crc> owned{p}` adopts it back. In between, nothing in C++ knows the
object exists, so a bridge that must survive misuse keeps a registry of live handles: a handle that
isn't in it is unknown or freed, and its size at the end is the leak count.

**Open arrays.** Elements sit in memory by index value, lowest first, but SV's order is left to right
of the declared range. For `msg[5:1]`, reading memory up from `svGetArrElemPtr1(data, svLow(data,
1))` yields `"olleh"` (CRC `b69e1bf6`, wrong); walking `svLeft` to `svRight` gives `"hello"`.

**`export` and scope.** C may call an exported SV function only with a scope set: inside a `context`
import it is the caller's, anywhere else you `svSetScope()` first. Without one Verilator stops with
`%Error: unknown:0: Testbench C called 'sv_note' but scope wasn't set, perhaps due to dpi import call
without 'context', or missing svSetScope (IEEE 1800-2023 35.5.3)`, and `svGetScope()` from a
non-context import warns `DPI C Function called by Verilog DPI import with missing 'context'
keyword`. Verilator can leave the last context call's scope in place, so a missing guard may seem to
work; don't rely on it. `ScopeGuard` sets the scope saved at creation and restores the old one.

**Run time to compile time.** SV passes the depth as an `int`; `Fifo<T, Depth>` needs it at compile
time. A `std::variant` over the supported depths bridges the two:

```cpp
#include <array>
#include <cstddef>
#include <expected>
#include <optional>
#include <print>
#include <string>
#include <variant>

template <class T, std::size_t Latency>
struct Delay {  // stage 1's worked example, trimmed
    static constexpr std::size_t latency = Latency;
    std::optional<T> step(std::optional<T> in) {
        auto out = stages[pos];
        stages[pos] = in;
        pos = (pos + 1) % Latency;
        return out;
    }
    std::array<std::optional<T>, Latency> stages{};
    std::size_t pos = 0;
};

using AnyDelay = std::variant<Delay<int, 1>, Delay<int, 2>, Delay<int, 4>>;

// A run-time number picks a compile-time type: try each alternative in turn.
template <std::size_t I = 0>
std::expected<AnyDelay, std::string> make_delay(std::size_t latency) {
    if constexpr (I == std::variant_size_v<AnyDelay>) {
        return std::unexpected("no model with latency " + std::to_string(latency));
    } else {
        using D = std::variant_alternative_t<I, AnyDelay>;
        if (latency == D::latency) return AnyDelay{std::in_place_index<I>};
        return make_delay<I + 1>(latency);
    }
}

int main() {
    auto d = make_delay(2);
    for (int i = 10; i < 14; ++i) {
        auto out = std::visit([&](auto& alt) { return alt.step(i); }, *d);  // one call per alternative type
        std::print("{} ", out.value_or(-1));
    }
    std::println("| {}", make_delay(3).error());
}
```

It prints `-1 -1 10 11 | no model with latency 3`. The recursion ends at the `if constexpr` branch,
and `std::visit` instantiates the generic lambda once per alternative.

## Your task

Write `tb/dpi/fifo_dpi.cpp` and `include/vtb/dpi.hpp`, and add a `tb_dpi` target to `CMakeLists.txt`:
`verilate(tb_dpi SOURCES rtl/fifo.sv tests/dpi/tb_dpi.sv TOP_MODULE tb_dpi PREFIX Vtb_dpi
VERILATOR_ARGS --main --timing)`. The testbenches `tests/dpi/tb_dpi.sv` and
`tests/dpi/tb_dpi_misuse.sv` are provided and read-only. They declare:

```systemverilog
import "DPI-C" context function chandle fifo_model_new(input int depth);
import "DPI-C" context function void    fifo_model_free(input chandle h);
import "DPI-C" context function void    fifo_model_step(input chandle h, input bit push,
                                                        input bit [31:0] din, input bit pop);
import "DPI-C" context function int     fifo_model_check(input chandle h, input logic [31:0] dout,
                                                         input logic full, input logic empty,
                                                         input int count);
import "DPI-C" function int             fifo_model_push_all(input chandle h, input bit [31:0] data[]);
import "DPI-C" function int             fifo_model_live();
export "DPI-C" function tb_error;       // function void tb_error(input string msg);
```

Verilator generates `void* fifo_model_new(int)`, `void fifo_model_free(void*)`,
`void fifo_model_step(void*, svBit, const svBitVecVal*, svBit)`,
`int fifo_model_check(void*, const svLogicVecVal*, svLogic, svLogic, int)`,
`int fifo_model_push_all(void*, const svOpenArrayHandle)`, `int fifo_model_live()` and
`void tb_error(const char*)`.

```cpp
// include/vtb/dpi.hpp
namespace vtb::dpi {
class ScopeGuard {                             // svSetScope(s) now, the previous scope back on exit
public:
    explicit ScopeGuard(svScope s);
    ~ScopeGuard();
    ScopeGuard(const ScopeGuard&) = delete;
    ScopeGuard& operator=(const ScopeGuard&) = delete;
};
std::expected<std::uint32_t, std::string> known(const svLogicVecVal* v, int width);  // width 1..32
std::expected<bool, std::string> known(svLogic v);
template <class F> void for_each_word(const svOpenArrayHandle h, F&& f);  // f(svBitVecVal), SV order
}  // namespace vtb::dpi
```

Rules:

1. `fifo_dpi.cpp` includes `VM_PREFIX_INCLUDE_DPI`, so the same file builds into both testbenches.
2. `fifo_model_new(depth)` supports depths 2, 4, 5, 8 and 16 through
   `std::variant<Fifo<std::uint32_t, 2>, …, Fifo<std::uint32_t, 16>>`; any other depth reports
   `fifo_model_new: no model for depth <d>` and returns null. It saves `svGetScope()` in the instance
   and registers it as live.
3. Every function taking a handle checks it against the live set. In a context function an unknown or
   freed handle reports `<function>: unknown or freed handle` and returns the failure value
   (`fifo_model_check` returns 1); `fifo_model_push_all` returns -1 without reporting.
4. `fifo_model_free` deletes and unregisters; a second free reports. `fifo_model_step` applies
   `step(push, din[0], pop)`.
5. `fifo_model_check` compares the DUT outputs with the model's state before the edge: X or Z on
   `full` or `empty` reports `full/empty: X or Z`; then `full`, `empty` and `count` must match, and
   `dout` must equal `front()` (after `known(dout, 32)`) when the model isn't empty. Each difference
   is one `tb_error` call, `<field>: dut=<x> model=<y>`; the return value is their number.
6. `fifo_model_push_all` pushes in SV order and returns how many were accepted; if any were dropped
   it reports `push_all: <k> of <n> dropped (full)` through a `ScopeGuard` on the creator's scope.
7. `known(v, width)` fails, naming the bits, when any `bval` bit below `width` is set; bits at or
   above `width` are ignored. `known(svLogic)` maps `sv_0`/`sv_1` to `false`/`true`, else fails with
   `"Z"` or `"X"`.
8. No exception leaves an `extern "C"` function: catch, report through `tb_error`, return the
   failure value.

On the misuse testbench the reference prints, among other lines (addresses vary):

```text
tb_error: fifo_model_new: no model for depth 3
tb_error: push_all: 3 of 7 dropped (full)
case descending range: first out checks 0
tb_error: fifo_model_check: unknown or freed handle 0x608000000120
tb_error: fifo_model_free: unknown or freed handle 0x608000000120
```

## What the checks test

Stages 1 to 4 run first. The DPI testbenches are built with ASan and UBSan.

| check (`ctest -R`) | verifies | a failure usually means |
|---|---|---|
| `s5.dpi_unit` | `known()` on hand-built `svLogicVecVal`s (X bits named, bits above `width` ignored, `width` 32) and on all four `svLogic` values; nested `ScopeGuard`s restore in order; `fifo_dpi.cpp` includes `VM_PREFIX_INCLUDE_DPI` | mask arithmetic; the guard restores the wrong scope |
| `s5.dpi_pass` | `tb_dpi.sv` on `rtl/fifo.sv`: `ALL TESTS PASSED`, exit 0, no live handles at the end | check and step out of order; a leak |
| `s5.dpi_mutants` | `tb_dpi.sv` on the overflow, wrap and both-at-one mutants: `tb_error` lines naming the field, then `FAILED` | `dout` or `count` not compared |
| `s5.dpi_misuse` | unsupported depth gives null and the message; `[3:9]`, `[9:3]` and empty arrays push in SV order; use after free and double free reported; no ASan report; `fifo_model_live()` counts the handle left | started at `svLow`; no registry |
| `s5.own_cmake` | your `CMakeLists.txt` builds `tb_dpi` and it passes | `--main --timing` missing |

## Run it by hand

```sh
cmake --build build -j --target tb_dpi && ./build/tb_dpi
verilator --binary -j 0 -Wall --top-module tb_dpi_misuse -CFLAGS "-std=c++26 -I$PWD/include" \
  -MAKEFLAGS CFG_CXXFLAGS_COROUTINES=-std=c++26 tests/dpi/tb_dpi_misuse.sv tb/dpi/fifo_dpi.cpp
./obj_dir/Vtb_dpi_misuse
```

Both flags matter in the make flow: with `--timing` (implied by `--binary`) Verilator's makefile
appends `-std=gnu++20` after your `-CFLAGS` whenever the design has delays, and then
`std::expected` doesn't exist; the `-MAKEFLAGS` override replaces it. A design without delays gets
no `-std` from Verilator at all, hence the `-CFLAGS`. CMake's `verilate()` has neither problem.

## When it goes wrong

- **`error: conflicting types for 'fifo_model_…'`**: your definition disagrees with the SV
  declaration. The generated header is right; `grD` on the name jumps to it.
- **Undefined symbol `_fifo_model_…` at link time**: the generated header isn't included and the
  definition is outside `extern "C"`, so it was mangled.
- **`scope wasn't set, perhaps due to dpi import call without 'context'`**: an export called from a
  non-context import without a `ScopeGuard`.
- **`no template named 'expected' in namespace 'std'`** with `--binary`: the `-std=gnu++20` override.
- **ASan `heap-use-after-free` in `fifo_model_*`**: a handle not checked against the live set. The
  stack names your line: `<leader>db` there, `<leader>dc`, "Debug an executable…",
  `obj_dir/Vtb_dpi_misuse`.
- **Bursts reversed for one range only**: memory walked from `svLow` instead of `svLeft` to `svRight`.

## Go deeper

- Verilator guide, `connecting.rst`: "Direct Programming Interface (DPI)" through "DPI Header
  Isolation", and "Model Header Include Macros". `exe_verilator.rst` `--threads-dpi` says which
  imports may run in parallel.
- `$(verilator --getenv VERILATOR_ROOT)/include/vltstd/svdpi.h`: the types at lines 74 to 103, open
  arrays from line 194, scope functions from line 292.
- cppreference: `cpp/language/language_linkage.html`, `cpp/utility/variant.html`,
  `cpp/utility/variant/visit.html`, `cpp/memory/unique_ptr/release.html`.
- `~/learn/projects/cpp/argparse/include/argparse/argparse.hpp` lines 696 to 806: default values held
  in `std::any` and read back with `any_cast`. Compare that open type erasure with your closed
  `std::variant`: which mistakes each moves from compile time to run time?
- Stretch (unchecked): handles that survive address reuse (an index plus a generation counter); a
  plain C23 header and a C program that drives the model without any SV; `fifo_model_live` as a
  `pure` import, and what `--threads-dpi pure` then allows.
