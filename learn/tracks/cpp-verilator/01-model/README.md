# Stage 1 · A golden model

At the end of this stage `vtb::Fifo<T, Depth>` models the SystemVerilog track's FIFO edge for edge, and most of its tests run inside the compiler.

## Where this shows up for real

Every scoreboard compares the RTL against something, and that something is the reference (golden) model: the specification in executable form. Written in C++, one model serves three places: a Verilator testbench (stages 2 to 4), any commercial simulator through DPI (stage 5), and plain unit tests that run in milliseconds.

The design follows the hardware. A design has FIFOs at many widths and depths, so the model is a template over the element type and the depth, like the RTL's `W` and `DEPTH`; a wrong instantiation fails at compile time instead of in a regression.

Depth is a hardware constant, so storage is a `std::array` member: no allocation, no pointer to chase, and the whole model is a plain value you can copy to snapshot it.

Popping an empty FIFO is something a testbench does on purpose, so "nothing came out" is part of the return type (`std::optional<T>`), not an exception or a magic value.

The subtle part is the clock edge. The RTL decides push and pop from the state *before* the edge. A model that calls `pop()` and then `push()` accepts a push into a full FIFO that the RTL correctly rejects, and the mismatch gets blamed on the RTL. So the model also has `step()`: one rising edge with the RTL's rule.

Finally, everything is `constexpr`. Tests run during compilation, and undefined behaviour during constant evaluation is a compile error, so an out-of-range index in the model cannot hide.

## What you'll learn

- **Class templates with type and non-type parameters**: one model for every width and depth, the C++ spelling of `parameter type T` and `parameter int DEPTH`.
- **Concepts on `T`**: a wrong element type fails with one line that names the missing requirement.
- **`static_assert`**: rejects an instantiation that is never valid (depth 0) with your own message.
- **A `std::array` ring buffer**: fixed storage, no heap, any depth, not only powers of two.
- **`std::optional`**: "empty" lives in the type, so callers cannot forget to check it.
- **`constexpr` and compile-time tests**: tests that run in the compiler and turn UB into errors.

## Concepts, worked through

The example models a pipeline of fixed latency, a different block from the FIFO: what goes in on cycle n comes out on cycle n + Latency, and a bubble is `std::nullopt`.

```cpp
#include <array>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <optional>
#include <print>
#include <string>

template <class T>
concept Beat =
    std::copyable<T> && std::default_initializable<T>;

// What goes in on cycle n comes out on n + Latency.
template <Beat T, std::size_t Latency>
class Delay {
    static_assert(Latency >= 1,
                  "a zero-latency pipe is a wire");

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
    bool ok = !d.step(10) && !d.step(11);
    ok = ok && !d.step(std::nullopt);
    ok = ok && d.step(12) == 10 && d.step(13) == 11;
    return ok && d.step(14) == std::nullopt;
}
static_assert(three_cycle_latency());

int main() {
    Delay<int, 2> d;
    for (int i = 0; i < 4; ++i) {
        auto out = d.step(i * 100);
        std::println("cycle {}: in={} out={}", i, i * 100,
                     out ? std::to_string(*out) : "-");
    }
}
```

Build and run it:

```sh
c++ -std=c++26 -Wall -Wextra delay.cpp && ./a.out
```

After two empty cycles it prints `cycle 2: in=200 out=0` and `cycle 3: in=300 out=100`.

**Templates and non-type parameters.** `Delay<std::uint16_t, 3>` and `Delay<int, 2>` are different types, each compiled separately. `Latency` is a constant inside the class, so it can size the `std::array` and appear in `static_assert`.

The cost: a run-time number cannot be a template argument. A depth read from a config file needs a different technique, and stage 5 has one.

**Concepts.** `template <Beat T>` only accepts types for which `Beat<T>` is true. `<concepts>` supplies the building blocks: `std::copyable`, `std::default_initializable`, `std::semiregular` (both of those) and `std::equality_comparable`.

A FIFO model needs exactly these: `std::array<T, N>` default-constructs its elements, entries are copied in and out, and the scoreboard in stage 3 compares them with `==`. A violation names the reason:

```text
because 'std::unique_ptr<int>' does not
satisfy 'semiregular'
```

You can test a constraint without triggering an error by asking in a `requires` expression. This is `false` for a type the constraint rejects:

```cpp
template <class T>
concept CanFifo = requires { typename Fifo<T, 4>; };
```

**`static_assert` versus a concept.** A concept decides which types take part at all, and tools can ask about it, as `CanFifo` does. A `static_assert` inside the class is for combinations that are never valid, and it prints your message, for example `static assertion failed due to requirement '0UL >= 1'` followed by the text you wrote. Depth 0 is the classic case: without the assert, `% Depth` divides by zero.

**`std::optional`.** `return std::nullopt;` means nothing, `return v;` a value. Test it with `if (auto v = f.pop())` or `has_value()`. `opt == 7` is false when `opt` is empty, so comparisons in tests need no guard.

The traps: `*opt` on an empty optional is undefined behaviour at run time (and a compile error during constant evaluation); `.value()` throws `std::bad_optional_access`; `.value_or(0)` gives a default.

**`constexpr` tests.** `static_assert(three_cycle_latency());` runs the function in the compiler. Constant evaluation rejects undefined behaviour. Reading `a[3]` of a 3-element `std::array` fails the build, pointing at the line:

```text
read of dereferenced one-past-the-end pointer
is not allowed in a constant expression
```

The limits: a `constexpr` function cannot do I/O, and libc++ here has no `constexpr` `<cmath>` yet (`std::abs(double)` is rejected in a constant expression).

| tool | use it for |
|---|---|
| `template <class T, size_t N>` | per type and depth |
| `template <Concept T>` | which types are allowed |
| `static_assert(c, "why")` | never-valid combinations |
| `std::optional<T>` | a result that may be absent |
| `static_assert(test())` | tests run by the compiler |

## Your task

Write `include/vtb/fifo_model.hpp`; the starter compiles, with a TODO wherever behaviour is missing, so the checks fail on what it does rather than on build errors. Don't edit `tests/`: `learn` owns it and refreshes it before every check. `CMakeLists.txt` is a starter you will extend in stage 2.

```cpp
#include <concepts>
#include <cstddef>
#include <optional>
namespace vtb {

template <class T>
concept FifoElement =
    std::semiregular<T> && std::equality_comparable<T>;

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

    // false, and no change, when full
    constexpr bool push(const T& v);
    // std::nullopt when empty
    constexpr std::optional<T> pop();
    // the oldest entry: the RTL's dout
    constexpr std::optional<T> front() const;
    // one rising edge
    constexpr Step step(bool push, const T& din,
                        bool pop);
    constexpr void reset();
    constexpr std::size_t size() const;
    constexpr bool empty() const;
    constexpr bool full() const;
};

}  // namespace vtb
```

Rules:

1. `Depth` may be any value from 1 up; 5 is tested. `Fifo<int, 0>` must fail to compile through a `static_assert` with a message of your choice.
2. `T` must satisfy `FifoElement`. `Fifo<std::unique_ptr<int>, 4>` and a `T` without `==` must not compile; `std::uint8_t`, `int` and `std::array<std::uint32_t, 4>` (a 128-bit beat) must.
3. Storage is one `std::array<T, Depth>` member plus indices. No heap, no `std::vector` or `std::deque`; `Fifo<int, 4>` is trivially copyable.
4. `push`, `pop` and `front` keep first-in, first-out order through any number of wraps.
5. `step(push, din, pop)` decides both from the state before the edge, then applies them: `pushed = push && !full()` and `popped = pop && !empty()`.
6. So a full FIFO with push and pop pops and does not push; an empty one with both pushes and does not pop; otherwise both happen, the size is unchanged and `front()` moves on.
7. `reset()` empties the FIFO; no old entry ever comes back out.
8. Every member is `constexpr`, nothing throws, nothing prints.

A trace of `Fifo<int, 2>`, one line per cycle: the inputs (push, din, pop), the state before (size, front), the `Step` returned, and the state after.

```text
cyc  in        before   Step    after
0    1,10,0    0,-      {1,0}   1,10
1    1,11,0    1,10     {1,0}   2,10 (full)
2    1,12,1    2,10     {0,1}   1,11
3    1,13,1    1,11     {1,1}   1,13
4    0,-,1     1,13     {0,1}   0,-
5    1,14,1    0,-      {1,0}   1,14
```

## What the checks test

The checks live in `tests/stage1/`; each is a CTest test, and `ctest -R <name>` runs one.

- **s1.model_static**: the cases of `tests/stage1/model_cases.hpp`, run as a program, one line each: FIFO order at depths 1, 2, 3, 5 and 8 with pushes refused when full; 100 steps of wrap at depth 3; the three both-at-once cases of rules 5 and 6 with their `Step` values; an idle step; `reset()`; a 128-bit `std::array` element; `depth` and `value_type`. Then the constraints: `CanFifo` is true for `int`, `std::uint8_t` and `std::array<std::uint32_t, 4>`, false for `std::unique_ptr<int>` and for a struct without `==`; and `Fifo<int, 4>` is trivially copyable. A failure usually means the index wraps at a power of two or one entry early, `step` decides after it pops, the concept is too loose, or the storage is on the heap.
- **s1.model_constexpr**: the same cases as `static_assert`s, so they must also hold during constant evaluation. A failure is a build error naming the case; it usually means UB in the model (an index out of range) or something on the path that isn't `constexpr`.
- **s1.fail_depth0**: `tests/stage1/fail_depth0.cpp` (`Fifo<int, 0>`) must not compile, and the compiler output must contain `static assertion failed`. A failure usually means the `static_assert` is missing, so the error is a different one, or there is none.
- **s1.model_diff**: 200 000 random steps against a `std::deque` reference at depths 1, 2, 3, 4, 5, 8 and 16, under ASan and UBSan; it prints the first step that differs. A failure usually means a corner the listed cases did not reach.

Everything compiles with `-Wall -Wextra -Werror`, so a warning in your header fails the build. These checks run again in every later stage, as CI would: a change in stage 5 that breaks the model fails there too.

## Run it by hand

The checks are a CMake project in `tests/`. Build and run it the way `learn check` does:

```sh
cd ~/learn/workspace/cpp-verilator
cmake -S tests -B build/check -DVTB_STAGE=1
cmake --build build/check -j
ctest --test-dir build/check --output-on-failure
```

Add `-R s1.model_diff` to the last line to run one test. A compile-time test that fails shows up as a build error naming the `static_assert`, not as a failing test.

`learn check` (`<leader>lc` in nvim) runs the same steps and also links `compile_commands.json` into the project root, so clangd sees your include paths.

## When it goes wrong

- **`constraints not satisfied for class template 'Fifo'`**: read the `note: because` lines; they name the concept that failed. `]d` jumps between diagnostics, `K` on `FifoElement` shows its definition.
- **`not an integral constant expression`**, with a note such as `one-past-the-end pointer`: the model hit UB during a compile-time test. The note gives the line in your header; `grd` on the test function shows which case.
- **`cannot be used in a constant expression`**: something on the path is not `constexpr` (I/O, a `std::deque`, `<cmath>`).
- **Passes at depth 4, fails at depth 5**: the wrap uses a mask or relies on overflow. Write it as `(i + 1) % Depth` or a compare-and-reset, as the RTL does.
- **`s1.model_diff` reports a step**: set `<leader>db` in `step()`, then `<leader>dc`, choose "Debug an executable…" and give it `build/check/stage1/s1_model_diff`. `<leader>th` shows the deduced type of every `auto`.

## Go deeper

The offline cppreference pages (`learn docs cpp` opens the index) live under one directory:

```text
~/learn/docs/cppreference/reference/en/
```

Inside it:

```text
cpp/language/class_template.html
cpp/language/template_parameters.html
cpp/language/constraints.html
cpp/concepts/semiregular.html
cpp/utility/optional.html
cpp/container/array.html
cpp/language/constexpr.html
cpp/language/static_assert.html
```

Real code to read with `grd` and `K`:

```text
~/learn/projects/cpp/SPSCQueue/
  include/rigtorp/SPSCQueue.h
~/learn/projects/cpp/argparse/
  include/argparse/argparse.hpp
```

- **SPSCQueue.h, line 125**: wraps an index without a power of two, as your model must.
- **SPSCQueue.h, line 215**: `front()` returns `T*` where yours returns `std::optional<T>`. Work out why a lock-free queue chooses the pointer (no copy, and the slot stays valid until `pop()`), and why a golden model can afford the copy.
- **argparse.hpp, lines 90 to 116**: `HasContainerTraits` detects a container with `std::void_t` and partial specialisation, the pre-C++20 way. Rewrite `IsContainer` as a four-line concept.

Stretch goals (unchecked):

- Mark `step()` and `pop()` `[[nodiscard]]` and see which of your tests ignore results.
- Check that `std::bitset<72>` (an ECC word) satisfies `FifoElement`.
- Give `Fifo` a `std::formatter` that prints `[0x11 0x22 | 2/5]`, oldest first; stage 3 relies on formatters.
