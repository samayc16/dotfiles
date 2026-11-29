# Stage 3 · A scoreboard that catches bugs

At the end of this stage `fifo_tb` compares the RTL against your model on every cycle through a
generic `vtb::Scoreboard<Model, Dut>`, and fails with a readable report on six deliberately broken
FIFOs.

## Where this shows up for real

This is the UVM scoreboard and predictor, without the class library. Because the model from stage 1
is cycle-accurate, the comparison is lockstep: every cycle, the DUT's outputs must equal the model's.
Blocks with variable latency compare transactions instead (stage 6 compares when `out_valid` rises),
but the machinery is the same: observe both sides, compare, count, report the first few differences
in full, decide pass or fail.

Only "what to observe" changes from block to block, so the comparison is written once as a template
and the observation is a customization point, a free function `observe()` found next to each type.
No base class, no virtual calls, and the compiler checks that both sides produce the same snapshot
type. Hand-written `if (dut.x != model.x) printf(...)` checks drift apart between tests, report
differently, and miss the classic silent failure: a testbench that compared nothing and passed.
They also tend to compare fields the specification leaves undefined (`dout` of an empty FIFO); the
false failures that follow get "fixed" by loosening the check. A snapshot type with its own
`operator==` states once what is compared.

How do you know the scoreboard and the stimulus are any good? Inject known bugs into the RTL and
require the testbench to fail on each. This is mutation testing, the standard way to measure a
testbench by the bugs it catches. The six mutants here are each one plausible line of RTL; a seventh,
which your directed test will most likely miss, waits for stage 4.

## What you'll learn

- **Customization points found by ADL**: a generic scoreboard that works for any model and DUT pair.
- **Concepts over expressions**: `requires { observe(t) }` states what the scoreboard needs, with a
  one-line error when a type doesn't provide it.
- **Class template argument deduction (CTAD)**: `vtb::Scoreboard sb{model, sim.dut()};` without
  spelling the types.
- **`std::formatter` and `std::formattable`**: snapshots that print themselves in reports.
- **A custom `operator==`**: compare what the specification defines, ignore the don't-cares.
- **Mutation testing**: judging the testbench by the bugs it catches.

## Concepts, worked through

The example compares an adder model with a DUT stand-in whose carry is broken (no Verilator here).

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
struct Model { std::uint8_t a = 0, b = 0; };          // stands in for a golden model
struct Dut { std::uint8_t a = 0, b = 0; bool bug = false; };

Flags observe(const Model& m) {
    const unsigned s = m.a + m.b;
    return {static_cast<std::uint8_t>(s), s > 0xff, (s & 0xff) == 0};
}
Flags observe(const Dut& d) {
    const unsigned s = d.a + d.b;
    return {static_cast<std::uint8_t>(s), !d.bug && s > 0xff, (s & 0xff) == 0};
}
}  // namespace alu

template <>
struct std::formatter<alu::Flags> {
    constexpr auto parse(std::format_parse_context& ctx) { return ctx.begin(); }
    auto format(const alu::Flags& f, auto& ctx) const {  // `auto&`: std::formattable checks other contexts too
        return std::format_to(ctx.out(), "{{result={:#04x} carry={:d} zero={:d}}}", f.result, f.carry, f.zero);
    }
};

template <class T>
concept Observable = requires(const T& t) {
    { observe(t) } -> std::formattable<char>;
};

template <Observable A, Observable B>
    requires std::equality_comparable_with<decltype(observe(std::declval<const A&>())),
                                           decltype(observe(std::declval<const B&>()))>
std::string compare(const A& expected, const B& actual) {
    const auto e = observe(expected);  // unqualified: ADL finds alu::observe
    const auto a = observe(actual);
    return e == a ? std::string{} : std::format("expected {}\n  actual {}", e, a);
}

int main() {
    alu::Model m{0xf0, 0x20};
    alu::Dut good{0xf0, 0x20}, bad{0xf0, 0x20, true};
    static_assert(Observable<alu::Model> && !Observable<int>);
    std::println("good: '{}'", compare(m, good));
    std::println("bad:  {}", compare(m, bad));
}
```

It prints `good: ''`, then `bad:  expected {result=0x10 carry=1 zero=0}` and
`  actual {result=0x10 carry=0 zero=0}`.

**Customization points and ADL.** `compare` calls `observe(t)` unqualified. For a call like that,
argument-dependent lookup also searches the namespaces of the argument's type, so `alu::observe` is
found although `compare` has never heard of `alu`. This is how `std::swap`, `begin` and `end`
customization works. The rule that bites: the overload must live in the namespace of the type it
observes. An `observe(const vtb::Fifo<...>&)` written in the global namespace of your testbench is
invisible from inside `vtb::Scoreboard`; clang says `call to function 'observe' that is neither
visible in the template definition nor found by argument-dependent lookup`. Put it in `namespace vtb`.
`Vfifo` is in the global namespace, so its overload goes there.

**Concepts over expressions.** `requires(const T& t) { { observe(t) } -> std::formattable<char>; }`
asks two questions: does the call compile, and does its result satisfy a concept. The scoreboard
adds a third with `std::same_as`: model and DUT must produce the same snapshot type, so you cannot
compare a model snapshot with a differently shaped DUT snapshot by accident.

**CTAD.** `vtb::Scoreboard sb{model, sim.dut()};` deduces `Model` and `Dut` from the constructor's
arguments. When a constraint fails, the first error is the unhelpful `no viable constructor or
deduction guide for deduction of template arguments of 'vtb::Scoreboard'`; the real reason is in the
`note:` lines below it (`]d` and read on).

**Formatters.** Specialize `std::formatter<T>` with `parse` and a `const` `format`. Take the context
as `auto&`: a `format(const T&, std::format_context&)` works with `std::format` but fails
`std::formattable<T, char>`, which tries other context types. `{:d}` prints a `bool` as 0 or 1, and
`std::uint8_t` formats as a number, not a character (`{:#04x}` gives `0x0a`). Literal braces are
written `{{` and `}}`.

**Don't-care fields.** A defaulted `operator==` compares every member. When the specification says a
field is undefined in some state (`dout` while the FIFO is empty), write `operator==` by hand so it
skips that field exactly then.

## Your task

New files: `include/vtb/scoreboard.hpp` and `tb/fifo_view.hpp`. Edit `tb/fifo_tb.cpp`: the
hand-written expectations of stage 2 give way to the scoreboard.

```cpp
// include/vtb/scoreboard.hpp
namespace vtb {
template <class S>
concept Snapshot = std::equality_comparable<S> && std::formattable<S, char>;

template <class T>
concept Observable = requires(const T& t) {
    { observe(t) } -> Snapshot;
};

template <Observable Model, Observable Dut>
    requires std::same_as<decltype(observe(std::declval<const Model&>())),
                          decltype(observe(std::declval<const Dut&>()))>
class Scoreboard {
public:
    using snapshot = decltype(observe(std::declval<const Model&>()));
    struct Mismatch { std::uint64_t cycle; snapshot expected, actual; };

    Scoreboard(const Model& model, const Dut& dut, std::size_t keep = 10);  // holds references
    bool check(std::uint64_t cycle);            // observe both now; true when equal
    std::uint64_t checks() const;
    std::uint64_t mismatches() const;
    std::span<const Mismatch> first_mismatches() const;  // the first `keep`
    bool passed() const;                        // checks() > 0 && mismatches() == 0
    std::string report() const;
};
}  // namespace vtb

// tb/fifo_view.hpp
struct FifoView {
    bool full, empty;
    unsigned count;
    std::uint8_t dout;                          // defined only while !empty
    bool operator==(const FifoView&) const;     // dout compared only when not empty
};
template <> struct std::formatter<FifoView>;   // {count=2 full=0 empty=0 dout=0x17}, dout=-- if empty
namespace vtb { FifoView observe(const Fifo<std::uint8_t, VTB_FIFO_DEPTH>&); }
FifoView observe(const Vfifo&);
```

Rules:

1. `check()` observes both sides, compares with `==`, counts, keeps the first `keep` mismatches and
   never throws. The scoreboard does not own the model or the DUT and must not outlive them.
2. `passed()` is false when nothing was checked.
3. `report()`: the first line is exactly `scoreboard: <checks> checks, <mismatches> mismatches`.
   Each kept mismatch is two lines, `  cycle <n>: expected <snapshot>` and then `actual <snapshot>`
   right-aligned so that `actual` ends in the column where `expected` ends.
4. The lockstep loop, every cycle: set the inputs, `sim.settle()`, `sb.check(sim.cycle())`, then
   `model.step(push, din, pop)` and `sim.tick()`. After the last tick, settle and check once more.
5. The directed sequence must reach: full; a push while full; push and pop together while full;
   empty; a pop while empty; push and pop together while empty; push and pop together in between;
   at least three wraps of the pointers. Use `din` values that never repeat within a wrap.
6. `fifo_tb` prints `report()` and exits 0 only if `passed()` and `!sim.failed()`, else 1.

On `fifo_bug_wrap.sv` a directed testbench written to these rules prints (first two of the ten
kept mismatches):

```text
scoreboard: 63 checks, 18 mismatches
  cycle 24: expected {count=1 full=0 empty=0 dout=0x16}
              actual {count=1 full=0 empty=0 dout=0x00}
  cycle 25: expected {count=2 full=0 empty=0 dout=0x16}
              actual {count=2 full=0 empty=0 dout=0x00}
```

The read pointer walked past entry 4 into a slot that does not exist at `DEPTH=5`.

## What the checks test

Stages 1 and 2 run first. The mutants live in `tests/rtl/`; each is the reference FIFO with one
line changed. Read them after your testbench catches them, not before.

| check (`ctest -R`) | verifies | a failure usually means |
|---|---|---|
| `s3.scoreboard_unit` | with toy model and DUT types in a namespace `toy`: `check()` results and counts; `keep = 2` with 5 mismatches keeps 2, counts 5; `passed()` false with 0 checks; `report()` text exact, including the alignment | report format; `passed()` true when nothing ran |
| `s3.scoreboard_concepts` | `Observable<toy::Model>`, not `Observable<int>`; a scoreboard over two different snapshot types does not compile; a snapshot without a formatter is not a `Snapshot` | constraints missing or looser than specified |
| `s3.fifo_view` | equal views when both are empty whatever `dout` holds; unequal when not empty and `dout` differs; `std::format` gives `{count=0 full=0 empty=1 dout=--}` | `operator==` defaulted; formatter text |
| `s3.fifo_pass` | your `fifo_tb` on `rtl/fifo.sv`: exit 0, at least 50 checks, 0 mismatches | the lockstep order of rule 4 |
| `s3.mutant_overflow` | push accepted while full: exit 1 (not a crash) and a `cycle <n>:` line | no push while full |
| `s3.mutant_underflow` | pop accepted while empty | no pop while empty |
| `s3.mutant_full_both` | push and pop while full also pushes | no push and pop while full |
| `s3.mutant_wrap` | pointers wrap at 8, not at `DEPTH` | fewer than one wrap |
| `s3.mutant_count_both` | `count` goes up on push and pop together | no push and pop in between |
| `s3.mutant_late_dout` | `dout` registered, one cycle late | `dout` not compared after the first push |

## Run it by hand

```sh
cmake --build build -j --target fifo_tb && ./build/fifo_tb
cmake -S tests -B build/check -DVTB_STAGE=3        # the checks' build, mutants included
cmake --build build/check -j --target fifo_tb_bug_wrap
./build/check/fifo_tb_bug_wrap +trace=bug.fst && surfer bug.fst
ctest --test-dir build/check -R '^s3\.' --output-on-failure
```

A report's `cycle n` is the tick that starts at time 10n with the default timing: its inputs appear
at 10n + 1 and its rising edge is at 10n + 5. Look there in the waveform.

## When it goes wrong

- **`no viable constructor or deduction guide`** for `Scoreboard`: a constraint failed. Read the
  notes: usually `observe` is in the wrong namespace (see ADL above) or the two snapshot types differ.
- **`call to function 'observe' that is neither visible ... nor found by argument-dependent
  lookup`**: move the model's `observe` into `namespace vtb`.
- **`std::formattable<FifoView, char>` is false although `std::format` works**: your `format` takes
  `std::format_context&`; take `auto&`.
- **A mutant passes**: your stimulus never reaches its condition. The table above says which.
  Trace it with `+trace=` and look for the state the mutant needs.
- **Failures on the correct FIFO at cycle 0 or right after reset**: checking before `settle()`, or
  stepping the model before `check()`.
- **Every cycle mismatches after the first**: the model and RTL disagree once and stay apart. Only
  the first mismatch matters; `keep` keeps the report short.
- `<leader>db` inside `Scoreboard::check` with a condition (`<leader>dB`, `cycle == 27`) stops at
  the reported cycle. `grr` on `observe` lists every overload.

## Go deeper

- cppreference: `cpp/language/adl.html`, `cpp/language/requires.html`, `cpp/language/constraints.html`,
  `cpp/language/class_template_argument_deduction.html`, `cpp/utility/format/formatter.html`,
  `cpp/utility/format/formattable.html`, `cpp/utility/format/spec.html`,
  `cpp/language/default_comparisons.html`.
- `~/learn/projects/cpp/argparse/include/argparse/argparse.hpp` lines 107 to 116:
  `HasStreamableTraits` asks "can this be printed?" with SFINAE; `std::formattable` asks the same
  question of `std::format` in one concept.
- The SystemVerilog track's exercise 22 (`~/dotfiles/learn/tracks/systemverilog/22-uvm-lite/`,
  `fifo_tb_pkg.sv` line 69) has a class-based `Scoreboard` fed by a monitor, comparing popped
  transactions against a queue. Work out what lockstep comparison catches that it cannot (a wrong
  `count` or `full` with correct data) and what it costs (a cycle-accurate model).
- Stretch (unchecked): let a snapshot optionally provide `diff(a, b)` naming the fields that differ,
  and have `report()` use it when `if constexpr (requires { diff(e, a); })` holds. Write a seventh
  mutant of your own that your directed test misses. Add a `Scoreboard` overload for
  transaction-level checks that takes the snapshots directly instead of observing.
