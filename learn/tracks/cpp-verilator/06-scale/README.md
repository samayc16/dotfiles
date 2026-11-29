# Stage 6 · Scale: a systolic array

At the end of this stage a `Fixed<IntBits, FracBits>` type and an `std::mdspan` matrix-multiply model check a provided N×N systolic array bit for bit, and you have measured where simulation speed comes from: Verilator's `--threads`, or independent simulations on separate threads.

## Where this shows up for real

ML accelerators, DSP datapaths and video pipelines compute in fixed point, and their golden models must reproduce the RTL's rounding and saturation exactly. A floating-point model that is "close enough" hides real bugs inside its tolerance and reports false ones outside it.

Saturation has a second trap: it is not associative, so the model must accumulate in the hardware's order. Against this stage's RTL (N = 4, random full-range operands), a model that sums exactly and clamps once at the end disagrees on 83 of 4 800 outputs; the in-order model agrees on all of them.

A systolic array is the canonical matrix engine: a grid of multiply-accumulate processing elements, operands flowing right and down, results accumulating in place.

Its testbench has the problems of every datapath block: a model over two-dimensional data (`std::mdspan` gives views with no copies); an interface wider than any integer (an 8×8 array's result port is 1 024 bits, which Verilator hands you as 32 words); and a variable wait for `out_valid`.

Then the regression has to be fast. Verilator's `--threads` splits one model across cores, which pays off for large designs and costs synchronisation on small ones. Independent seeds on independent threads, one `VerilatedContext` each, share nothing and scale with cores. Measure before you choose; `verilator_gantt` shows what the threaded model actually did.

## What you'll learn

- **Arithmetic on template parameters**: `Fixed<I1, F1> * Fixed<I2, F2>` returns `Fixed<I1 + I2, F1 + F2>`, so the type system tracks the binary point.
- **`std::conditional_t`**: the smallest integer that holds a format.
- **Saturation and rounding as part of a type**, and where C++26's own saturating functions stop.
- **Hidden friend operators and a defaulted `operator<=>`**: arithmetic types that read like `int`.
- **`std::mdspan`**: `m[i, j]`, static and dynamic extents, layouts, a transposed view of one buffer.
- **Verilator wide ports (`VlWide`)**: fields packed into 32-bit words.
- **`--threads`, `std::jthread` and `verilator_gantt`**: two kinds of parallelism, measured.

## Concepts, worked through

**A width-generic arithmetic type.** `UInt<Bits>` wraps like `logic [Bits-1:0]`. Your `Fixed` is signed and saturates, but uses the same machinery:

```cpp
#include <compare>
#include <cstdint>
#include <print>
#include <type_traits>

// Unsigned, Bits wide, wraps like logic [Bits-1:0].
template <int Bits>
class UInt {
    static_assert(Bits >= 1 && Bits <= 32, "1 to 32 bits");

public:
    using raw_type = std::conditional_t<
        Bits <= 8, std::uint8_t,
        std::conditional_t<Bits <= 16, std::uint16_t,
                           std::uint32_t>>;
    static constexpr std::uint64_t mask =
        (std::uint64_t{1} << Bits) - 1;

    constexpr UInt() = default;
    constexpr explicit UInt(std::uint64_t v)
        : raw_{static_cast<raw_type>(v & mask)} {}
    constexpr raw_type raw() const { return raw_; }

    friend constexpr UInt operator+(UInt a, UInt b) {
        return UInt{std::uint64_t{a.raw_} + b.raw_};
    }
    // the product needs Bits + B2 bits; the type says so
    template <int B2>
    friend constexpr UInt<Bits + B2> operator*(UInt a,
                                               UInt<B2> b) {
        return UInt<Bits + B2>{std::uint64_t{a.raw_} *
                               b.raw()};
    }
    friend constexpr auto operator<=>(UInt, UInt) = default;

private:
    raw_type raw_ = 0;
};

static_assert(UInt<4>{15} + UInt<4>{1} == UInt<4>{0});
static_assert(UInt<4>{3} < UInt<4>{9});
using Product = decltype(UInt<4>{} * UInt<6>{});
static_assert(std::is_same_v<Product, UInt<10>>);
static_assert(sizeof(UInt<12>) == 2);

int main() {
    const UInt<4> a{13}, b{7};
    std::println("13 + 7 = {} in 4 bits", (a + b).raw());
    std::println("13 * 7 = {} in 8 bits", (a * b).raw());
}
```

It prints `13 + 7 = 4 in 4 bits` and `13 * 7 = 91 in 8 bits`.

Operators defined as `friend` inside the class ("hidden friends") are found only by ADL on `UInt` arguments, which keeps overload sets small and error messages short. `= default` on `<=>` gives all six comparisons from one member.

Intermediate arithmetic happens in `std::uint64_t`, so it cannot overflow before the mask or the clamp.

C++26 adds saturating arithmetic for the standard integer types, but the two standard libraries here spell it differently: libc++ 21 has `std::add_sat` and `std::saturate_cast`, GCC 16's libstdc++ has `std::saturating_add` and `std::saturating_cast` (the functions were renamed during standardization). Code that must build with both can't use either yet. They also saturate only to a standard type's range, so a 12-bit format needs its own clamp anyway, and this track writes it.

libc++ has no `constexpr` `<cmath>` yet, so round by hand in `constexpr` code: add ±0.5, then truncate.

**`std::mdspan`.** A non-owning view that adds dimensions to a pointer:

```cpp
#include <array>
#include <cstddef>
#include <mdspan>
#include <print>

using std::size_t;
template <class T, size_t R, class L = std::layout_right>
using view = std::mdspan<T, std::dextents<size_t, R>, L>;

// y = W x for any layout of W: the loop says W[i, j].
template <class Layout>
void matvec(view<const int, 2, Layout> w,
            view<const int, 1> x, view<int, 1> y) {
    for (size_t i = 0; i < w.extent(0); ++i) {
        int acc = 0;
        for (size_t j = 0; j < w.extent(1); ++j)
            acc += w[i, j] * x[j];
        y[i] = acc;
    }
}

int main() {
    // one buffer, two views
    const std::array<int, 6> buf{1, 2, 3, 4, 5, 6};
    const std::array<int, 3> x3{1, 0, -1};
    const std::array<int, 2> x2{1, 1};
    std::array<int, 3> y{};

    // row-major 2x3, and its transpose: column-major 3x2
    view<const int, 2> rows(buf.data(), 2, 3);
    view<const int, 2, std::layout_left> cols(buf.data(),
                                              3, 2);
    std::println("rows[1, 2] = {}, cols[2, 1] = {}",
                 rows[1, 2], cols[2, 1]);

    matvec(rows, std::mdspan(x3.data(), 3),
           std::mdspan(y.data(), 2));
    std::println("W x   = [{}, {}]", y[0], y[1]);
    matvec(cols, std::mdspan(x2.data(), 2),
           std::mdspan(y.data(), 3));
    std::println("W^T x = [{}, {}, {}]", y[0], y[1], y[2]);

    // extents in the type, checked at compile time
    std::mdspan<const int, std::extents<size_t, 2, 3>> f(
        buf.data());
    static_assert(decltype(f)::static_extent(1) == 3);
}
```

It prints `rows[1, 2] = 6, cols[2, 1] = 6`, then `W x   = [-2, -2]` and `W^T x = [5, 7, 9]`.

The layout policy maps `[i, j]` to an offset: `layout_right` is row-major and `layout_left` column-major, so the same six ints viewed column-major are the transpose. Extents can be static (`std::extents<size_t, 2, 3>`, checked at compile time) or dynamic (`std::dextents`).

Template deduction does not convert. An `mdspan<int, …>` argument does not deduce against an `mdspan<const T, …>` parameter. Clang says:

```text
candidate template ignored: cannot deduce a
type for 'T' that would make 'const T' equal
'int'
```

Build `const` views for read-only inputs.

`std::submdspan` (C++26) is not in this libc++ yet.

**Wide ports.** A port wider than 64 bits is a `VlWide<Words>`, an array of 32-bit words, least significant first: bit i is bit `i % 32` of word `i / 32`. Ports up to 64 bits are plain integers (`IData`, `QData`), so your helper must take both.

```cpp
#include <cstdint>
#include <print>
#include <verilated.h>

// Bit i of a wide port is bit i % 32 of word i / 32,
// least significant word first. width <= 32 here.
std::uint32_t get_bits(const VlWide<3>& w, int lsb,
                       int width) {
    std::uint64_t two = w[lsb / 32];
    if (lsb / 32 + 1 < 3)
        two |= std::uint64_t{w[lsb / 32 + 1]} << 32;
    const auto mask = (std::uint64_t{1} << width) - 1;
    return static_cast<std::uint32_t>(
        (two >> (lsb % 32)) & mask);
}

int main() {
    VlWide<3> bus{};       // a `logic [95:0]` port in C++
    bus[0] = 0xdead'beef;  // bits 31:0
    bus[1] = 0x0000'1234;  // bits 63:32
    bus[2] = 0x8000'0000;  // bits 95:64
    std::println("bits [39:24] = {:#06x}, bit 95 = {}",
                 get_bits(bus, 24, 16),
                 get_bits(bus, 95, 1));
}
```

It needs only Verilator's headers, nothing to link:

```sh
V=$(verilator --getenv VERILATOR_ROOT)
c++ -std=c++26 -isystem $V/include wide.cpp
./a.out
```

It prints `bits [39:24] = 0x34de, bit 95 = 1`: a field may straddle two words.

**Parallel simulations.** Each thread builds its own context and model; nothing is shared, so nothing needs a lock. The design is the stage 2 accumulator without its `$finish` block:

```cpp
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <memory>
#include <print>
#include <random>
#include <thread>
#include <vector>
#include <Vacc.h>
#include <verilated.h>

// One whole simulation: its own context, model and
// engine. Nothing is shared, so nothing needs a lock.
std::uint64_t run_seed(std::uint64_t seed, int cycles) {
    auto ctx = std::make_unique<VerilatedContext>();
    auto dut = std::make_unique<Vacc>(ctx.get(), "TOP");
    std::mt19937_64 eng{seed};
    dut->rst_n = 0;
    dut->clk = 0;
    dut->eval();
    dut->rst_n = 1;
    for (int i = 0; i < cycles; ++i) {
        dut->en = 1;
        dut->x = static_cast<std::uint8_t>(eng());
        dut->clk = 1;
        dut->eval();
        dut->clk = 0;
        dut->eval();
    }
    dut->final();
    return dut->sum;
}

int main(int argc, char** argv) {
    const int jobs = argc > 1 ? std::atoi(argv[1]) : 1;
    constexpr int cycles = 2'000'000;
    std::vector<std::uint64_t> sums(jobs);
    using clock = std::chrono::steady_clock;
    const auto t0 = clock::now();
    {
        std::vector<std::jthread> pool;
        for (int j = 0; j < jobs; ++j)
            pool.emplace_back([&sums, j] {
                sums[j] = run_seed(j + 1, cycles);
            });
    }  // every jthread joins here
    const std::chrono::duration<double> dt =
        clock::now() - t0;
    std::println("{} jobs: {:.0f} Mcycles/s", jobs,
                 jobs * cycles / dt.count() / 1e6);
    std::println("seed 1 sum = {}", sums[0]);
}
```

Build it and run 1, 4 and 8 jobs:

```sh
verilator --cc --exe --build -j 0 -Wall -O3 \
  -CFLAGS "-std=c++26 -O2" acc.sv par.cpp
for j in 1 4 8; do ./obj_dir/Vacc $j; done
```

On a 10-core laptop (4 performance and 6 efficiency cores) that gave 28, about 90 and about 140 Mcycles/s.

A `std::jthread` joins in its destructor, so leaving the block is the join. Each thread writes only its own element of `sums`, which was sized before any thread started.

**`--threads N`** instead partitions one model into macro-tasks run on N threads, and needs a design big enough to keep them busy. Verilate with `--prof-exec`, run with these arguments, then summarise:

```sh
./sim +verilator+prof+exec+start+100 \
  +verilator+prof+exec+window+2000
verilator_gantt profile_exec.dat
surfer profile_exec.vcd
```

On the 16×16 array with `--threads 4`, Verilator predicted a 3.62× speedup for the parallel sections and measured 1.27× (1.13× overall, 31.64% thread utilisation). `verilator_gantt` writes `profile_exec.vcd`, which Surfer opens.

## Your task

New files: `include/vtb/fixed.hpp`, `include/vtb/matmul.hpp`, `tb/ports.hpp` and `tb/systolic_tb.cpp`; the starters compile, with TODOs. Then add the `systolic_tb` target to `CMakeLists.txt`, at the line the starter marks for stage 6. The cache variables `SYSTOLIC_N` and `VTB_THREADS` give `-GN`, `-DVTB_N` and `THREADS`:

```cmake
# Stage 6: the N x N systolic array, with a model
# Verilated for VTB_THREADS threads.
set(SYSTOLIC_N 4 CACHE STRING "array size")
set(VTB_THREADS 1 CACHE STRING "--threads")
add_executable(systolic_tb tb/systolic_tb.cpp)
target_compile_definitions(systolic_tb PRIVATE
  VTB_N=${SYSTOLIC_N})
target_include_directories(systolic_tb PRIVATE tb)
verilate(systolic_tb
  SOURCES rtl/systolic/systolic.sv rtl/systolic/pe.sv
  TOP_MODULE systolic PREFIX Vsystolic
  THREADS ${VTB_THREADS}
  VERILATOR_ARGS -Wall -O3 -GN=${SYSTOLIC_N})
vtb_target(systolic_tb tb/systolic_tb.cpp)
```

Provided and read-only: `rtl/systolic/pe.sv` and `rtl/systolic/systolic.sv`, with these ports:

```systemverilog
module systolic #(
    parameter int N  = 4,
    parameter int DW = 8,
    parameter int AW = 16
) (
    input  logic                   clk, rst_n,
    // zero every accumulator at this edge
    input  logic                   clear,
    // a_col and b_row carry beat k ...
    input  logic                   in_valid,
    // ... and it is the last beat
    input  logic                   in_last,
    // a_col[i] = A[i][k], signed Q2.6
    input  logic [N-1:0][DW-1:0]   a_col,
    // b_row[j] = B[k][j], signed Q2.6
    input  logic [N-1:0][DW-1:0]   b_row,
    // one tick, 2N-1 ticks after the in_last tick
    output logic                   out_valid,
    // c[i*N + j] = C[i][j], signed Q4.12, held to clear
    output logic [N*N-1:0][AW-1:0] c
);
```

Each processing element adds its full-precision Q4.12 product to its accumulator, saturating to 16 bits, in beat order. The array skews rows and columns internally, so you feed one beat per tick.

```cpp
namespace vtb {
// IntBits counts the sign bit; width = IntBits + FracBits
template <int IntBits, int FracBits>
class Fixed {
public:
    static constexpr int int_bits = IntBits;
    static constexpr int frac_bits = FracBits;
    static constexpr int width = IntBits + FracBits;
    // smallest of int8_t ... int64_t holding width bits
    using raw_type = /* std::conditional_t<...> */;
    static constexpr std::int64_t raw_max = /* 2^(w-1)-1 */;
    static constexpr std::int64_t raw_min = /* -2^(w-1) */;

    constexpr Fixed() = default;  // zero
    // saturates to [raw_min, raw_max]
    static constexpr Fixed from_raw(std::int64_t raw);
    // round half away from zero, then saturate
    static constexpr Fixed from_double(double v);
    constexpr raw_type raw() const;
    constexpr double to_double() const;

    // + and - saturate; * is exact and wider
    friend constexpr Fixed operator+(Fixed, Fixed);
    friend constexpr Fixed operator-(Fixed, Fixed);
    template <int I2, int F2>
    friend constexpr Fixed<IntBits + I2, FracBits + F2>
    operator*(Fixed, Fixed<I2, F2>);
    friend constexpr auto operator<=>(Fixed,
                                      Fixed) = default;
};

// widen exactly; narrow by arithmetic shift (toward
// minus infinity); then saturate
template <class To, int I, int F>
constexpr To fixed_cast(Fixed<I, F> v);
}  // namespace vtb

// "-0.5 (Q2.6 raw -32)"
template <int I, int F>
struct std::formatter<vtb::Fixed<I, F>>;
```

```cpp
// include/vtb/matmul.hpp
namespace vtb {
template <class T, class L>
using mat = std::mdspan<T, std::dextents<std::size_t, 2>,
                        L>;

// a is M x K, b is K x N, c is M x N
template <class In, class Acc, class LA, class LB,
          class LC>
std::expected<void, std::string> matmul(
    mat<const In, LA> a, mat<const In, LB> b,
    mat<Acc, LC> c);
}  // namespace vtb

// tb/ports.hpp
namespace vtb {
template <class Port>
void put_field(Port& port, std::size_t index,
               std::size_t width, std::uint64_t v);
template <class Port>
std::uint64_t get_field(const Port& port,
                        std::size_t index,
                        std::size_t width);
constexpr std::int64_t sign_extend(std::uint64_t v,
                                   std::size_t width);
}  // namespace vtb
```

Rules:

1. `Fixed` requires `IntBits >= 1`, `FracBits >= 0` and `width <= 63`, through a `static_assert`. A product wider than 63 bits therefore fails to compile, and every product that compiles is exact.
2. `matmul` returns `std::unexpected("matmul: shape mismatch")` and leaves `c` untouched unless `a` is M×K, `b` is K×N and `c` is M×N.
3. Otherwise `c[i, j]` starts at `Acc{}` and adds `fixed_cast<Acc>(a[i, k] * b[k, j])` for k = 0, 1, …, K−1, saturating at every step. Any layouts.
4. Field `index` of a port occupies bits `index*width` to `index*width + width - 1`. `Port` is an unsigned integer port or a `VlWide<N>`, `width` is at most 64, and fields may straddle words.
5. `systolic_tb` reads `+jobs=J` (default 1), `+matrices=M` per job (default 200) and `+seed=S` (default 1). Job j runs seed S + j on its own `Sim<Vsystolic>` and `Rng` on a `std::jthread`, and writes only its own preallocated result.
6. Per job, the first matrix has K = 1 and the rest K = 2N. Every eighth matrix uses only −2.0 and 1.984375, which guarantees saturation; the others draw raw operands over [−128, 127].
7. Per matrix: `clear` for one tick; K beats, with `in_last` on the last; then wait for `out_valid` for at most 4N + 8 ticks, else fail with `out_valid never came`.
8. Compare all N² results after sign extension. Print the first three mismatches per job, in the first form below.
9. End with one summary line, in the second form (`threads` is the model's, totals are over all jobs). Exit 0 only with no mismatches and no errors.

```text
seed <s> matrix <m> c[<i>][<j>]: dut=<r> model=<r>
N=<n> threads=<t> jobs=<j> matrices=<total>
  cycles=<total> mismatches=<k> <secs>s
  <rate> kcycles/s
```

The summary is one line; it is wrapped here only to fit.

Then measure, with `SYSTOLIC_N=16`:

- **`VTB_THREADS` 1, 2 and 4, `+jobs=1`**: the reference got 1 303, 1 342 and 1 309 kcycles/s.
- **`VTB_THREADS=1`, `+jobs` 1, 4 and 8**: the reference got 1 303, 4 208 and 5 890 kcycles/s in total.

Yours will differ; the shape should not.

## What the checks test

Stages 1 to 5 run first. The checks are in `tests/stage6/`; the RTL mutants are in `tests/systolic/`.

- **s6.fixed_static**: the cases of `tests/stage6/fixed_cases.hpp`, one line each: `sizeof` of `Fixed<2,6>`, `<4,12>`, `<12,12>` and `<20,20>` is 1, 2, 4 and 8, with `width`, `raw_max` and `raw_min`; half an LSB rounds away from zero and a quarter to zero; `from_double`, `from_raw`, `+` and `-` saturate; `(-2.0) * (-2.0)` is raw 16384 of type `Fixed<4,12>`; `fixed_cast` narrows toward minus infinity, saturates, and widens exactly; `<=>` orders. A failure usually means rounding toward zero, a product of the wrong type, or `raw_type` too wide.
- **s6.fixed_constexpr**: the same cases as `static_assert`s. A failure is a build error naming the case, usually something not `constexpr` (`<cmath>`).
- **s6.fixed_fail**: `Fixed<0, 8>` does not compile, and the compiler says `static assertion failed`. A failure usually means rule 1 is missing.
- **s6.fixed_exhaustive**: for all 65 536 Q2.6 pairs, the product's raw value is `a.raw() * b.raw()`, and the sum and the difference are the clamped exact results. A failure usually means overflow in `raw_type` before the clamp.
- **s6.fixed_format**: `-0.5 (Q2.6 raw -32)`, `4 (Q4.12 raw 16384)` and `1.984375 (Q2.6 raw 127)`. A failure usually means the formatter text differs.
- **s6.matmul**: the identity; a known 2×3 by 3×2 product (raw `-256 128 -2560 -1024`); the same with B column-major (`layout_left`); products 4.0, 4.0 and −3.96875 into a Q4.12 accumulator give raw 16511 in order, not the 16512 of clamping at the end; a shape mismatch returns `matmul: shape mismatch` and leaves `c` alone. A failure usually means the accumulation order, or a hard-coded layout.
- **s6.ports**: `put_field` and `get_field` on a `QData`, an `IData` and a `VlWide<12>`, with 8-, 16- and 24-bit fields (some straddle two words, one is the top field), and `sign_extend`. A failure usually means bit index arithmetic, or a write that clears its neighbours.
- **s6.systolic_pass_n4**: your `systolic_tb` at N = 4 with `--threads 1`, 200 matrices: `mismatches=0` and exit 0. A failure usually means operands in the wrong order on `a_col` or `b_row`, or a fixed wait instead of `out_valid`.
- **s6.systolic_pass_n8**: the same at N = 8, with the model Verilated for `--threads 2`; the summary must say `threads=2`. A failure usually means a `VlWide` port treated as an integer.
- **s6.systolic_mutant_wrap**: accumulators that wrap instead of saturating; your testbench must exit 1 with a mismatch line. A failure usually means no saturating matrices in the stimulus.
- **s6.systolic_mutant_skew**: row 1's skew one stage short; the same. A failure usually means an output never compared.
- **s6.systolic_tsan**: N = 4, `+jobs=4`, built with ThreadSanitizer: `mismatches=0`, and no `ThreadSanitizer` report. A failure usually means a shared `Rng`, a shared counter, or a vector grown by several threads.
- **s6.own_cmake**: your `CMakeLists.txt` builds `systolic_tb`. A failure usually means the target is missing.

## Run it by hand

A 16×16 build with a 4-thread model:

```sh
cmake -S . -B build/n16 -DSYSTOLIC_N=16 \
  -DVTB_THREADS=4 -DCMAKE_BUILD_TYPE=Release
cmake --build build/n16 -j --target systolic_tb
./build/n16/systolic_tb +jobs=1 +matrices=3000
./build/n16/systolic_tb +jobs=8 +matrices=3000
```

For the Gantt chart, add `--prof-exec` to the target's `VERILATOR_ARGS`, rebuild, and run with the two `+verilator+prof+exec` arguments shown above.

To profile the C++ side on macOS, record with Instruments' Time Profiler and open the trace:

```sh
xctrace record --template 'Time Profiler' \
  --output systolic.trace --launch -- \
  ./build/n16/systolic_tb +matrices=20000
open systolic.trace
```

On Linux, `perf record -g` and then `perf report` do the same job.

## When it goes wrong

- **Results off by one LSB on a few outputs**: accumulation order or rounding direction. Compare against the in-order rule with the 16511 case above.
- **Mismatches on every output of a column**: `b_row` or `a_col` packed in the wrong order, or the wrong field width. Print `get_field` of what you drove.
- **`no matching function for call to 'matmul'`**, with `cannot deduce a type for 'In'`: a non-`const` `mdspan` passed for `a` or `b`. Build `const` views.
- **ThreadSanitizer `data race`**: its two stacks name the shared object. Give each job its own.
- **`--threads 4` slower than 1**: expected on small arrays; the Gantt summary says why.
- **Seeing types**: `<leader>th` shows the deduced `Fixed<…>` of every `auto` product, and `K` on `c` in `Vsystolic.h` shows its `VlWide<…>` type.

## Go deeper

cppreference, under `~/learn/docs/cppreference/reference/en/`:

```text
cpp/container/mdspan.html
cpp/container/mdspan/layout_left.html
cpp/container/mdspan/extents.html
cpp/types/conditional.html
cpp/language/default_comparisons.html
cpp/language/friend.html
cpp/thread/jthread.html
```

The Verilator guide (`~/learn/docs/sv/verilator/docs/guide/`):

- **verilating.rst**: "Multithreading".
- **simulating.rst**: "Benchmarking & Optimization", "Execution Profiling" and "Thread PGO".
- **exe_verilator_gantt.rst**: every field of the Gantt report.
- **exe_verilator.rst**: `--threads` and `--threads-dpi`.

False sharing, in real code:

```text
~/learn/projects/cpp/SPSCQueue/
  include/rigtorp/SPSCQueue.h
```

- **SPSCQueue.h, lines 328 to 333**: `kFalseSharingRange`, padding so that two threads never write one cache line. Where could your jobs' results share a line, and does it matter when each is written once?

Stretch goals (unchecked):

- `std::layout_stride` views for tiles of a larger matrix.
- A `--threads 2` model with `+jobs=4`, and the oversubscription it causes.
- Profile-guided Verilation with `--prof-pgo`, from the guide's "Thread PGO".
