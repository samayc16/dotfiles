# Stage 3 · Scoreboard and mutants

At the end of this stage `fifo_tb` compares the RTL against your model on every cycle through a generic `vtb::Scoreboard<Model, Dut>`, and fails with a readable report on six deliberately broken FIFOs.

## Where this shows up for real

This is the UVM scoreboard and predictor, without the class library. Because the stage 1 model is cycle-accurate, the comparison is lockstep: every cycle, the DUT's outputs must equal the model's.

Blocks with variable latency compare transactions instead (stage 6 compares when `out_valid` rises), but the machinery is the same: observe both sides, compare, count, report the first few differences in full, decide pass or fail.

Only "what to observe" changes from block to block. So the comparison is written once as a template, and the observation is a customization point: a free function `observe()` found next to each type. No base class, no virtual calls, and the compiler checks that both sides produce the same snapshot type.

Hand-written `if (dut.x != model.x) printf(...)` checks drift apart between tests, report differently, and miss the classic silent failure: a testbench that compared nothing and passed.

They also tend to compare fields the specification leaves undefined, such as `dout` of an empty FIFO. The false failures that follow get "fixed" by loosening the check. A snapshot type with its own `operator==` states once what is compared.

How do you know the scoreboard and the stimulus are any good? Inject known bugs into the RTL and require the testbench to fail on each. This is mutation testing, the standard way to measure a testbench by the bugs it catches. The six mutants here are each one plausible line of RTL. A seventh, which your directed test will most likely miss, waits for stage 4.

## What you'll learn

- **Customization points found by ADL**: a generic scoreboard that works for any model and DUT pair.
- **Concepts over expressions**: `requires { observe(t) }` states what the scoreboard needs, with a one-line error when a type doesn't provide it.
- **Class template argument deduction (CTAD)**: `vtb::Scoreboard sb{model, sim.dut()};` without spelling the types.
- **`std::formatter` and `std::formattable`**: snapshots that print themselves in reports.
- **A custom `operator==`**: compare what the specification defines, ignore the don't-cares.
- **Mutation testing**: judging the testbench by the bugs it catches.

## Concepts, worked through

The example compares an adder model with a DUT stand-in whose carry is broken. There is no Verilator in it.

```cpp
#include <concepts>
#include <cstdint>
#include <format>
#include <print>
#include <string>

namespace alu {
struct Flags {
    std::uint8_t result;
    bool carry, zero;
    bool operator==(const Flags&) const = default;
};
struct Model {  // stands in for a golden model
    std::uint8_t a = 0, b = 0;
};
struct Dut {
    std::uint8_t a = 0, b = 0;
    bool bug = false;
};

Flags observe(const Model& m) {
    const unsigned s = m.a + m.b;
    return {static_cast<std::uint8_t>(s), s > 0xff,
            (s & 0xff) == 0};
}
Flags observe(const Dut& d) {
    const unsigned s = d.a + d.b;
    return {static_cast<std::uint8_t>(s),
            !d.bug && s > 0xff, (s & 0xff) == 0};
}
}  // namespace alu

template <>
struct std::formatter<alu::Flags> {
    constexpr auto parse(std::format_parse_context& c) {
        return c.begin();
    }
    // `auto&`: std::formattable tries other contexts
    auto format(const alu::Flags& f, auto& ctx) const {
        return std::format_to(
            ctx.out(), "{{result={:#04x} carry={:d}}}",
            f.result, f.carry);
    }
};

template <class T>
concept Observable = requires(const T& t) {
    { observe(t) } -> std::formattable<char>;
};

template <Observable A, Observable B>
    requires std::equality_comparable_with<
        decltype(observe(std::declval<const A&>())),
        decltype(observe(std::declval<const B&>()))>
std::string compare(const A& expected, const B& actual) {
    // unqualified: ADL finds alu::observe
    const auto e = observe(expected);
    const auto a = observe(actual);
    if (e == a) return {};
    return std::format("expected {}\n  actual {}", e, a);
}

int main() {
    alu::Model m{0xf0, 0x20};
    alu::Dut good{0xf0, 0x20}, bad{0xf0, 0x20, true};
    static_assert(Observable<alu::Model>);
    static_assert(!Observable<int>);
    std::println("good: '{}'", compare(m, good));
    std::println("bad:  {}", compare(m, bad));
}
```

It prints `good: ''`, then `bad:  expected {result=0x10 carry=1}` and `  actual {result=0x10 carry=0}`.

**Customization points and ADL.** `compare` calls `observe(t)` unqualified. For a call like that, argument-dependent lookup also searches the namespaces of the argument's type, so `alu::observe` is found although `compare` has never heard of `alu`. The customization of `std::swap`, `begin` and `end` works the same way.

The rule that bites: the overload must live in the namespace of the type it observes. An `observe` for `vtb::Fifo<...>` written in your testbench's global namespace is invisible from inside `vtb::Scoreboard`. Clang says so precisely:

```text
call to function 'observe' that is neither
visible in the template definition nor found
by argument-dependent lookup
```

Put that overload in `namespace vtb`. `Vfifo` is in the global namespace, so its overload goes there.

**Concepts over expressions.** `{ observe(t) } -> std::formattable<char>` inside a `requires` asks two questions: does the call compile, and does its result satisfy a concept. The scoreboard adds a third with `std::same_as`: model and DUT must produce the same snapshot type, so you cannot compare against a differently shaped snapshot by accident.

**CTAD.** `vtb::Scoreboard sb{model, sim.dut()};` deduces `Model` and `Dut` from the constructor's arguments. When a constraint fails, the first error is the unhelpful:

```text
no viable constructor or deduction guide for
deduction of template arguments of
'vtb::Scoreboard'
```

The real reason is in the `note:` lines below it; `]d` and read on.

**Formatters.** Specialize `std::formatter<T>` with `parse` and a `const` `format`. Take the context as `auto&`: a `format(const T&, std::format_context&)` works with `std::format` but fails `std::formattable<T, char>`, which tries other context types.

Small things that matter in reports: `{:d}` prints a `bool` as 0 or 1; `std::uint8_t` formats as a number, not a character (`{:#04x}` gives `0x0a`); literal braces are `{{` and `}}`.

**Don't-care fields.** A defaulted `operator==` compares every member. When the specification says a field is undefined in some state (`dout` while the FIFO is empty), write `operator==` by hand so it skips that field exactly then.

## Your task

New files: `include/vtb/scoreboard.hpp` and `tb/fifo_view.hpp`; both starters compile, with TODOs. The starter puts `observe(const FifoModel&)` in the global namespace on purpose: moving it is the ADL lesson above, and `s3.fifo_view` checks it.

Then edit `tb/fifo_tb.cpp` (yours from stage 2): the hand-written expectations give way to the model and the scoreboard. Include `fifo_view.hpp` after the `VTB_FIFO_DEPTH` check, because it uses the macro.

```cpp
// include/vtb/scoreboard.hpp
namespace vtb {
template <class S>
concept Snapshot = std::equality_comparable<S> &&
                   std::formattable<S, char>;

template <class T>
concept Observable = requires(const T& t) {
    { observe(t) } -> Snapshot;
};

template <class T>
using snapshot_of =
    decltype(observe(std::declval<const T&>()));

template <Observable Model, Observable Dut>
    requires std::same_as<snapshot_of<Model>,
                          snapshot_of<Dut>>
class Scoreboard {
public:
    using snapshot = snapshot_of<Model>;
    struct Mismatch {
        std::uint64_t cycle;
        snapshot expected, actual;
    };

    // holds references; keeps the first `keep`
    Scoreboard(const Model& model, const Dut& dut,
               std::size_t keep = 10);
    // observe both now; true when equal
    bool check(std::uint64_t cycle);
    std::uint64_t checks() const;
    std::uint64_t mismatches() const;
    std::span<const Mismatch> first_mismatches() const;
    // checks() > 0 && mismatches() == 0
    bool passed() const;
    std::string report() const;
};
}  // namespace vtb
```

```cpp
// tb/fifo_view.hpp
struct FifoView {
    bool full, empty;
    unsigned count;
    std::uint8_t dout;  // defined only while !empty
    // dout compared only when not empty
    bool operator==(const FifoView&) const;
};

// {count=2 full=0 empty=0 dout=0x17}
// dout=-- when empty
template <>
struct std::formatter<FifoView>;

using FifoModel =
    vtb::Fifo<std::uint8_t, VTB_FIFO_DEPTH>;

namespace vtb {  // ADL: next to vtb::Fifo
FifoView observe(const FifoModel& m);
}
FifoView observe(const Vfifo& d);
```

Rules:

1. `check()` observes both sides, compares with `==`, counts, keeps the first `keep` mismatches and never throws. The scoreboard does not own the model or the DUT and must not outlive them.
2. `passed()` is false when nothing was checked.
3. `report()`: the first line is exactly `scoreboard: <checks> checks, <mismatches> mismatches`. Each kept mismatch adds two lines: `  cycle <n>: expected <snapshot>`, then `actual <snapshot>` right-aligned so that `actual` ends in the column where `expected` ends.
4. The lockstep loop, every cycle: set the inputs, `sim.settle()`, `sb.check(sim.cycle())`, then `model.step(push, din, pop)` and `sim.tick()`. After the last tick, settle and check once more.
5. The directed sequence must reach: full; a push while full; push and pop together while full; empty; a pop while empty; push and pop together while empty; push and pop together in between; at least three wraps of the pointers. Use `din` values that never repeat within a wrap.
6. `fifo_tb` prints `report()` and exits 0 only if `passed()` and `!sim.failed()`, else 1.

On `fifo_bug_wrap.sv`, a directed testbench written to these rules prints this (the first two of the ten kept mismatches):

```text
scoreboard: 63 checks, 18 mismatches
  cycle 24: expected {count=1 full=0 empty=0 dout=0x16}
              actual {count=1 full=0 empty=0 dout=0x00}
  cycle 25: expected {count=2 full=0 empty=0 dout=0x16}
              actual {count=2 full=0 empty=0 dout=0x00}
```

The read pointer walked past entry 4 into a slot that does not exist at `DEPTH=5`.

## What the checks test

Stages 1 and 2 run first. The checks are in `tests/stage3/`; the mutants live in `tests/rtl/`, each the reference FIFO with one line changed. Read them after your testbench catches them, not before.

- **s3.scoreboard_unit**: on toy model and DUT types in a namespace `toy`: `check()` results and counts; `keep = 2` with 5 mismatches keeps 2 and counts 5; `passed()` is false with 0 checks; `report()` text is exact, alignment included, also for a five-digit cycle. A failure usually means the report format differs, or `passed()` is true when nothing ran.
- **s3.scoreboard_concepts**: `Snapshot` holds for a type with `==` and a formatter and not for one without a formatter (or for `int*`); `Observable` holds for the toy types and not for `int` or a type whose `observe` returns a non-Snapshot; a scoreboard over two different snapshot types does not compile. A failure usually means the constraints are missing or looser than specified.
- **s3.fifo_view**: two views are equal when both are empty, whatever `dout` holds; unequal when not empty and `dout`, `full` or `count` differ; the formatter gives `{count=0 full=0 empty=1 dout=--}` and `{count=2 full=0 empty=0 dout=0x17}`, and `std::formattable<FifoView, char>` holds; `observe(model)` shows count and the oldest entry; and `vtb::Observable<FifoModel>` holds, which needs the overload in `namespace vtb`. A failure usually means `operator==` is still defaulted, the formatter text differs, or `observe` is in the wrong namespace.
- **s3.fifo_pass**: your `fifo_tb` on `rtl/fifo.sv` prints `scoreboard: <n> checks, 0 mismatches` with n at least 50. A failure usually means the lockstep order of rule 4 is broken.
- **s3.mutant_overflow**: a push is accepted while full. Your testbench must exit 1 (not crash) and print a `  cycle <n>: expected` line. A failure usually means the stimulus never pushes while full.
- **s3.mutant_underflow**: a pop is accepted while empty. A failure usually means no pop while empty.
- **s3.mutant_full_both**: push and pop while full also pushes. A failure usually means no push and pop together while full.
- **s3.mutant_wrap**: the pointers wrap at 8, not at `DEPTH`. A failure usually means fewer than one wrap.
- **s3.mutant_count_both**: `count` goes up on push and pop together. A failure usually means no push and pop together in between.
- **s3.mutant_late_dout**: `dout` is registered, one cycle late. A failure usually means `dout` is not compared right after the first push.

## Run it by hand

```sh
cmake --build build -j --target fifo_tb
./build/fifo_tb
```

The checks' own build has every mutant as a target, traced as VCD. Build one, run it, and open its waveform:

```sh
cmake -S tests -B build/check -DVTB_STAGE=3
cmake --build build/check -j \
  --target fifo_tb_bug_wrap
./build/check/stage3/fifo_tb_bug_wrap \
  +trace=bug.vcd
surfer bug.vcd
ctest --test-dir build/check -R '^s3\.' \
  --output-on-failure
```

A report's `cycle n` is the tick that starts at time 10n with the default timing: its inputs appear at 10n + 1 and its rising edge is at 10n + 5. Look there in the waveform.

## When it goes wrong

- **`no viable constructor or deduction guide`** for `Scoreboard`: a constraint failed. Read the notes; usually `observe` is in the wrong namespace (see ADL above), or the two snapshot types differ.
- **`call to function 'observe' that is neither visible ...`**: move the model's `observe` into `namespace vtb`.
- **`std::formattable<FifoView, char>` is false although `std::format` works**: your `format` takes `std::format_context&`; take `auto&`.
- **A mutant passes**: your stimulus never reaches its condition; the list above says which. Trace it with `+trace=` and look for the state the mutant needs.
- **Failures on the correct FIFO right after reset**: checking before `settle()`, or stepping the model before `check()`.
- **Every cycle mismatches after the first**: model and RTL disagree once and stay apart. Only the first mismatch matters; `keep` keeps the report short.
- **Stopping at the reported cycle**: a conditional breakpoint (`<leader>dB`, condition `cycle == 24`) inside `Scoreboard::check`. `grr` on `observe` lists every overload.

## Go deeper

cppreference, under `~/learn/docs/cppreference/reference/en/`:

```text
cpp/language/adl.html
cpp/language/requires.html
cpp/language/constraints.html
cpp/language/class_template_argument_deduction.html
cpp/utility/format/formatter.html
cpp/utility/format/formattable.html
cpp/utility/format/spec.html
cpp/language/default_comparisons.html
```

Real code to compare with:

```text
~/learn/projects/cpp/argparse/
  include/argparse/argparse.hpp
~/dotfiles/learn/tracks/systemverilog/
  22-uvm-lite/fifo_tb_pkg.sv
```

- **argparse.hpp, lines 107 to 116**: `HasStreamableTraits` asks "can this be printed?" with SFINAE; `std::formattable` asks the same question of `std::format` in one concept.
- **fifo_tb_pkg.sv, line 69**: the SystemVerilog track's class-based `Scoreboard`, fed by a monitor, comparing popped transactions against a queue. Work out what lockstep comparison catches that it cannot (a wrong `count` or `full` with correct data), and what lockstep costs (a cycle-accurate model).

Stretch goals (unchecked):

- Let a snapshot optionally provide `diff(a, b)` naming the fields that differ, and have `report()` use it when `if constexpr (requires { diff(e, a); })` holds.
- Write a seventh mutant of your own that your directed test misses.
- Add a transaction-level `Scoreboard` overload that takes the two snapshots directly instead of observing.
