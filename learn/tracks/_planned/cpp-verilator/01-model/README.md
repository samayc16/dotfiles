# Stage 1 · A golden model: `Fifo<T, Depth>`

At the end of this stage `vtb::Fifo<T, Depth>` models the SystemVerilog track's FIFO edge for edge,
and most of its tests run inside the compiler.

## Where this shows up for real

Every scoreboard compares the RTL against something, and that something is the reference (golden)
model: the specification in executable form. Written in C++, one model serves three places: a
Verilator testbench (stages 2 to 4), any commercial simulator through DPI (stage 5), and plain unit
tests that run in milliseconds. That reuse is why it is worth writing well.

The design follows the hardware. A design has FIFOs at many widths and depths, so the model is a
template over the element type and the depth, like the RTL's `W` and `DEPTH` parameters; a wrong
instantiation fails at compile time instead of in a regression. Depth is a hardware constant, so
storage is a `std::array` member: no allocation, no pointer to chase, and the whole model is a plain
value you can copy to snapshot it. Popping an empty FIFO is something a testbench does on purpose,
so "nothing came out" is part of the return type (`std::optional<T>`), not an exception or a magic
value.

The subtle part is the clock edge. A transaction-level model with `push()` and `pop()` cannot say
what the RTL does when both arrive on one edge: the RTL decides both from the state *before* the
edge. A model that calls `pop()` and then `push()` accepts a push into a full FIFO that the RTL
correctly rejects, and the mismatch gets blamed on the RTL. So the model also has `step()`, one
rising edge with the RTL's rule. Finally, everything is `constexpr`: tests run during compilation,
and undefined behaviour during constant evaluation is a compile error, so an out-of-range index in
the model cannot hide.

## What you'll learn

- **Class templates with type and non-type parameters**: one model for every width and depth, the
  C++ spelling of `parameter type T` and `parameter int DEPTH`.
- **Concepts on `T`**: a wrong element type fails with one line that names the missing requirement.
- **`static_assert`**: rejects an instantiation that is never valid (depth 0) with your own message.
- **A `std::array` ring buffer**: fixed storage, no heap, any depth, not only powers of two.
- **`std::optional`**: "empty" lives in the type, so callers cannot forget to check it.
- **`constexpr` and compile-time tests**: tests that run in the compiler and turn UB into errors.

## Concepts, worked through

The example models a pipeline of fixed latency (a different block from the FIFO): what goes in on
cycle n comes out on cycle n + Latency, and a bubble is `std::nullopt`.

```cpp
#include <array>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <print>

template <class T>
concept Beat = std::copyable<T> && std::default_initializable<T>;

// A pipeline of fixed latency: what goes in on cycle n comes out on cycle n + Latency.
template <Beat T, std::size_t Latency>
class Delay {
    static_assert(Latency >= 1, "a zero-latency pipe is a wire; use T directly");

public:
    constexpr std::optional<T> step(std::optional<T> in) {
        std::optional<T> out = stages_[pos_];
        stages_[pos_] = in;
        pos_ = (pos_ + 1) % Latency;
        return out;
    }

private:
    std::array<std::optional<T>, Latency> stages_{};
    std::size_t pos_ = 0;
};

constexpr bool three_cycle_latency() {
    Delay<std::uint16_t, 3> d;
    bool ok = !d.step(10) && !d.step(11) && !d.step(std::nullopt);
    ok = ok && d.step(12) == 10 && d.step(13) == 11;
    return ok && d.step(14) == std::nullopt;
}
static_assert(three_cycle_latency());

int main() {
    Delay<int, 2> d;
    for (int i = 0; i < 4; ++i) {
        auto out = d.step(i * 100);
        std::println("cycle {}: in={} out={}", i, i * 100, out ? std::to_string(*out) : "-");
    }
}
```

`c++ -std=c++26 -Wall -Wextra delay.cpp && ./a.out` prints `cycle 2: in=200 out=0` and
`cycle 3: in=300 out=100` after two empty cycles.

**Templates and non-type parameters.** `Delay<std::uint16_t, 3>` and `Delay<int, 2>` are different
types, each compiled separately. `Latency` is a constant inside the class, so it can size the
`std::array` and appear in `static_assert`. The cost of this is that a run-time number cannot be a
template argument: a depth read from a config file needs a different technique (stage 5 has one).

**Concepts.** `template <Beat T>` only accepts types for which `Beat<T>` is true. The standard
library supplies the building blocks in `<concepts>`: `std::copyable`, `std::default_initializable`,
`std::semiregular` (both of those), `std::equality_comparable`. A FIFO model needs exactly
these: `std::array<T, N>` default-constructs its elements, entries are copied in and out, and the
scoreboard in stage 3 compares them with `==`. A violation names the reason:
`because 'std::unique_ptr<int>' does not satisfy 'semiregular'`. You can test a constraint without
triggering an error by asking a question in a `requires` expression:
`template <class T> concept CanFifo = requires { typename Fifo<T, 4>; };` is `false` for a type
the constraint rejects.

**`static_assert` versus a concept.** A concept decides which types take part at all, and tools can
ask about it (as `CanFifo` does). A `static_assert` inside the class is for combinations that are
never valid, and it prints your message: `static assertion failed due to requirement '0UL >= 1': a
FIFO needs at least one entry`. Depth 0 is the classic case: without the assert, `% Depth` divides by
zero.

**`std::optional`.** `return std::nullopt;` for "nothing", `return v;` for a value. Test it with
`if (auto v = f.pop())` or `has_value()`. `opt == 7` is false when `opt` is empty, so comparisons in
tests need no guard. `*opt` on an empty optional is undefined behaviour at run time and a compile
error during constant evaluation; `.value()` throws `std::bad_optional_access`; `.value_or(0)` gives
a default.

**`constexpr` tests.** `static_assert(three_cycle_latency());` runs the function in the compiler.
Constant evaluation rejects undefined behaviour, so reading `a[3]` of a 3-element `std::array` fails
the build with `read of dereferenced one-past-the-end pointer is not allowed in a constant
expression`, pointing at the line. The limits: a `constexpr` function cannot call I/O, and libc++
here does not yet have a `constexpr` `<cmath>` (`std::abs(double)` is rejected in a constant
expression).

| tool | use it for |
|---|---|
| `template <class T, std::size_t N>` | one model per element type and depth |
| `template <Concept T>` | which types are allowed, checkable with `requires` |
| `static_assert(cond, "why")` | combinations that are never valid |
| `std::optional<T>` | a result that may be absent |
| `constexpr` + `static_assert(test())` | tests that run in the compiler |

## Your task

Write `include/vtb/fifo_model.hpp`; the starter has the skeleton and TODOs. Don't edit `tests/`:
`learn` owns it and refreshes it before every check. `CMakeLists.txt` is a starter you will extend in
stage 2.

```cpp
namespace vtb {

template <class T>
concept FifoElement = std::semiregular<T> && std::equality_comparable<T>;

struct Step {
    bool pushed;  // this edge wrote din
    bool popped;  // this edge dropped the oldest entry
    bool operator==(const Step&) const = default;
};

template <FifoElement T, std::size_t Depth>
class Fifo {
public:
    using value_type = T;
    static constexpr std::size_t depth = Depth;

    constexpr bool push(const T& v);                         // false, and no change, when full
    constexpr std::optional<T> pop();                        // std::nullopt when empty
    constexpr std::optional<T> front() const;                // oldest entry: the RTL's dout
    constexpr Step step(bool push, const T& din, bool pop);  // one rising edge
    constexpr void reset();
    constexpr std::size_t size() const;
    constexpr bool empty() const;
    constexpr bool full() const;
};

}  // namespace vtb
```

Rules:

1. `Depth` may be any value from 1 up; 5 is tested. `Fifo<int, 0>` must fail to compile through a
   `static_assert` with a message of your choice.
2. `T` must satisfy `FifoElement`. `Fifo<std::unique_ptr<int>, 4>` and a `T` without `==` must not
   compile; `std::uint8_t`, `int` and `std::array<std::uint32_t, 4>` (a 128-bit beat) must.
3. Storage is one `std::array<T, Depth>` member plus indices. No heap, no `std::vector` or
   `std::deque`; `Fifo<int, 4>` is trivially copyable.
4. `push`, `pop` and `front` keep first-in, first-out order through any number of wraps.
5. `step(push, din, pop)` decides both from the state before the edge, then applies them:
   `pushed = push && !full()`, `popped = pop && !empty()`. A full FIFO with push and pop pops and
   does not push; an empty one with both pushes and does not pop; otherwise both happen, the size is
   unchanged and `front()` moves to the next entry.
6. `reset()` empties the FIFO; no old entry ever comes back out.
7. Every member is `constexpr`, nothing throws, nothing prints.

A trace of `Fifo<int, 2>`:

| cycle | push, din, pop | before: size, front | `Step` returned | after: size, front |
|---|---|---|---|---|
| 0 | 1, 10, 0 | 0, – | {1, 0} | 1, 10 |
| 1 | 1, 11, 0 | 1, 10 | {1, 0} | 2, 10 (full) |
| 2 | 1, 12, 1 | 2, 10 | {0, 1} | 1, 11 |
| 3 | 1, 13, 1 | 1, 11 | {1, 1} | 1, 13 |
| 4 | 0, –, 1 | 1, 13 | {0, 1} | 0, – |
| 5 | 1, 14, 1 | 0, – | {1, 0} | 1, 14 |

## What the checks test

| check (`ctest -R`) | verifies | a failure usually means |
|---|---|---|
| `s1.model_static` | compiles with `-Wall -Wextra -Werror`; `static_assert`s on FIFO order at depths 1, 2, 3, 5 and 8, 100 steps of wrap at depth 3, the three both-at-once cases of rule 5 with their `Step` values, `reset()`, `depth` and `value_type` | the index wraps at a power of two or one entry early; `step` decides after it pops |
| `s1.model_static` (constraints) | `CanFifo` true for `int`, `std::uint8_t`, `std::array<std::uint32_t, 4>`; false for `std::unique_ptr<int>` and a struct without `==`; `std::is_trivially_copyable_v<Fifo<int, 4>>` | concept too loose or too strict; heap storage |
| `s1.fail_depth0` | `tests/stage1/fail_depth0.cpp` (`Fifo<int, 0>`) must not compile, and the compiler output must contain `static assertion failed` | the static_assert is missing, so the error is something else (or none) |
| `s1.model_diff` | 200 000 random steps against a `std::deque` reference at depths 1, 2, 3, 4, 5, 8 and 16, under ASan and UBSan; prints the first step that differs | a corner the compile-time cases did not reach |

These run again in every later stage, as CI would: a change in stage 5 that breaks the model fails
there too.

## Run it by hand

The checks are a CMake project in `tests/`; build and run it the way `learn check` does:

```sh
cd ~/learn/workspace/cpp-verilator
cmake -S tests -B build/check -DVTB_STAGE=1
cmake --build build/check -j
ctest --test-dir build/check --output-on-failure      # add -R s1.model_diff for one test
```

A compile-time test that fails shows up as a build error naming the `static_assert`, not as a
failing test. `learn check` (`<leader>lc` in nvim) runs the same steps and also links
`compile_commands.json` into the project root so clangd sees your include paths.

## When it goes wrong

- **`constraints not satisfied for class template 'Fifo'`**: read the `note: because` lines, they
  name the concept that failed. `]d` jumps between diagnostics, `K` on `FifoElement` shows its
  definition.
- **`static assertion expression is not an integral constant expression`** with a note such as
  `read of dereferenced one-past-the-end pointer`: the model hit UB during a compile-time test. The
  note gives the line in your header; `grd` on the test function shows which case.
- **`non-constexpr function ... cannot be used in a constant expression`**: something on the path
  is not `constexpr` (I/O, a `std::deque`, `<cmath>`).
- **Passes at depth 4, fails at depth 5**: the wrap uses a mask or relies on overflow. Write it as
  `(i + 1) % Depth` or a compare-and-reset, as the RTL does.
- **`s1.model_diff` reports a step**: set `<leader>db` in `step()`, then `<leader>dc` and choose
  "Debug an executable…" with `build/check/s1_model_diff`. `<leader>th` shows the deduced type of
  every `auto`.

## Go deeper

- Docs (`learn docs cpp`, or the files directly under `~/learn/docs/cppreference/reference/en/`):
  `cpp/language/class_template.html`, `cpp/language/template_parameters.html`,
  `cpp/language/constraints.html`, `cpp/concepts/semiregular.html`, `cpp/utility/optional.html`,
  `cpp/container/array.html`, `cpp/language/constexpr.html`, `cpp/language/static_assert.html`.
- `~/learn/projects/cpp/SPSCQueue/include/rigtorp/SPSCQueue.h`: line 125 wraps an index without a
  power of two, as your model must; line 215 `front()` returns `T*` where yours returns
  `std::optional<T>`. Work out why a lock-free queue chooses the pointer (no copy, and the slot stays
  valid until `pop()`), and why a golden model can afford the copy.
- `~/learn/projects/cpp/argparse/include/argparse/argparse.hpp` lines 90 to 116: `HasContainerTraits`
  detects a container with `std::void_t` and partial specialisation, the pre-C++20 way. Rewrite
  `IsContainer` as a four-line concept.
- Stretch (unchecked): mark `step()` and `pop()` `[[nodiscard]]` and see which of your tests ignore
  results. Check that `std::bitset<72>` (an ECC word) satisfies `FifoElement`. Give `Fifo` a
  `std::formatter` that prints `[0x11 0x22 | 2/5]`, oldest first; stage 3 relies on formatters.
