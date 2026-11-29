# Stage 5 · DPI-C, both ways

At the end of this stage a SystemVerilog testbench checks the FIFO RTL against your C++ model through `import "DPI-C"`. Model instances live behind `chandle`s, bursts arrive as open arrays, and every error is reported back into SV through an exported function, never as a crash.

## Where this shows up for real

A reference model written once in C++ ends up behind DPI in UVM testbenches on every simulator: instruction-set models, codecs, crypto and ML kernels arrive as C or C++ libraries that the SV predictor calls. Your model already runs in Verilator's C++ world; this stage puts it on the other side of the language boundary.

That boundary is a C ABI, and designing it well is the "scalable C" skill of this stage. C has no namespaces, overloading, exceptions, destructors or ownership in its types, so a C interface states everything by convention:

- an opaque handle per object;
- explicit create and destroy;
- inputs validated on the way in;
- errors reported rather than thrown;
- one header that both sides compile against.

The same rules make a good driver API or Python extension. Without them the failures land far from their cause: a hand-written prototype that disagrees with the SV declaration still links; a freed `chandle` is used again and crashes in another test; an exception unwinds through the simulator and aborts it; an export called without a scope is a hard error; a descending-range array is read backwards; X and Z quietly become 0.

## What you'll learn

- **`extern "C"` and the C ABI**: no mangling, no overloading, no exceptions, and why DPI needs that.
- **The DPI type mapping**: `svBit`, `svLogic`, `svBitVecVal`, `svLogicVecVal`, `chandle`, `string`, read from the generated header instead of guessed.
- **`chandle` lifetimes**: `unique_ptr::release()` hands ownership to SV; adoption takes it back.
- **Open arrays (`svOpenArrayHandle`)**: any length and any index range, walked in SV order.
- **`export`, `context` and `svScope`**: calling back into SV, with an RAII `ScopeGuard`.
- **Run time to compile time with `std::variant`**: a depth from SV picks a `Fifo<T, Depth>`.

## Concepts, worked through

The first example is a CRC-32 accumulator, not a FIFO, behind a `chandle`:

```systemverilog
module crc_tb;
  import "DPI-C" context function chandle
    crc_new(input int unsigned init);
  import "DPI-C" function void
    crc_free(input chandle h);
  import "DPI-C" context function int unsigned
    crc_update(input chandle h,
               input byte unsigned data[]);
  export "DPI-C" function sv_note;

  function void sv_note(input string msg);
    $display("[%0t] C says: %s", $time, msg);
  endfunction

  initial begin
    static byte unsigned msg[5:1] =
      '{"h", "e", "l", "l", "o"};
    static chandle crc;
    crc = crc_new(32'hffff_ffff);
    #10 $display("crc32(\"hello\") = %h",
                 crc_update(crc, msg) ^ 32'hffff_ffff);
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
// the generated prototypes: a mismatch is a compile error
#include "Vcrc_tb__Dpi.h"

namespace {
// Sets the DPI scope while it lives, then restores the
// previous one, on every path out.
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
    // saved in a context call, for later non-context ones
    svScope home;
    void add(std::uint8_t b) {
        state ^= b;
        for (int i = 0; i < 8; ++i)
            state = (state >> 1) ^
                    (0xedb88320u & (0u - (state & 1u)));
    }
};
}  // namespace

extern "C" {

void* crc_new(unsigned init) {
    try {
        auto crc = std::make_unique<Crc>(
            Crc{init, svGetScope()});
        return crc.release();  // ownership crosses to SV
    } catch (const std::exception& e) {
        // std::bad_alloc must not unwind into the simulator
        sv_note(e.what());
        return nullptr;
    }
}

// Not a context import: no scope unless we set one.
void crc_free(void* h) {
    // ownership comes back, and ends at the closing brace
    std::unique_ptr<Crc> owned{static_cast<Crc*>(h)};
    ScopeGuard in_tb{owned->home};
    sv_note(std::format("freed, final state {:#010x}",
                        owned->state)
                .c_str());
}

unsigned crc_update(void* h,
                    const svOpenArrayHandle data) {
    auto* crc = static_cast<Crc*>(h);
    const int left = svLeft(data, 1);
    const int right = svRight(data, 1);
    // SV order is left to right; memory is low to high
    const int step = left <= right ? 1 : -1;
    for (int i = left; i != right + step; i += step) {
        const void* p = svGetArrElemPtr1(data, i);
        crc->add(*static_cast<const std::uint8_t*>(p));
    }
    sv_note(std::format("{} bytes, index range [{}:{}]",
                        svSize(data, 1), left, right)
                .c_str());
    return crc->state;
}

}  // extern "C"
```

Build and run it:

```sh
verilator --binary -j 0 -Wall \
  -CFLAGS -std=c++26 \
  -MAKEFLAGS CFG_CXXFLAGS_COROUTINES=-std=c++26 \
  crc_tb.sv crc_dpi.cpp
./obj_dir/Vcrc_tb
```

It prints `[10] C says: 5 bytes, index range [5:1]`, then `crc32("hello") = 3610a686` (what Python's `zlib.crc32(b"hello")` gives), then `[10] C says: freed, final state 0xc9ef5979`.

**`extern "C"`.** C++ encodes parameter types in symbol names so it can overload. `nm` on macOS, which prefixes every symbol with `_`, shows `void step(void*, bool)` as `__Z4stepPvb` and the `extern "C"` version as plain `_step`: the name the simulator looks up.

Include the header Verilator generates, `V<prefix>__Dpi.h`, and the compiler checks each definition against the SV declaration; a mismatch is `error: conflicting types for 'step'`. The header is named after the model's prefix, so give every testbench that shares a bridge the same `PREFIX`: this stage Verilates both of its testbenches as `Vtb_dpi`. (Verilator 5.054 also defines a macro, `VM_PREFIX_INCLUDE_DPI`, that names the header; this track doesn't rely on it.)

You can't add `noexcept` to these definitions: the generated declarations lack it, and the compiler rejects the mismatch. So catch inside, as `crc_new` does. Nothing may unwind into the simulator.

**The type mapping**, as Verilator 5.054 generates it for inputs:

| SV formal | C parameter |
|---|---|
| `int` | `int` |
| `int unsigned` | `unsigned int` |
| `longint` | `long long` |
| `bit` | `svBit` (a `uint8_t`) |
| `logic` | `svLogic` (a `uint8_t`) |
| `bit [31:0]` | `const svBitVecVal*` |
| `logic [31:0]` | `const svLogicVecVal*` |
| `chandle` | `void*` |
| `string` | `const char*` |
| `T data[]` | `const svOpenArrayHandle` |

- **`svLogic`**: `sv_0`, `sv_1`, `sv_z`, `sv_x` are 0, 1, 2 and 3.
- **`svBitVecVal`**: 32-bit words, least significant first.
- **`svLogicVecVal`**: an `{aval, bval}` pair per word; a set `bval` bit is X or Z.
- **`const char*`**: valid only during the call; copy it if you keep it.
- **Open arrays**: query them with `svLeft`, `svRight`, `svSize` and `svGetArrElemPtr1`.

Verilator is a two-state simulator. It always passes `bval = 0`; an `'x` argument arrives as 0 or as a random value depending on `--x-assign` and `--x-initial`; a `'z` argument fails Verilation with `Unsupported tristate construct`. An X check in C still matters for the four-state simulators the same bridge will run on, so unit-test it with a hand-built `svLogicVecVal`.

**`chandle` lifetime.** `make_unique(...).release()` hands the pointer to SV, which owns the object by convention until `std::unique_ptr<Crc> owned{p}` adopts it back.

In between, nothing in C++ knows the object exists. A bridge that must survive misuse therefore keeps a registry of live handles: a handle that isn't in it is unknown or freed, and the registry's size at the end is the leak count.

**Open arrays.** Elements sit in memory by index value, lowest first, but SV's order is left to right of the declared range. For `msg[5:1]`, reading memory upward from `svLow` yields `"olleh"` (CRC `b69e1bf6`, the wrong answer); walking from `svLeft` to `svRight` gives `"hello"`.

**`export` and scope.** C may call an exported SV function only with a scope set. Inside a `context` import the scope is the caller's; anywhere else you call `svSetScope()` first. Without one, Verilator stops with:

```text
%Error: unknown:0: Testbench C called 'sv_note'
but scope wasn't set, perhaps due to dpi import
call without 'context', or missing svSetScope
(IEEE 1800-2023 35.5.3)
```

`svGetScope()` from a non-context import warns:

```text
%Warning: DPI C Function called by Verilog DPI
import with missing 'context' keyword.
```

Verilator can leave the last context call's scope in place, so a missing guard may appear to work; don't rely on it. `ScopeGuard` sets the scope saved at creation and restores the previous one.

**Run time to compile time.** SV passes the depth as an `int`, but `Fifo<T, Depth>` needs it at compile time. A `std::variant` over the supported depths bridges the two:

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

using AnyDelay = std::variant<Delay<int, 1>, Delay<int, 2>,
                              Delay<int, 4>>;

// A run-time number picks a compile-time type:
// try each alternative in turn.
template <std::size_t I = 0>
std::expected<AnyDelay, std::string> make_delay(
    std::size_t latency) {
    if constexpr (I == std::variant_size_v<AnyDelay>) {
        return std::unexpected("no model with latency " +
                               std::to_string(latency));
    } else {
        using D = std::variant_alternative_t<I, AnyDelay>;
        if (latency == D::latency)
            return AnyDelay{std::in_place_index<I>};
        return make_delay<I + 1>(latency);
    }
}

int main() {
    auto d = make_delay(2);
    for (int i = 10; i < 14; ++i) {
        // one instantiation per alternative type
        auto out = std::visit(
            [&](auto& alt) { return alt.step(i); }, *d);
        std::print("{} ", out.value_or(-1));
    }
    std::println("| {}", make_delay(3).error());
}
```

It prints `-1 -1 10 11 | no model with latency 3`. The recursion ends at the `if constexpr` branch, and `std::visit` instantiates the generic lambda once per alternative.

## Your task

Write `tb/dpi/fifo_dpi.cpp` and `include/vtb/dpi.hpp`; both starters compile, every DPI function a stub. Then add the `tb_dpi` target to `CMakeLists.txt`, at the line the starter marks for stage 5:

```cmake
# Stage 5: the SV testbench, calling the model
# through DPI-C.
add_executable(tb_dpi tb/dpi/fifo_dpi.cpp)
verilate(tb_dpi
  SOURCES rtl/fifo.sv tests/dpi/tb_dpi.sv
  TOP_MODULE tb_dpi PREFIX Vtb_dpi
  VERILATOR_ARGS --main --timing -Wall)
vtb_target(tb_dpi tb/dpi/fifo_dpi.cpp)
```

`--main --timing` makes Verilator write `main()` and run the SV testbench's delays; your C++ is only the bridge.

The testbenches `tests/dpi/tb_dpi.sv` and `tests/dpi/tb_dpi_misuse.sv` are provided and read-only. They declare:

```systemverilog
import "DPI-C" context function chandle
  fifo_model_new(input int depth);
import "DPI-C" context function void
  fifo_model_free(input chandle h);
import "DPI-C" context function void
  fifo_model_step(input chandle h, input bit push,
                  input bit [31:0] din, input bit pop);
import "DPI-C" context function int
  fifo_model_check(input chandle h,
                   input logic [31:0] dout,
                   input logic full, input logic empty,
                   input int count);
import "DPI-C" function int
  fifo_model_push_all(input chandle h,
                      input bit [31:0] data[]);
import "DPI-C" function int fifo_model_live();
// function void tb_error(input string msg);
export "DPI-C" function tb_error;
```

Verilator generates these prototypes in `Vtb_dpi__Dpi.h`:

```c
void* fifo_model_new(int depth);
void fifo_model_free(void* h);
void fifo_model_step(void* h, svBit push,
                     const svBitVecVal* din, svBit pop);
int fifo_model_check(void* h, const svLogicVecVal* dout,
                     svLogic full, svLogic empty,
                     int count);
int fifo_model_push_all(void* h,
                        const svOpenArrayHandle data);
int fifo_model_live();
void tb_error(const char* msg);
```

Your helpers:

```cpp
// include/vtb/dpi.hpp
namespace vtb::dpi {
// svSetScope(s) now, the previous scope back on exit
class ScopeGuard {
public:
    explicit ScopeGuard(svScope s);
    ~ScopeGuard();
    ScopeGuard(const ScopeGuard&) = delete;
    ScopeGuard& operator=(const ScopeGuard&) = delete;
};

// width 1..32
std::expected<std::uint32_t, std::string> known(
    const svLogicVecVal* v, int width);
std::expected<bool, std::string> known(svLogic v);

// calls f(svBitVecVal) per element, in SV order
template <class F>
void for_each_word(const svOpenArrayHandle h, F&& f);
}  // namespace vtb::dpi
```

Rules:

1. `fifo_dpi.cpp` includes `"Vtb_dpi__Dpi.h"`, so the compiler checks every definition against the SV declarations; both testbenches are built with `PREFIX Vtb_dpi`.
2. `fifo_model_new(depth)` supports depths 2, 4, 5, 8 and 16, through a `std::variant` with one `Fifo<std::uint32_t, D>` alternative per depth. Any other depth reports `fifo_model_new: no model for depth <d>` and returns null. It saves `svGetScope()` in the instance and registers the instance as live.
3. Every function that takes a handle checks it against the live set. In a context function, an unknown or freed handle reports `<function>: unknown or freed handle` and returns the failure value (`fifo_model_check` returns 1). `fifo_model_push_all` returns -1 without reporting.
4. `fifo_model_free` deletes and unregisters; a second free reports. `fifo_model_step` applies `step(push, din[0], pop)`.
5. `fifo_model_check` compares the DUT outputs with the model's state before the edge. X or Z on `full` or `empty` reports `full/empty: X or Z`. Then `full`, `empty` and `count` must match, and when the model isn't empty `dout` must equal `front()`, after `known(dout, 32)`.
6. Each difference is one `tb_error` call, `<field>: dut=<x> model=<y>`; `fifo_model_check` returns how many it made.
7. `fifo_model_push_all` pushes in SV order and returns how many were accepted. If any were dropped, it reports `push_all: <k> of <n> dropped (full)` through a `ScopeGuard` on the creator's scope.
8. `known(v, width)` fails with `X/Z in bits 0x<mask>` (for example `X/Z in bits 0x8`) when any `bval` bit below `width` is set; bits at or above `width` are ignored, in `aval` as well. `known(svLogic)` maps `sv_0` and `sv_1` to `false` and `true`, and fails with `"Z"` or `"X"`.
9. No exception leaves an `extern "C"` function: catch, report through `tb_error`, return the failure value.

The misuse testbench checks itself, one line per case, and ends with `ALL TESTS PASSED` or a `$fatal`. With the reference bridge it prints:

```text
  ✓ an unsupported depth gives null
  ✓ [3:9] into depth 4: 4 accepted, 3 dropped
  ✓ [3:9] pushes in SV order: 1 comes out first
  ✓ [9:3] into depth 5: 5 accepted
  ✓ [9:3] pushes in SV order: 9 comes out first
  ✓ an empty array pushes nothing
  ✓ a wrong dout is reported
  ✓ check after free is reported
  ✓ step after free is reported
  ✓ push_all after free returns -1
  ✓ a double free is reported
  ✓ a null handle is reported
  ✓ one handle is still live
  ✓ none after the last free
ALL TESTS PASSED
```

## What the checks test

Stages 1 to 4 run first. The checks are in `tests/stage5/` and `tests/dpi/`; the SV testbenches are built with ASan and UBSan around your bridge.

- **s5.dpi_unit**: `known()` on hand-built `svLogicVecVal`s (the X bits named in the error, bits above `width` ignored, `width` 32 keeping bit 31) and on all four `svLogic` values; nested `ScopeGuard`s set and restore in order, tested with fake scopes. A failure usually means mask arithmetic, or a guard that restores the wrong scope.
- **s5.dpi_header**: `tb/dpi/fifo_dpi.cpp` has a line `#include "Vtb_dpi__Dpi.h"`. A failure usually means hand-written prototypes instead of the generated ones.
- **s5.dpi_pass**: `tests/dpi/tb_dpi.sv` on `rtl/fifo.sv`, 600 random cycles, prints `ALL TESTS PASSED`: no mismatch, and no live handle at the end. A failure usually means check and step out of order, or a leak.
- **s5.dpi_mutant_overflow**, **s5.dpi_mutant_wrap**, **s5.dpi_mutant_both_at_one**: the same testbench on three mutants must fail, with `ERROR <field>: dut=` lines from your `tb_error` reports. A failure usually means `dout` or `count` isn't compared, or a difference isn't reported.
- **s5.dpi_misuse**: `tests/dpi/tb_dpi_misuse.sv` prints `ALL TESTS PASSED` (its 14 cases are listed above), and neither ASan nor UBSan reports anything. A failure usually means the open array walked from `svLow`, no live-handle registry, or a handle used after its free.
- **s5.own_cmake**: your `CMakeLists.txt` builds `tb_dpi`, and it passes. A failure usually means the target is missing, or `--main --timing` is.

## Run it by hand

```sh
cmake --build build -j --target tb_dpi
./build/tb_dpi
```

The misuse testbench, through Verilator's make flow:

```sh
verilator --binary -j 0 -Wall \
  --top-module tb_dpi_misuse --prefix Vtb_dpi \
  -CFLAGS "-std=c++26 -I$PWD/include" \
  -MAKEFLAGS CFG_CXXFLAGS_COROUTINES=-std=c++26 \
  tests/dpi/tb_dpi_misuse.sv tb/dpi/fifo_dpi.cpp
./obj_dir/Vtb_dpi
```

Both flags matter in the make flow. With `--timing`, which `--binary` implies, Verilator's makefile appends `-std=gnu++20` after your `-CFLAGS` whenever the design has delays, and then `std::expected` doesn't exist; the `-MAKEFLAGS` override replaces it. A design without delays gets no `-std` from Verilator at all, hence the `-CFLAGS`. CMake's `verilate()` has neither problem.

## When it goes wrong

- **`error: conflicting types for 'fifo_model_…'`**: your definition disagrees with the SV declaration. The generated header is right; `grD` on the name jumps to it.
- **Undefined symbol `_fifo_model_…` at link time**: the generated header isn't included and the definition is outside `extern "C"`, so it was mangled.
- **`scope wasn't set`**: an export called from a non-context import without a `ScopeGuard`.
- **`no template named 'expected'`** with `--binary`: the `-std=gnu++20` override above.
- **ASan `heap-use-after-free` in `fifo_model_*`**: a handle not checked against the live set. The stack names your line; `<leader>db` there, `<leader>dc`, "Debug an executable…", `obj_dir/Vtb_dpi`.
- **Bursts reversed for one range only**: memory walked from `svLow` instead of `svLeft` to `svRight`.

## Go deeper

In the Verilator guide, `connecting.rst`, read from "Direct Programming Interface (DPI)" through "DPI Header Isolation", and "Model Header Include Macros". `exe_verilator.rst`, option `--threads-dpi`, says which imports may run in parallel.

The DPI header itself:

```sh
V=$(verilator --getenv VERILATOR_ROOT)
less $V/include/vltstd/svdpi.h
```

- **lines 74 to 103**: the scalar and vector types.
- **from line 194**: the open-array queries.
- **from line 292**: the scope functions.

cppreference, under `~/learn/docs/cppreference/reference/en/`:

```text
cpp/language/language_linkage.html
cpp/utility/variant.html
cpp/utility/variant/visit.html
cpp/memory/unique_ptr/release.html
```

Type erasure in real code:

```text
~/learn/projects/cpp/argparse/
  include/argparse/argparse.hpp
```

- **argparse.hpp, lines 696 to 806**: default values held in `std::any` and read back with `any_cast`. Compare that open type erasure with your closed `std::variant`: which mistakes does each move from compile time to run time?

Stretch goals (unchecked):

- Handles that survive address reuse: an index plus a generation counter instead of a raw pointer.
- A plain C23 header, and a C program that drives the model without any SV.
- `fifo_model_live` as a `pure` import, and what `--threads-dpi pure` then allows.
