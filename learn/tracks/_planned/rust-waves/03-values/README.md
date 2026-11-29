# Stage 3 · Values: four-state signals and "what was it at time t?"

At the end of this stage `Trace::parse(&text)` loads a whole dump: every value change is
normalized to its signal's width, each signal keeps a sorted change list, and
`trace.value_at(id, t)` answers in O(log n).

## Where this shows up for real

"What was `count` at 25 ns?" is the question a waveform viewer asks for every pixel column as you
scroll, and the one every waveform-checking script asks at each clock edge. VCD carries SV's
four-state `logic`: each bit is 0, 1, x or z. To save space, the writer drops leading bits: the
Icarus fixture starts the 8-bit `count` as `bx $` and the 32-bit `cycles` as `b0 (`. IEEE 1364
§18 says how to put them back: extend on the left with 0 if the leftmost written bit is 0 or 1,
with x if it is x, with z if it is z. Get that wrong and every multi-bit comparison in stage 4 is
wrong. The fixtures also show the difference between 2-state and 4-state simulation. In Icarus,
`count` is x until the first clock edge and `zbus` is z while not driven. In Verilator, which is
2-state, both start as 0.

Two more facts of real dumps shape the storage. Writers repeat values that didn't change
(`$dumpall`, `$dumpon`, checkpoints), and some record several values for one signal at one
timestamp (delta-cycle glitches). A query tool wants one value per timestamp and only real
changes, so each signal's list keeps an invariant: times strictly increase, and neighbours differ.
The file arrives in time order, so the list is built by appending, and a sorted `Vec` with binary
search beats a `BTreeMap` on every count that matters here (measured below). Rust makes the
trade-offs visible in the types: `f64` takes `Eq` and `Hash` away from `Value`, `fit(self)` consumes
a value instead of copying it, and a `SignalId` newtype can't be mixed up with an index into
something else.

## What you'll learn

- **Domain enums**: `Bit` is `Copy` and `Eq`; `Value` holds an `f64`, so it can only be
  `PartialEq`. Derives follow the fields.
- **`FromStr` with `collect::<Result<Vec<_>, _>>()`**: parse every character, stop at the first bad
  one, with no explicit loop.
- **Consuming transformations**: `fit(self, width) -> Result<Value, _>` reuses the `Vec` it was
  given; no clone.
- **Sorted `Vec` + `partition_point` vs `BTreeMap::range`**, measured with `std::time::Instant`.
- **`HashMap<String, SignalId>` looked up with a `&str`**, through `Borrow`.
- **Invariants at the write site**, with `last_mut()` and slice patterns.

## Concepts, worked through

### Domain enums, `FromStr`, and collecting `Result`s

An iterator of `Result<T, E>` collects into `Result<Vec<T>, E>`: the first `Err` stops the
iteration and becomes the result, which is exactly "parse each character". `ok_or` turns the
`Option` from a lookup into a `Result` with the error you choose.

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
        // An iterator of Results collects into a Result: the first Err stops the loop.
        let bases = s
            .chars()
            .map(|c| Base::from_char(c).ok_or(StrandError::BadBase(c)))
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

```
Ok(Strand([G, A, T, T, A, C, A]))
Err(BadBase('X'))
Err(Empty)
```

`Base` derives `Copy` because it is a plain tag: copying it is as cheap as copying a byte. Add a
`Reading::Celsius(f64)` variant to an enum and `#[derive(Eq)]` fails with E0277: `f64: Eq` is not
satisfied, because `NaN != NaN` breaks the "equal to itself" rule `Eq` promises. `Hash` goes with
it. That is why `Value` (which has `Real(f64)`) is `PartialEq` only, while `Bit` is `Eq + Hash`.

### Time-series lookup: a sorted `Vec` or a `BTreeMap`?

Both answer "the entry in effect at t". On a sorted slice, `partition_point(|e| e.time <= t)` is
the index of the first entry after t, so the one before it is the answer. On a `BTreeMap`,
`range(..=t).next_back()` does the same. The question is which to store.

```rust
use std::collections::BTreeMap;
use std::time::Instant;

/// A setpoint log: (time, value) pairs, appended in time order.
fn value_at(log: &[(u64, i32)], t: u64) -> Option<i32> {
    // Index of the first entry *after* t: the one before it is in effect at t.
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

    assert_eq!(value_at(&log, 25), Some(2)); // in effect since t=20
    assert_eq!(value_at(&log, 20), Some(2)); // exactly at a change
    assert_eq!(value_at(&log, 5), Some(0));
    assert_eq!(tree.range(..=25).next_back(), Some((&20, &2)));

    let probes: Vec<u64> = (0..n).map(|i| (i * 7919) % (n * 10)).collect();
    let start = Instant::now();
    let a: i64 = probes.iter().map(|&t| i64::from(value_at(&log, t).unwrap())).sum();
    let vec_find = start.elapsed();
    let start = Instant::now();
    let b: i64 = probes.iter().map(|&t| i64::from(*tree.range(..=t).next_back().unwrap().1)).sum();
    let tree_find = start.elapsed();
    assert_eq!(a, b);
    println!("build {n}:  Vec {vec_build:?}  BTreeMap {tree_build:?}");
    println!("{n} finds: Vec {vec_find:?}  BTreeMap {tree_find:?}");
}
```

With `cargo run --release` on an Apple-silicon laptop, three runs gave: building, about 2 ms for
the `Vec` and 60–73 ms for the `BTreeMap`; a million lookups, 33–42 ms and 108–172 ms. (Time release
builds only: the same program in a debug build was 5–10 times slower, and not evenly.) The `Vec` wins
because appending to sorted data is free, and `BTreeMap::insert` re-discovers an order the file
already guarantees. Its 16-byte entries sit side by side, so a binary search touches few cache
lines. The tree pays for node allocations and pointer chasing. It wins when inserts arrive out of
order, or when you edit in the middle, and neither happens here. The std docs agree:
`std::collections` says "you should probably just use `Vec` or `HashMap`".

### Keys: `String` in the map, `&str` in the lookup

`HashMap<String, SignalId>::get` takes any `&Q` where `String: Borrow<Q>`, and `String` borrows as
`str`, so `map.get("tb.count")` works without building a `String` per lookup. The map owns its
keys, and callers lend theirs.

### Keeping the invariant where you write

Put the invariant in the one function that appends, and nothing else can break it. `last_mut()`
gives `&mut` to the last element if there is one; a slice pattern looks at the last two:

```rust
/// Appends (t, v) so that times strictly increase and neighbours always differ.
fn push(log: &mut Vec<(u64, i32)>, t: u64, v: i32) {
    match log.last_mut() {
        Some(last) if last.0 == t => last.1 = v, // same time: the later write wins
        Some(last) if last.1 == v => {}          // same value: nothing changed
        _ => log.push((t, v)),
    }
    // An overwrite can make the last two equal; then the last one says nothing new.
    if let [.., a, b] = log.as_slice()
        && a.1 == b.1
    {
        log.pop();
    }
}

fn main() {
    let mut log = Vec::new();
    for (t, v) in [(0, 1), (5, 1), (10, 2), (10, 1), (12, 3)] {
        push(&mut log, t, v);
        println!("after ({t}, {v}): {log:?}");
    }
}
```

```
after (0, 1): [(0, 1)]
after (5, 1): [(0, 1)]
after (10, 2): [(0, 1), (10, 2)]
after (10, 1): [(0, 1)]
after (12, 3): [(0, 1), (12, 3)]
```

The `if let … && …` is a let chain (stable in edition 2024). Note how `(10, 1)` erased the
`(10, 2)` glitch completely: at t=10 nothing visible changed.

## Your task

New `src/value.rs` and `src/trace.rs`; `pub mod value; pub mod trace;` in `src/lib.rs`; four new
`ErrorKind` variants and `From<ValueError>` in `src/error.rs`. Thanks to `#[non_exhaustive]`, stage
2's checks keep compiling.

```rust
// src/value.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bit { Zero, One, X, Z }
impl Bit {
    pub fn from_char(c: char) -> Option<Bit>; // 0 1 x X z Z
    pub fn to_char(self) -> char;             // lowercase
    pub fn is_known(self) -> bool;            // Zero or One
}
#[derive(Debug, Clone, PartialEq)]
pub enum Value { Bit(Bit), Vector(Vec<Bit>) /* most significant first */, Real(f64) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError { Empty, BadChar(char), BadReal(String), TooWide { bits: usize, width: u32 } }
// impl Display + Error for ValueError; impl FromStr (Err = ValueError) + Display for Value
impl Value {
    pub fn from_bits(bits: &str) -> Result<Value, ValueError>;  // what follows `b`: "10x" -> Vector
    pub fn from_real(text: &str) -> Result<Value, ValueError>;  // what follows `r`: "0.5" -> Real
    pub fn fit(self, width: u32) -> Result<Value, ValueError>;
    pub fn bits(&self) -> &[Bit];       // a Bit is a one-element slice; Real: empty
    pub fn to_u64(&self) -> Option<u64>;
}

// src/trace.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SignalId(/* private u32 */);
impl SignalId { pub fn index(self) -> usize }
#[derive(Debug, Clone, PartialEq)]
pub struct Change { pub time: u64, pub value: Value }
#[derive(Debug, Clone, PartialEq)]
pub struct Trace { /* private */ }
impl Trace {
    pub fn parse(src: &str) -> Result<Trace, ParseError>;
    pub fn header(&self) -> &Header;
    pub fn signal(&self, path: &str) -> Option<SignalId>;   // exact path
    pub fn signal_count(&self) -> usize;                     // distinct id codes
    pub fn width(&self, id: SignalId) -> u32;
    pub fn is_real(&self, id: SignalId) -> bool;
    pub fn changes(&self, id: SignalId) -> &[Change];
    pub fn value_at(&self, id: SignalId, t: u64) -> Option<&Value>;     // last change at or before t
    pub fn value_before(&self, id: SignalId, t: u64) -> Option<&Value>; // last change before t
    pub fn end_time(&self) -> u64;                           // the last #time, 0 if none
    pub fn paths(&self) -> impl Iterator<Item = (&str, SignalId)>; // every var, header order
}

// src/error.rs: new ErrorKind variants
    BadValue(ValueError), UnknownId(String), TimeWentBackwards { from: u64, to: u64 },
    TypeMismatch { id: String },
```

Values:

1. `from_str`: `""` is `Empty`; `b`/`B` → `from_bits(rest)`; `r`/`R` → `from_real(rest)`; one
   scalar character → `Bit`. Otherwise `BadChar` of the first character that can't be there
   (`"2"` → `'2'`, `"10"` → `'0'`).
2. `from_bits`: `""` → `Empty`; any character other than `01xXzZ` → `BadChar(c)` (the first one).
   `from_real`: `str::parse::<f64>`, else `BadReal(text)`.
3. `fit(width)`: a `Real` is returned as is. More bits than `width` → `TooWide { bits, width }`.
   Fewer: extend on the left with x if the leftmost given bit is x, z if z, 0 otherwise. Width 1
   gives `Value::Bit`, any other width a `Vector` of exactly `width` bits.
4. `to_u64`: `Some` when every bit is 0 or 1 and the value fits (bits above 64 are 0); else `None`.
5. `Display`: a `Bit` as its character; a `Vector` with only 0/1 as `{width}'h{hex}` with
   ⌈width/4⌉ lowercase digits (`8'h0a`, `9'h1ff`); with any x/z as `{width}'b{bits}` (`4'b1x0z`);
   a `Real` with Rust's `{}` (`0.5`). `ValueError`: `empty value`, ``2` is not 0, 1, x or z``,
   ``abc` is not a real number``, `5 bits don't fit in 4`.

The trace:

6. One signal per distinct id code, numbered in order of first `$var`; aliased paths share it.
   Width and realness come from the first `$var` with that code.
7. The body is the same lexer, continued after `parse_header`. Before any `#`, time is 0. A `Time`
   smaller than the current time → `TimeWentBackwards { from, to }`; equal is fine. `$dumpvars`,
   `$dumpall`, `$dumpon`, `$dumpoff`, `$end`, `$comment`/`$date`/`$version` and `Text` change
   nothing (values inside dump blocks are ordinary changes). An unknown keyword is skipped to its
   `$end`. Any other token → `Unexpected { found, expected: "a value change or #time" }`.
8. A change: an undeclared id → `UnknownId(id)`; a `Real` for a non-real var, or bits for a real
   one → `TypeMismatch { id }`; a bad character or too many bits → `BadValue(…)`. Then `fit(width)`.
9. Each signal's list keeps the invariant above: times strictly increase and neighbours differ.
10. The input may end anywhere a token ends, even inside an open `$comment` or `$dumpvars` (a
    killed simulation leaves such files).
11. Errors carry the line of the offending token. New messages: `bad value` (its `source()` is the
    `ValueError`), ``unknown id code `?` ``, `time goes backwards from #5 to #3`,
    ``wrong kind of value for `!` ``.

Example, the two fixtures from `tests/data/counter.v` (`time_ps`: the timescale is `1ps`):

| query | Icarus | Verilator |
|---|---|---|
| `signal_count()`, `end_time()` | 10, 112000 | 9, 112000 |
| `tb.count`: `value_at` 0 / 4999 / 5000 / 25000 | `8'bxxxxxxxx` / `8'bxxxxxxxx` / `8'h00` / `8'h01` | `8'h00` / `8'h00` / `8'h00` / `8'h01` |
| `tb.count`: `value_before` 0 / 25000 | `None` / `8'h00` | `None` / `8'h00` |
| `tb.zbus`: `value_at` 0 / 22000 / 62000 | `4'bzzzz` / `4'ha` / `4'bzzzz` | `4'h0` / `4'ha` / `4'h0` |
| `tb.r` (real): `value_at` 0 / 62000 | `0.5` / `1.25` | `0.5` / `1.25` |
| `tb.clk` and `tb.dut.clk` | the same `SignalId` | the same `SignalId` |

## What the checks test

`tests/stage3_values.rs`; stages 1 and 2 run too.

| check | what it verifies | a failure usually means |
|---|---|---|
| `value_from_str` | the forms and errors in rule 1–2, including `"B1x"`, `"r-2e3"`, `"10"`, `"b"` | upper case, or an empty vector accepted |
| `fit_extension` | `b1`→`4'h1`, `bx`→`4'bxxxx`, `bz0`→`4'bzzz0`, `b10`→`4'h2`, `1`→`4'h1`, `b1`@1 → `Bit(One)`, `b1x`@1 → `TooWide` | extending x with 0 |
| `value_display` | `8'h0a`, `9'h1ff`, `3'h5`, `4'bxz10`, `x`, `0.5` | hex digit count for widths not a multiple of 4 |
| `to_u64` | 0/1 vectors, a 128-bit vector with high zeros, x/z and reals give `None` | overflow on wide vectors |
| `icarus_trace` / `verilator_trace` | the example table, plus every change of `tb.clk` and `tb.cycles` | `value_at` vs `value_before` at a change |
| `four_vs_two_state` | `clk`, `en`, `rst_n`, `wrap`, `cycles` have identical change lists in both dumps; `count` and `nib` from 5000 on; `zbus` differs exactly where Icarus has z | — |
| `invariant` | for every signal of both fixtures and a generated dump: strictly increasing times, no equal neighbours | appending without checking `last` |
| `glitches_and_repeats` | `#10 0! b1 $ #10 1!`-style same-time rewrites, repeated values, `$dumpoff`/`$dumpon` blocks, a body comment holding `#7` | dropping a rewrite too early |
| `body_errors` | eight bad bodies, exact `to_string()`: backwards time, `2!`, unknown id `?`, 5 bits into 4, a real for a wire, `$scope` in the body, `b012`, a final `b1` without id | the wrong line, or a panic |
| `truncated` | a body ending inside `$comment` or inside `$dumpvars` parses | demanding a closing `$end` |

## Run it by hand

```sh
cargo test --test stage3_values
cargo test --release --test stage3_values   # the same checks, optimized: compare the time
```

Write `examples/at.rs` taking a file, a path and a time, and print `trace.value_at(...)`; compare
with Surfer's cursor at the same time (`surfer tests/data/icarus_counter.vcd`, then add
`tb.count`). Run the `Vec`/`BTreeMap` example above with and without `--release`.

## When it goes wrong

- **E0277 "`f64: Eq` is not satisfied".** `Value` can't derive `Eq` or `Hash`; derive `PartialEq`.
- **E0382 "use of moved value" after `fit`.** `fit` takes `self`: keep the result, not the
  original (`let v = v.fit(w)?;`). Cloning first works but copies the bits for nothing.
- **E0502 in the builder.** You hold `&mut self.signals[i]` while calling another `&mut self`
  method. Take what you need (width, realness) first, or pass the signal's `Vec` directly.
- **Off by one at a change time.** `value_at(id, 25000)` includes a change at 25000;
  `value_before` doesn't. `partition_point(|c| c.time <= t)` vs `< t`.
- **`8'h0` instead of `8'h00`.** Pad to ⌈width/4⌉ digits.
- `<leader>db` on the `TimeWentBackwards` return plus `<leader>dn` on `body_errors` shows the
  token that triggered it; `K` on `partition_point` shows its exact contract.

## Go deeper

- Docs: `std/primitive.slice.html` (`partition_point`, `binary_search_by`),
  `std/collections/index.html` ("When Should You Use Which Collection?", "Performance"),
  `std/collections/struct.BTreeMap.html` (`range`), `std/borrow/trait.Borrow.html`,
  `std/cmp/trait.Eq.html`, `rust-by-example/conversion/string.html` (FromStr),
  `book/ch08-01-vectors.html`.
- Code: `partition_point` in `library/core/src/slice/mod.rs` under
  `$(rustc --print sysroot)/lib/rustlib/src/rust/`: it is a binary search with a predicate.
  rust-vcd's `src/value.rs` (`Value::{V0, V1, X, Z}`) and wellen's `expand_special_vector_cases` in
  `vcd.rs` implement the same left-extension rule.
- Stretch goals (not checked):
  1. Store each signal's times in one `Vec<u64>` and values in another ("struct of arrays"), and
     time `value_at` against the `Vec<Change>` version.
  2. Pack vectors of up to 64 bits as two `u64`s, VPI's aval/bval encoding (0 = 00, 1 = 10,
     z = 01, x = 11), and measure the memory on a big dump (stage 6).
  3. `bits_at(id, t, msb, lsb)` for a bit-select such as `count[3:0]`.
