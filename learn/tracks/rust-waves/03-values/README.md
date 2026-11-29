# Stage 3 · Four-state values over time

At the end of this stage `Trace::parse(&text)` loads a whole dump. Every value change is normalized to its signal's width, each signal keeps a sorted change list, and `trace.value_at(id, t)` answers in O(log n).

## Where this shows up for real

"What was `count` at 25 ns?" is the question a waveform viewer asks for every pixel column as you scroll, and the one every waveform-checking script asks at each clock edge.

VCD carries SystemVerilog's four-state `logic`: each bit is 0, 1, x or z. To save space the writer drops leading bits. The Icarus fixture starts the 8-bit `count` as `bx $` and the 32-bit `cycles` as `b0 (`.

IEEE 1364 §18 says how to put them back: extend on the left with 0 if the leftmost written bit is 0 or 1, with x if it is x, and with z if it is z. Get that wrong and every multi-bit comparison in stage 4 is wrong.

The fixtures also show 2-state vs 4-state simulation. In Icarus, `count` is x until the first clock edge, and `zbus` is z while nothing drives it. In Verilator, which is 2-state, both start as 0.

Two more facts of real dumps shape the storage. Writers repeat values that didn't change (`$dumpall`, `$dumpon`, checkpoints), and some record several values for one signal at one timestamp (delta-cycle glitches).

A query tool wants one value per timestamp and only real changes. So each signal's list keeps an invariant: times strictly increase, and neighbours differ.

The file arrives in time order, so the list is built by appending. A sorted `Vec` with binary search beats a `BTreeMap` here on every count that matters, as measured below.

Rust makes the trade-offs visible in the types: `f64` takes `Eq` and `Hash` away from `Value`, `fit(self)` consumes a value instead of copying it, and a `SignalId` newtype can't be mixed up with some other index.

## What you'll learn

- **Domain enums and their derives**: `Bit` is `Copy` and `Eq`; `Value` holds an `f64`, so it can only be `PartialEq`.
- **`FromStr` with `collect::<Result<Vec<_>, _>>()`**: parse every character and stop at the first bad one, with no explicit loop.
- **Consuming methods**: `fit(self, width)` reuses the `Vec` it was given, so nothing is cloned.
- **Sorted `Vec` vs `BTreeMap`**: `partition_point` against `range`, timed with `std::time::Instant`.
- **`HashMap<String, _>` looked up with a `&str`**, through `Borrow`.
- **Invariants at the write site**, with `last_mut()` and slice patterns.

## Concepts, worked through

### Domain enums and collecting

An iterator of `Result<T, E>` collects into `Result<Vec<T>, E>`. The first `Err` stops the iteration and becomes the result, which is exactly "parse each character". `ok_or` turns the `Option` from a lookup into a `Result` carrying the error you choose.

```rust
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Base {
    A,
    C,
    G,
    T,
}

#[derive(Debug, Clone, PartialEq)]
struct Strand(Vec<Base>);

#[derive(Debug, PartialEq)]
enum StrandError {
    Empty,
    BadBase(char),
}

impl Base {
    fn from_char(c: char) -> Option<Base> {
        match c.to_ascii_uppercase() {
            'A' => Some(Base::A),
            'C' => Some(Base::C),
            'G' => Some(Base::G),
            'T' => Some(Base::T),
            _ => None,
        }
    }
}

impl FromStr for Strand {
    type Err = StrandError;
    fn from_str(s: &str) -> Result<Strand, StrandError> {
        if s.is_empty() {
            return Err(StrandError::Empty);
        }
        // Results collect into a Result: the first
        // Err stops the loop.
        let bases = s
            .chars()
            .map(|c| {
                Base::from_char(c)
                    .ok_or(StrandError::BadBase(c))
            })
            .collect::<Result<Vec<Base>, StrandError>>()?;
        Ok(Strand(bases))
    }
}

fn main() {
    println!("{:?}", "gatTACA".parse::<Strand>());
    println!("{:?}", "GATXACA".parse::<Strand>());
    println!("{:?}", "".parse::<Strand>());
}
```

```text
Ok(Strand([G, A, T, T, A, C, A]))
Err(BadBase('X'))
Err(Empty)
```

`Base` derives `Copy` because it is a plain tag, as cheap to copy as a byte.

Add a `Reading::Celsius(f64)` variant to an enum, and `#[derive(Eq)]` fails with E0277: `f64: Eq` is not satisfied. `NaN != NaN` breaks the "equal to itself" rule that `Eq` promises, and `Hash` goes with it.

That is why `Value`, which has `Real(f64)`, is only `PartialEq`, while `Bit` is `Eq + Hash`.

### Sorted `Vec` or `BTreeMap`?

Both answer "which entry is in effect at t". On a sorted slice, `partition_point(|e| e.time <= t)` is the index of the first entry after t, so the entry before it is the answer. On a `BTreeMap`, `range(..=t).next_back()` does the same. The question is which one to store.

```rust
use std::collections::BTreeMap;
use std::time::Instant;

/// A setpoint log: (time, value) pairs in time order.
fn value_at(log: &[(u64, i32)], t: u64) -> Option<i32> {
    // Index of the first entry *after* t: the one
    // before it is in effect at t.
    let i = log.partition_point(|&(time, _)| time <= t);
    i.checked_sub(1).map(|i| log[i].1)
}

fn main() {
    let n = 1_000_000u64;
    let start = Instant::now();
    let mut log = Vec::new();
    for i in 0..n {
        log.push((i * 10, (i % 7) as i32));
    }
    let vec_build = start.elapsed();
    let start = Instant::now();
    let mut tree = BTreeMap::new();
    for i in 0..n {
        tree.insert(i * 10, (i % 7) as i32);
    }
    let tree_build = start.elapsed();

    // in effect since t=20, and exactly at a change:
    assert_eq!(value_at(&log, 25), Some(2));
    assert_eq!(value_at(&log, 20), Some(2));
    assert_eq!(value_at(&log, 5), Some(0));
    assert_eq!(
        tree.range(..=25).next_back(),
        Some((&20, &2))
    );

    let probes: Vec<u64> =
        (0..n).map(|i| (i * 7919) % (n * 10)).collect();
    let start = Instant::now();
    let a: i64 = probes
        .iter()
        .map(|&t| i64::from(value_at(&log, t).unwrap()))
        .sum();
    let vec_find = start.elapsed();
    let start = Instant::now();
    let b: i64 = probes
        .iter()
        .map(|&t| {
            i64::from(
                *tree.range(..=t).next_back().unwrap().1,
            )
        })
        .sum();
    let tree_find = start.elapsed();
    assert_eq!(a, b);
    println!(
        "build {n}: Vec {vec_build:?} \
         BTreeMap {tree_build:?}"
    );
    println!(
        "{n} finds: Vec {vec_find:?} \
         BTreeMap {tree_find:?}"
    );
}
```

Run it with `cargo run --release`. Across eight runs on one Apple-silicon laptop:

- **Building a million entries**: 1.7–4.1 ms for the `Vec`, 48–108 ms for the `BTreeMap`.
- **A million lookups**: 33–99 ms for the `Vec`, 108–228 ms for the `BTreeMap`.

The spread comes from machine load; the ratios held, about 30× to build and 2–4× to look up. Time release builds only: the same program in a debug build was 5–10 times slower, and not evenly.

The `Vec` wins because appending to sorted data is free, while `BTreeMap::insert` rediscovers an order the file already guarantees. The `Vec`'s 16-byte entries sit side by side, so a binary search touches few cache lines, while the tree pays for node allocations and pointer chasing.

The tree wins when inserts arrive out of order, or when you edit in the middle, and neither happens here. The std docs agree: `std::collections` opens with "you should probably just use `Vec` or `HashMap`".

### `String` keys, `&str` lookups

`HashMap<String, SignalId>::get` takes any `&Q` where `String: Borrow<Q>`, and `String` borrows as `str`. So `map.get("tb.count")` works without building a `String` per lookup: the map owns its keys, and callers lend theirs.

### Keep the invariant where you write

Put the invariant in the one function that appends, and nothing else can break it. `last_mut()` gives a `&mut` to the last element, if there is one; a slice pattern looks at the last two.

```rust
/// Appends (t, v) keeping times strictly increasing
/// and neighbours different.
fn push(log: &mut Vec<(u64, i32)>, t: u64, v: i32) {
    match log.last_mut() {
        // Same time: the later write wins.
        Some(last) if last.0 == t => last.1 = v,
        // Same value: nothing changed.
        Some(last) if last.1 == v => {}
        _ => log.push((t, v)),
    }
    // An overwrite can make the last two equal;
    // then the last one says nothing new.
    if let [.., a, b] = log.as_slice()
        && a.1 == b.1
    {
        log.pop();
    }
}

fn main() {
    let mut log = Vec::new();
    for (t, v) in
        [(0, 1), (5, 1), (10, 2), (10, 1), (12, 3)]
    {
        push(&mut log, t, v);
        println!("after ({t}, {v}): {log:?}");
    }
}
```

```text
after (0, 1): [(0, 1)]
after (5, 1): [(0, 1)]
after (10, 2): [(0, 1), (10, 2)]
after (10, 1): [(0, 1)]
after (12, 3): [(0, 1), (12, 3)]
```

The `if let … && …` is a let chain, stable in edition 2024. Note how `(10, 1)` erased the `(10, 2)` glitch completely: at t=10 nothing visible changed.

## Your task

- **New files**: `src/value.rs` and `src/trace.rs`.
- **`src/lib.rs`**: uncomment `pub mod trace;` and `pub mod value;`.
- **`src/error.rs`**: four new `ErrorKind` variants and `From<ValueError>`. Thanks to `#[non_exhaustive]`, stage 2's checks keep compiling.

```rust
// src/value.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bit { Zero, One, X, Z }

impl Bit {
    /// 0 1 x X z Z
    pub fn from_char(c: char) -> Option<Bit>;
    /// Lowercase.
    pub fn to_char(self) -> char;
    /// Zero or One.
    pub fn is_known(self) -> bool;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bit(Bit),
    /// Most significant bit first.
    Vector(Vec<Bit>),
    Real(f64),
}

// Display + Error
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    Empty,
    BadChar(char),
    BadReal(String),
    TooWide { bits: usize, width: u32 },
}

// impl FromStr for Value (Err = ValueError)
// impl Display for Value
impl Value {
    /// What follows `b`: "10x" -> Vector.
    pub fn from_bits(bits: &str)
        -> Result<Value, ValueError>;
    /// What follows `r`: "0.5" -> Real.
    pub fn from_real(text: &str)
        -> Result<Value, ValueError>;
    pub fn fit(self, width: u32)
        -> Result<Value, ValueError>;
    /// A Bit is a one-element slice; Real is empty.
    pub fn bits(&self) -> &[Bit];
    pub fn to_u64(&self) -> Option<u64>;
}
```

```rust
// src/trace.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash,
         PartialOrd, Ord)]
pub struct SignalId(/* private u32 */);

impl SignalId {
    pub fn index(self) -> usize;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub time: u64,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace { /* private */ }

impl Trace {
    pub fn parse(src: &str) -> Result<Trace, ParseError>;
    pub fn header(&self) -> &Header;
    /// The exact path.
    pub fn signal(&self, path: &str) -> Option<SignalId>;
    /// Distinct id codes.
    pub fn signal_count(&self) -> usize;
    pub fn width(&self, id: SignalId) -> u32;
    pub fn is_real(&self, id: SignalId) -> bool;
    pub fn changes(&self, id: SignalId) -> &[Change];
    /// The last change at or before t.
    pub fn value_at(&self, id: SignalId, t: u64)
        -> Option<&Value>;
    /// The last change strictly before t.
    pub fn value_before(&self, id: SignalId, t: u64)
        -> Option<&Value>;
    /// The last #time, 0 if there was none.
    pub fn end_time(&self) -> u64;
    /// Every var's path, in header order.
    pub fn paths(&self)
        -> impl Iterator<Item = (&str, SignalId)>;
}
```

```rust
// src/error.rs: new ErrorKind variants
BadValue(ValueError),
UnknownId(String),
TimeWentBackwards { from: u64, to: u64 },
TypeMismatch { id: String },
```

Values:

1. **`Value::from_str`**: `""` is `Empty`; `b`/`B` goes to `from_bits(rest)`; `r`/`R` to `from_real(rest)`; one scalar character is a `Bit`. Anything else is `BadChar` of the first character that can't be there: `"2"` gives `'2'`, `"10"` gives `'0'`.
2. **`from_bits` and `from_real`**: `from_bits("")` is `Empty`, and any character other than `01xXzZ` is `BadChar` (the first one). `from_real` uses `str::parse::<f64>`, else `BadReal(text)`.
3. **`fit(width)`**: a `Real` comes back as it is. More bits than `width` is `TooWide { bits, width }`. Fewer are extended on the left: with x if the leftmost given bit is x, with z if it is z, with 0 otherwise. Width 1 gives `Value::Bit`, any other width a `Vector` of exactly `width` bits.
4. **`to_u64`**: `Some` when every bit is 0 or 1 and the value fits (any bits above 64 are 0), `None` otherwise and for reals.
5. **`Display`**: a `Bit` as its character. A `Vector` of only 0/1 as `{width}'h{hex}`, with ⌈width/4⌉ lowercase digits (`8'h0a`, `9'h1ff`). A `Vector` with any x/z as `{width}'b{bits}` (`4'b1x0z`). A `Real` with Rust's `{}` (`0.5`).
6. **`ValueError` messages**: `empty value`, ``2` is not 0, 1, x or z``, ``abc` is not a real number``, `5 bits don't fit in 4`.

The trace:

7. **Signals**: one per distinct id code, numbered in the order of each code's first `$var`; aliased paths share it. Width and realness come from that first `$var`.
8. **Time**: the body is the same lexer, continued after `parse_header`. Before any `#`, time is 0. A `Time` smaller than the current one is `TimeWentBackwards { from, to }`; an equal one is fine.
9. **Markers**: `$dumpvars`, `$dumpall`, `$dumpon`, `$dumpoff`, `$end`, `$comment`, `$date`, `$version` and `Text` change nothing; the values inside dump blocks are ordinary changes. An unknown keyword is skipped up to its `$end`. Any other token is `Unexpected { found, expected: "a value change or #time" }`.
10. **A change**: an undeclared id is `UnknownId(id)`. A `Real` for a non-real var, or bits for a real one, is `TypeMismatch { id }`. A bad character or too many bits is `BadValue(…)`. Then the value is `fit` to the signal's width.
11. **The invariant**: each signal's list has strictly increasing times and no two equal neighbours.
12. **Truncated input**: the input may end anywhere a token ends, even inside an open `$comment` or `$dumpvars` (a killed simulation leaves such files).
13. **Errors**: each carries the line of the offending token. The new messages are `bad value` (its `source()` is the `ValueError`), ``unknown id code `?` ``, `time goes backwards from #5 to #3` and ``wrong kind of value for `!` ``.

An example, from the two fixtures (both from `tests/data/counter.v`, timescale `1ps`):

- **`signal_count()`, `end_time()`**: Icarus 10 and 112000; Verilator 9 and 112000.
- **`tb.count`, `value_at` 0, 4999, 5000, 25000**: Icarus `8'bxxxxxxxx`, `8'bxxxxxxxx`, `8'h00`, `8'h01`. Verilator `8'h00`, `8'h00`, `8'h00`, `8'h01`.
- **`tb.count`, `value_before` 0 and 25000**: `None` and `8'h00` in both.
- **`tb.zbus`, `value_at` 0, 22000, 62000**: Icarus `4'bzzzz`, `4'ha`, `4'bzzzz`. Verilator `4'h0`, `4'ha`, `4'h0`.
- **`tb.r` (a real), `value_at` 0 and 62000**: `0.5` and `1.25` in both.
- **`tb.clk` and `tb.dut.clk`**: the same `SignalId` in both.

## What the checks test

`tests/stage3_values.rs`. The checks of stages 1 and 2 run too.

- **value_from_str**: the forms and errors of rules 1 and 2, including `"B1x"`, `"r-2e3"`, `"10"` and `"b"`. A failure usually means upper case is rejected, or an empty vector is accepted.
- **fit_extension**: `b1` to 4 is `4'h1`, `bx` is `4'bxxxx`, `bz0` is `4'bzzz0`, `b10` is `4'h2`, `1` is `4'h1`; `b1` to 1 is `Bit(One)`; `b1x` to 1 is `TooWide`. A failure usually means x was extended with 0.
- **value_display**: `8'h0a`, `9'h1ff`, `3'h5`, `4'bxz10`, `x` and `0.5`. A failure usually means the hex digit count is wrong for widths that aren't a multiple of 4.
- **to_u64**: 0/1 vectors, a 128-bit vector with high zeros, and `None` for x/z and reals. A failure usually means an overflow on wide vectors.
- **icarus_trace**: the example above for Icarus, plus every change of `tb.clk` and `tb.cycles`, and `paths()` in header order. A failure usually means `value_at` and `value_before` are swapped at a change time.
- **verilator_trace**: the example above for Verilator, where `tb.count` and `tb.dut.count` are one signal. A failure usually means aliases were given separate signals.
- **four_vs_two_state**: `clk`, `en`, `rst_n`, `wrap` and `cycles` have identical change lists in both dumps; `count` and `nib` match from their first increment (25000) on; `zbus` differs exactly where Icarus has z.
- **invariant**: every signal of both fixtures and of a generated dump has strictly increasing times and no equal neighbours. A failure usually means appending without checking `last`.
- **glitches_and_repeats**: same-time rewrites such as `#10 0! b1 $ #10 1!`, repeated values, `$dumpoff`/`$dumpon` blocks, a body comment holding `#7`, changes before the first `#`, and a skipped `$attrbegin … $end`. A failure usually means a rewrite was dropped too early.
- **body_errors**: eight bad bodies with exact `to_string()`: time going backwards, `2!`, the unknown id `?`, 5 bits into 4, a real for a wire, `$scope` in the body, `b012`, and a final `b1` without an id. A failure usually means the wrong line, or a panic.
- **truncated**: a body that ends inside `$comment`, or inside `$dumpvars`, parses. A failure usually means a closing `$end` is demanded.

## Run it by hand

```sh
cargo test --test stage3_values
cargo test --release --test stage3_values
```

The second line runs the same checks optimized: compare the times.

An `examples/at.rs` prints one value:

```rust
use waves::trace::Trace;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, file, path, time] = &args[..] else {
        panic!("usage: at FILE PATH TICKS");
    };
    let src = std::fs::read_to_string(file).unwrap();
    let trace = Trace::parse(&src).unwrap();
    let id = trace.signal(path).expect("no such path");
    let t: u64 = time.parse().unwrap();
    println!("{:?}", trace.value_at(id, t));
}
```

Compare it with Surfer's cursor at the same time (add `tb.count` in the viewer):

```sh
cargo run -q --example at -- \
  tests/data/icarus_counter.vcd tb.count 25000
surfer tests/data/icarus_counter.vcd
```

Run the `Vec`/`BTreeMap` example above with and without `--release`, too.

## When it goes wrong

- **E0277, "`f64: Eq` is not satisfied"**: `Value` can't derive `Eq` or `Hash`. Derive `PartialEq` only.
- **E0382, "use of moved value", after `fit`**: `fit` takes `self`. Keep the result, not the original: `let v = v.fit(w)?;`. Cloning first works, but copies the bits for nothing.
- **E0502 in the body loop**: you hold `&mut self.signals[i]` while calling another `&mut self` method. Read what you need (width, realness) first, or pass the signal's `Vec` directly.
- **Off by one at a change time**: `value_at(id, 25000)` includes a change at 25000 and `value_before` doesn't: `partition_point(|c| c.time <= t)` vs `< t`.
- **`8'h0` instead of `8'h00`**: pad to ⌈width/4⌉ digits.
- **Finding the token that broke it**: set `<leader>db` on the `TimeWentBackwards` return and debug `body_errors` with `<leader>dn`. `K` on `partition_point` shows its exact contract.

## Go deeper

Docs, under the rustup doc root (`learn docs rust`):

```text
std/primitive.slice.html
  partition_point, binary_search_by
std/collections/index.html
  sections "When Should You Use Which
  Collection?" and "Performance"
std/collections/struct.BTreeMap.html (range)
std/borrow/trait.Borrow.html
std/cmp/trait.Eq.html
rust-by-example/conversion/string.html
book/ch08-01-vectors.html
```

Real code. `partition_point` is a binary search with a predicate, in:

```text
$(rustc --print sysroot)/lib/rustlib/src/rust/
  library/core/src/slice/mod.rs
```

Once `learn/fetch.sh` fetches them (see PLAN.md): rust-vcd's four-valued `Value` (`V0`, `V1`, `X`, `Z`), and wellen's `expand_special_vector_cases`, which implements the same left-extension rule:

```text
rust-vcd/src/value.rs
wellen/wellen/src/vcd.rs
```

Stretch goals, not checked:

1. Store each signal's times in one `Vec<u64>` and its values in another ("struct of arrays"), and time `value_at` against `Vec<Change>`.
2. Pack vectors of up to 64 bits as two `u64`s, using VPI's aval/bval encoding (0 is 00, 1 is 10, z is 01, x is 11), and measure the memory on a big dump from stage 6.
3. Add `bits_at(id, t, msb, lsb)` for a bit-select such as `count[3:0]`.
