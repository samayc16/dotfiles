# Stage 6 · Scale: a fixed-point systolic array

At the end of this stage a `Fixed<IntBits, FracBits>` type and an `std::mdspan` matrix-multiply model
check a provided N×N systolic array bit for bit, and you have measured where simulation speed comes
from: Verilator's `--threads`, or independent simulations on separate threads.

## Where this shows up for real

ML accelerators, DSP datapaths and video pipelines compute in fixed point, and their golden models
must reproduce the RTL's rounding and saturation exactly. A floating-point model that is "close
enough" hides real bugs inside its tolerance and reports false ones outside it. Saturation has a
second trap: it is not associative, so the model must accumulate in the hardware's order. Checked
against this stage's RTL (N = 4, random full-range operands), a model that sums exactly and clamps
once at the end disagrees on 83 of 4 800 outputs; the in-order model agrees on all of them.

A systolic array is the canonical matrix engine: a grid of multiply-accumulate processing elements,
operands flowing right and down, results accumulating in place. Its testbench has the problems of
every datapath block: a model over two-dimensional data (`std::mdspan` gives views with no copies),
an interface wider than any integer (an 8×8 array's result port is 1 024 bits, which Verilator hands
you as 32 words), and a variable wait for `out_valid`.

Then the regression has to be fast. Verilator's `--threads` splits one model across cores, which
pays off for large designs and costs synchronisation on small ones. Independent seeds on independent
threads, one `VerilatedContext` each, share nothing and scale with cores. Measure before you choose;
`verilator_gantt` shows what the threaded model actually did.

## What you'll learn

- **Arithmetic on template parameters**: `Fixed<I1, F1> * Fixed<I2, F2>` returns `Fixed<I1 + I2,
  F1 + F2>`, so the type system tracks the binary point.
- **`std::conditional_t`**: the smallest integer that holds a format.
- **Saturation and rounding as part of a type**, plus C++26 `std::add_sat` and `std::saturate_cast`.
- **Hidden friend operators and a defaulted `operator<=>`**: arithmetic types that read like `int`.
- **`std::mdspan`**: `m[i, j]`, static and dynamic extents, layouts, a transposed view of one buffer.
- **Verilator wide ports (`VlWide`)**: fields packed into 32-bit words.
- **`--threads`, `std::jthread` and `verilator_gantt`**: two kinds of parallelism, measured.

## Concepts, worked through

**A width-generic arithmetic type.** `UInt<Bits>` wraps like `logic [Bits-1:0]`; your `Fixed` is
signed and saturates, but uses the same machinery:

```cpp
#include <compare>
#include <cstdint>
#include <numeric>
#include <print>
#include <type_traits>

// An unsigned Bits-wide value that wraps like SV's logic [Bits-1:0].
template <int Bits>
class UInt {
    static_assert(Bits >= 1 && Bits <= 32, "1 to 32 bits");

public:
    using raw_type = std::conditional_t<Bits <= 8, std::uint8_t,
                     std::conditional_t<Bits <= 16, std::uint16_t, std::uint32_t>>;
    static constexpr std::uint64_t mask = (std::uint64_t{1} << Bits) - 1;

    constexpr UInt() = default;
    constexpr explicit UInt(std::uint64_t v) : raw_{static_cast<raw_type>(v & mask)} {}
    constexpr raw_type raw() const { return raw_; }

    friend constexpr UInt operator+(UInt a, UInt b) { return UInt{std::uint64_t{a.raw_} + b.raw_}; }
    template <int B2>  // the product needs Bits + B2 bits, so the type says so
    friend constexpr UInt<Bits + B2> operator*(UInt a, UInt<B2> b) {
        return UInt<Bits + B2>{std::uint64_t{a.raw_} * b.raw()};
    }
    friend constexpr auto operator<=>(UInt, UInt) = default;

private:
    raw_type raw_ = 0;
};

static_assert(UInt<4>{15} + UInt<4>{1} == UInt<4>{0}, "wraps at 2^Bits");
static_assert(UInt<4>{3} < UInt<4>{9});
static_assert(std::is_same_v<decltype(UInt<4>{} * UInt<6>{}), UInt<10>>);
static_assert(sizeof(UInt<12>) == 2);
// Saturation when the width matches a standard type: C++26 <numeric>.
static_assert(std::add_sat<std::int8_t>(100, 100) == 127);
static_assert(std::saturate_cast<std::int8_t>(-300) == -128);

int main() {
    const UInt<4> a{13}, b{7};
    std::println("13 + 7 = {} in 4 bits, 13 * 7 = {} in 8 bits", (a + b).raw(), (a * b).raw());
}
```

It prints `13 + 7 = 4 in 4 bits, 13 * 7 = 91 in 8 bits`. Operators defined as `friend` inside the
class ("hidden friends") are found only by ADL on `UInt` arguments, which keeps overload sets small
and error messages short. `= default` on `<=>` gives all six comparisons from the one member.
Intermediate arithmetic happens in `std::uint64_t` so it cannot overflow before the mask or clamp.
`std::add_sat`, `std::sub_sat`, `std::mul_sat` and `std::saturate_cast` (new in C++26, present in
this libc++) saturate to a standard type's range; a 12-bit format still needs its own clamp. Without
a `constexpr` `<cmath>` in libc++ yet, round by hand: add ±0.5 before truncating.

**`std::mdspan`.** A non-owning view that adds dimensions to a pointer:

```cpp
#include <array>
#include <cstddef>
#include <mdspan>
#include <print>

// y = W x, for any layout of W: the loop only ever says W[i, j].
template <class Layout>
void matvec(std::mdspan<const int, std::dextents<std::size_t, 2>, Layout> w,
            std::mdspan<const int, std::dextents<std::size_t, 1>> x,
            std::mdspan<int, std::dextents<std::size_t, 1>> y) {
    for (std::size_t i = 0; i < w.extent(0); ++i) {
        int acc = 0;
        for (std::size_t j = 0; j < w.extent(1); ++j) acc += w[i, j] * x[j];
        y[i] = acc;
    }
}

int main() {
    const std::array<int, 6> buf{1, 2, 3, 4, 5, 6};  // one buffer, two views
    const std::array<int, 3> x3{1, 0, -1};
    const std::array<int, 2> x2{1, 1};
    std::array<int, 3> y{};

    std::mdspan<const int, std::dextents<std::size_t, 2>> rows(buf.data(), 2, 3);  // row-major 2x3
    std::mdspan<const int, std::dextents<std::size_t, 2>, std::layout_left> cols(buf.data(), 3, 2);  // its transpose
    std::println("rows[1, 2] = {}, cols[2, 1] = {}", rows[1, 2], cols[2, 1]);

    matvec(rows, std::mdspan(x3.data(), 3), std::mdspan(y.data(), 2));
    std::println("W x   = [{}, {}]", y[0], y[1]);
    matvec(cols, std::mdspan(x2.data(), 2), std::mdspan(y.data(), 3));
    std::println("W^T x = [{}, {}, {}]", y[0], y[1], y[2]);

    std::mdspan<const int, std::extents<std::size_t, 2, 3>> fixed(buf.data());  // extents in the type
    static_assert(decltype(fixed)::static_extent(1) == 3);
}
```

It prints `rows[1, 2] = 6, cols[2, 1] = 6`, `W x   = [-2, -2]` and `W^T x = [5, 7, 9]`. The layout
policy maps `[i, j]` to an offset: `layout_right` is row-major, `layout_left` column-major, so the
same six ints viewed column-major are the transpose. Extents can be static (`std::extents<std::size_t,
2, 3>`, checked at compile time) or dynamic (`std::dextents`). Template deduction does not convert:
an `mdspan<int, …>` argument does not deduce against an `mdspan<const int, …, Layout>` parameter,
so build `const` views for read-only inputs. `std::submdspan` (C++26) is not in this libc++ yet.

**Wide ports.** A port wider than 64 bits is a `VlWide<Words>`, an array of 32-bit words, least
significant first; bit i is bit `i % 32` of word `i / 32`. Ports up to 64 bits are plain integers
(`IData`, `QData`), so a helper takes both:

```cpp
#include <cstdint>
#include <print>
#include <verilated.h>

// Bit i of a port wider than 64 bits lives in word i / 32, at bit i % 32: least significant word first.
std::uint32_t get_bits(const VlWide<3>& w, int lsb, int width) {  // width <= 32
    std::uint64_t two = w[lsb / 32];
    if (lsb / 32 + 1 < 3) two |= std::uint64_t{w[lsb / 32 + 1]} << 32;
    return static_cast<std::uint32_t>((two >> (lsb % 32)) & ((std::uint64_t{1} << width) - 1));
}

int main() {
    VlWide<3> bus{};             // what a `logic [95:0]` port is in C++
    bus[0] = 0xdead'beef;        // bits 31:0
    bus[1] = 0x0000'1234;        // bits 63:32
    bus[2] = 0x8000'0000;        // bits 95:64
    std::println("bits [39:24] = {:#06x}, bit 95 = {}", get_bits(bus, 24, 16), get_bits(bus, 95, 1));
}
```

Compiled with `-isystem $(verilator --getenv VERILATOR_ROOT)/include` (header only, nothing to
link), it prints `bits [39:24] = 0x34de, bit 95 = 1`: a field may straddle two words.

**Parallel simulations.** Each thread builds its own context and model; nothing is shared, so
nothing needs a lock. The design is the accumulator from stage 2 without its `$finish`:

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

// One whole simulation: its own context, model and engine. Nothing is shared, so nothing needs a lock.
std::uint64_t run_seed(std::uint64_t seed, int cycles) {
    auto ctx = std::make_unique<VerilatedContext>();
    auto dut = std::make_unique<Vacc>(ctx.get(), "TOP");
    std::mt19937_64 eng{seed};
    dut->rst_n = 0; dut->clk = 0; dut->eval();
    dut->rst_n = 1;
    for (int i = 0; i < cycles; ++i) {
        dut->en = 1;
        dut->x = static_cast<std::uint8_t>(eng());
        dut->clk = 1; dut->eval();
        dut->clk = 0; dut->eval();
    }
    dut->final();
    return dut->sum;
}

int main(int argc, char** argv) {
    const int jobs = argc > 1 ? std::atoi(argv[1]) : 1;
    constexpr int cycles = 2'000'000;
    std::vector<std::uint64_t> sums(jobs);
    const auto t0 = std::chrono::steady_clock::now();
    {
        std::vector<std::jthread> pool;
        for (int j = 0; j < jobs; ++j) pool.emplace_back([&sums, j] { sums[j] = run_seed(j + 1, cycles); });
    }  // every jthread joins here, before the clock is read again
    const std::chrono::duration<double> dt = std::chrono::steady_clock::now() - t0;
    std::println("{} jobs: {:.0f} Mcycles/s total (seed 1 sum = {})", jobs, jobs * cycles / dt.count() / 1e6, sums[0]);
}
```

On a 10-core laptop (4 performance, 6 efficiency cores), `-O3` and `-O2`: 28, 87 and 131 Mcycles/s
with 1, 4 and 8 jobs. A `std::jthread` joins in its destructor, so leaving the block is the join;
each thread writes only its own element of `sums`, sized before any thread starts.

`--threads N` instead partitions one model into macro-tasks run on N threads; it needs a design big
enough to keep them busy. With `--prof-exec`, run with `+verilator+prof+exec+start+100
+verilator+prof+exec+window+2000` and then `verilator_gantt profile_exec.dat`: on the 16×16 array
the reference measured, Verilator predicted a 3.62× speedup for the parallel sections and measured
1.27× (1.13× overall, 31.64% thread utilisation). `verilator_gantt` also writes
`profile_exec.vcd`, which opens in Surfer.

## Your task

New files: `include/vtb/fixed.hpp`, `include/vtb/matmul.hpp`, `tb/ports.hpp`,
`tb/systolic_tb.cpp`; add a `systolic_tb` target to `CMakeLists.txt` (cache variables `SYSTOLIC_N`,
default 4, and `VTB_THREADS`, default 1, give `-GN`, `-DVTB_N` and `THREADS`). Provided, read-only:
`rtl/systolic/pe.sv` and `rtl/systolic/systolic.sv`:

```systemverilog
module systolic #(parameter int N = 4, parameter int DW = 8, parameter int AW = 16) (
    input  logic                   clk, rst_n,
    input  logic                   clear,      // zero every accumulator at this edge
    input  logic                   in_valid,   // a_col and b_row carry beat k
    input  logic                   in_last,    // ...and it is the last beat
    input  logic [N-1:0][DW-1:0]   a_col,      // a_col[i] = A[i][k], signed Q2.6
    input  logic [N-1:0][DW-1:0]   b_row,      // b_row[j] = B[k][j], signed Q2.6
    output logic                   out_valid,  // one tick, 2N-1 ticks after the tick with in_last
    output logic [N*N-1:0][AW-1:0] c           // c[i*N + j] = C[i][j], signed Q4.12, held until clear
);
```

Each processing element adds its full-precision Q4.12 product to its accumulator with saturation to
16 bits, in beat order; the array skews the rows and columns internally.

```cpp
namespace vtb {
template <int IntBits, int FracBits>        // IntBits counts the sign bit; width = IntBits + FracBits
class Fixed {
public:
    static constexpr int int_bits = IntBits, frac_bits = FracBits, width = IntBits + FracBits;
    using raw_type = /* the smallest of std::int8_t, int16_t, int32_t, int64_t holding width bits */;
    static constexpr std::int64_t raw_max = /* 2^(width-1) - 1 */, raw_min = /* -2^(width-1) */;

    constexpr Fixed() = default;                                   // zero
    static constexpr Fixed from_raw(std::int64_t raw);             // saturates to [raw_min, raw_max]
    static constexpr Fixed from_double(double v);                  // round half away from zero, saturate
    constexpr raw_type raw() const;
    constexpr double to_double() const;

    friend constexpr Fixed operator+(Fixed, Fixed);                // saturating
    friend constexpr Fixed operator-(Fixed, Fixed);                // saturating
    template <int I2, int F2>
    friend constexpr Fixed<IntBits + I2, FracBits + F2> operator*(Fixed, Fixed<I2, F2>);  // exact
    friend constexpr auto operator<=>(Fixed, Fixed) = default;
};

template <class To, int I, int F>
constexpr To fixed_cast(Fixed<I, F> v);    // widen exactly; narrow by arithmetic shift (toward -inf); saturate

template <class In, class Acc, class LA, class LB, class LC>
std::expected<void, std::string> matmul(std::mdspan<const In, std::dextents<std::size_t, 2>, LA> a,  // M x K
                                        std::mdspan<const In, std::dextents<std::size_t, 2>, LB> b,  // K x N
                                        std::mdspan<Acc, std::dextents<std::size_t, 2>, LC> c);      // M x N

template <class Port> void put_field(Port& port, std::size_t index, std::size_t width, std::uint64_t v);
template <class Port> std::uint64_t get_field(const Port& port, std::size_t index, std::size_t width);
constexpr std::int64_t sign_extend(std::uint64_t v, std::size_t width);
}  // namespace vtb
template <int I, int F> struct std::formatter<vtb::Fixed<I, F>>;   // "-0.5 (Q2.6 raw -32)"
```

Rules:

1. `Fixed` requires `IntBits >= 1`, `FracBits >= 0` and `width <= 63` (a `static_assert`); a product
   wider than 63 bits therefore fails to compile, and every product that compiles is exact.
2. `matmul` returns `std::unexpected("matmul: shape mismatch")` and leaves `c` untouched unless
   `a` is M×K, `b` is K×N and `c` is M×N. Otherwise `c[i, j]` starts at `Acc{}` and adds
   `fixed_cast<Acc>(a[i, k] * b[k, j])` for k = 0, 1, …, K−1, saturating at every step. Any layouts.
3. Field `index` of a port occupies bits `[index*width + width-1 : index*width]`; `Port` is an
   unsigned integer port or a `VlWide<N>`, `width` is at most 64, and fields may straddle words.
4. `systolic_tb` reads `+jobs=J` (default 1), `+matrices=M` per job (default 200) and `+seed=S`
   (default 1). Job j runs seed S + j on its own `Sim<Vsystolic>` and `Rng` on a `std::jthread`, and
   writes only its own preallocated result.
5. Per job: the first matrix has K = 1; the rest K = 2N; every eighth uses only −2.0 and 1.984375
   (saturation guaranteed); the others draw raw operands over [−128, 127]. Per matrix: `clear` for
   one tick, K beats with `in_last` on the last, then wait for `out_valid`, at most 4N + 8 ticks
   (else the error `out_valid never came`).
6. Compare all N² results after sign extension. Print the first three mismatches per job as
   `seed <s> matrix <m> c[<i>][<j>]: dut=<raw> model=<raw>`, then one summary line:
   `N=<n> threads=<model threads> jobs=<j> matrices=<total> cycles=<total> mismatches=<k> <s>s
   <rate> kcycles/s`. Exit 0 only with no mismatches and no errors.

Then measure, on `SYSTOLIC_N=16`: `VTB_THREADS` 1, 2 and 4 with `+jobs=1`, and `VTB_THREADS=1` with
`+jobs` 1, 4 and 8. The reference got 1 164, 1 272 and 1 242 kcycles/s for the first three and
1 164, 3 334 and 5 242 for the last three. Yours will differ; the shape should not.

## What the checks test

Stages 1 to 5 run first.

| check (`ctest -R`) | verifies | a failure usually means |
|---|---|---|
| `s6.fixed_static` | `sizeof` of `Fixed<2,6>`, `<4,12>`, `<12,12>`, `<20,20>` is 1, 2, 4, 8; ±half an LSB rounds to raw ±1; 5.0 and −5.0 saturate in Q2.6; `+`/`-` saturate; `(-2.0) * (-2.0)` is raw 16384 of type `Fixed<4,12>`; `fixed_cast` narrows toward −∞, saturates, widens exactly; `<=>` orders | rounding toward zero; the product typed wrong |
| `s6.fixed_fail` | `Fixed<0, 8>` does not compile and says `static assertion failed` | rule 1 |
| `s6.fixed_exhaustive` | all 65 536 Q2.6 pairs: product raw equals `a.raw() * b.raw()`, sum equals the clamped exact sum | overflow in `raw_type` before the clamp |
| `s6.fixed_format` | `std::format("{}", Fixed<2,6>::from_double(-0.5))` is `-0.5 (Q2.6 raw -32)` | formatter text |
| `s6.matmul` | identity; a known 2×3 by 3×2 product; products 4.0, 4.0, −3.96875 into a Q4.12 accumulator give raw 16511 (in order), not 16512 (clamped at the end); a `layout_left` B; a shape mismatch returns the error and leaves `c` alone | accumulation order; layouts hard-coded |
| `s6.ports` | `put_field`/`get_field` on a `QData` and on a `VlWide<12>` with 16- and 24-bit fields (word straddles); `sign_extend` | bit index arithmetic |
| `s6.systolic_pass` | your `systolic_tb` at N = 4 (`--threads 1`) and N = 8 (`--threads 2`): exit 0, 0 mismatches | operand order on `a_col`/`b_row`; waiting a fixed latency |
| `s6.systolic_mutants` | accumulators that wrap instead of saturating, and row 1's skew one stage short: exit 1 with a mismatch line | no saturating matrices |
| `s6.systolic_tsan` | N = 4, `+jobs=4`, under ThreadSanitizer: no `data race` reported | shared `Rng`, shared counters, a shared vector grown by threads |

## Run it by hand

```sh
cmake -S . -B build/n16 -DSYSTOLIC_N=16 -DVTB_THREADS=4 -DCMAKE_BUILD_TYPE=Release
cmake --build build/n16 -j --target systolic_tb
./build/n16/systolic_tb +jobs=1 +matrices=3000
./build/n16/systolic_tb +jobs=8 +matrices=3000
```

For the Gantt chart, add `VERILATOR_ARGS --prof-exec` to the target, rebuild, run with
`+verilator+prof+exec+start+100 +verilator+prof+exec+window+2000`, then
`verilator_gantt profile_exec.dat` and `surfer profile_exec.vcd`. To profile the C++ side on macOS:
`xctrace record --template 'Time Profiler' --output systolic.trace --launch --
./build/n16/systolic_tb +matrices=20000`, then `open systolic.trace` (Instruments); on Linux, `perf record -g` then `perf report`.

## When it goes wrong

- **Results off by one LSB on a few outputs**: accumulation order or rounding direction. Compare
  against the in-order rule with the 16511 case above.
- **Mismatches on every output of a column**: `b_row` or `a_col` packed in the wrong order, or the
  wrong field width; print `get_field` of what you drove.
- **`no matching function for call to 'matmul'`** with `cannot deduce a type for 'In' that would
  make 'const In' equal …`: a non-`const` `mdspan` passed for `a` or `b`; build `const` views.
- **ThreadSanitizer `data race`**: its two stacks name the shared object; give each job its own.
- **`--threads 4` slower than 1**: expected on small arrays. The Gantt summary says why.
- `<leader>th` shows the deduced `Fixed<…>` of every `auto` product; `K` on `c` in `Vsystolic.h`
  shows `VlWide<…>&`.

## Go deeper

- cppreference: `cpp/container/mdspan.html`, `cpp/container/mdspan/layout_left.html`,
  `cpp/container/mdspan/extents.html`, `cpp/numeric/add_sat.html`, `cpp/numeric/saturate_cast.html`,
  `cpp/types/conditional.html`, `cpp/language/default_comparisons.html`, `cpp/thread/jthread.html`,
  `cpp/language/friend.html`.
- Verilator guide: `verilating.rst` "Multithreading", `simulating.rst` "Benchmarking & Optimization"
  and "Execution Profiling", `exe_verilator_gantt.rst`, `exe_verilator.rst` `--threads`.
- `~/learn/projects/cpp/SPSCQueue/include/rigtorp/SPSCQueue.h` lines 328 to 333:
  `kFalseSharingRange`, padding so two threads never write one cache line. Where could your jobs'
  results share a line, and does it matter when each is written once?
- Stretch (unchecked): `std::layout_stride` views for tiles of a larger matrix; a `--threads 2`
  model with `+jobs=4` and the oversubscription it causes; profile-guided `--prof-pgo` from the
  Verilator guide's "Thread PGO".
