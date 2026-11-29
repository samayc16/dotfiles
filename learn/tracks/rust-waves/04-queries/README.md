# Stage 4 · A query language, run lazily

At the end of this stage `"count rise(clk) where valid & ready".parse::<Query>()?.run(&trace)?` answers questions about a dump, with SystemVerilog's four-state rules and sampling. And `first` stops reading at the first match.

## Where this shows up for real

Most questions asked of a dump during debug or regression triage have the same shape. How many handshakes were there (`count rise(clk) where valid & ready`)? When did the error flag first go high (`first rise(err)`)? Was `ready` ever low while `valid` was high?

Written as one-off scripts, these get the details wrong. The details are where SystemVerilog already has answers you know:

- **Four-state logic**: `0 & x` is 0 and `1 | x` is 1, and a condition counts only when it is 1, as in an `if`. `==` follows IEEE 1800 §11.4.5: a definite mismatch is 0 even next to x bits; otherwise any x or z makes the result x.
- **Edges**: `rise` and `fall` follow the posedge/negedge table of §9.4.2. 0→1, 0→x/z and x/z→1 are rises, and only the LSB of a vector counts. Before its first value a signal is x, so on the fixtures `count fall(clk)` is 12, not 11: at #0 the clock goes from x to 0.
- **Sampling**: `where` reads every signal just *before* the event time, like SVA's sampled values in the Preponed region. A signal that changes on the same edge reads as the flop saw it, with its old value, so `count rise(clk) where clk` is 0.

The same query can give different answers on different simulators. `count rise(clk) where zbus != 0xa` is 0 on the Icarus dump (zbus is z when not driven, so `!=` is x) and 4 on the Verilator dump (2-state: zbus is 0).

The Rust design follows from scale. A dump can hold 10⁸ clock edges, so the query is compiled once into closures, with every signal name already resolved. Evaluating an event never matches on the syntax tree again.

The events are a lazy iterator pipeline: change list, then edge filter, then condition filter, with the window cut out by binary search. `count`, `first` and `last` are just consumers. `first` on a gigabyte dump stops at the first match, and `last` walks from the end.

## What you'll learn

- **A recursive enum with `Box`** for the syntax tree, and a `Display` that prints the fewest parentheses, so printing and parsing round-trip.
- **Recursive descent parsing**: one function per precedence level, with error positions.
- **Operator overloading**: `impl BitAnd, BitOr, Not for Bit` makes `a & b` four-state.
- **Closures as compiled code**: `Box<dyn Fn(u64) -> Bit + 't>`, built once and called per event.
- **Lazy iterators returned as `impl Trait`**: why two closures are two types, edition 2024's capture rules and `use<'t>`, and `DoubleEndedIterator` for `last`.
- **Binary search for a window**, instead of scanning up to it.

## Concepts, worked through

### A syntax tree, parser and printer

A recursive type needs indirection. `Add(Expr, Expr)` would have infinite size; `Add(Box<Expr>, Box<Expr>)` is two pointers.

The parser is recursive descent, with one function per precedence level, lowest first: `sum` calls `product`, `product` calls `atom`, and `atom` calls `sum` again for parentheses. Looping (`while eat('+')`) and folding into `left` makes the operators left-associative.

Each function takes `s: &mut &str`, a mutable reference to a slice, and moves the slice forward as it eats. That is how many Rust parsers thread their position.

`Display` adds parentheses only where a child binds less tightly than its parent, so `parse(e.to_string()) == e`.

`compile` walks the tree once and returns one closure. Each arm builds its children's closures and moves them into a new one (`move |x| a(x) + b(x)`). Different arms create different closure types, so they are boxed into the one type `Box<dyn Fn(i64) -> i64>`.

Calling the result never looks at the tree again: the matching happened once, in `compile`.

```rust
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i64),
    X,
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
}

// One function per precedence level, each eating
// from the front of `s`:
//   sum     := product ("+" product)*
//   product := atom ("*" atom)*
//   atom    := number | x | "(" sum ")"
fn eat(s: &mut &str, c: char) -> bool {
    *s = s.trim_start();
    let Some(rest) = s.strip_prefix(c) else {
        return false;
    };
    *s = rest;
    true
}

fn sum(s: &mut &str) -> Result<Expr, String> {
    let mut left = product(s)?;
    while eat(s, '+') {
        left = Expr::Add(
            Box::new(left),
            Box::new(product(s)?),
        );
    }
    Ok(left)
}

fn product(s: &mut &str) -> Result<Expr, String> {
    let mut left = atom(s)?;
    while eat(s, '*') {
        left =
            Expr::Mul(Box::new(left), Box::new(atom(s)?));
    }
    Ok(left)
}

fn atom(s: &mut &str) -> Result<Expr, String> {
    if eat(s, '(') {
        let inner = sum(s)?;
        return if eat(s, ')') {
            Ok(inner)
        } else {
            Err(format!("expected `)` at `{s}`"))
        };
    }
    if eat(s, 'x') {
        return Ok(Expr::X);
    }
    let end = s
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(s.len());
    let n = s[..end].parse().map_err(|_| {
        format!("expected a number at `{s}`")
    })?;
    *s = &s[end..];
    Ok(Expr::Num(n))
}

fn parse(mut s: &str) -> Result<Expr, String> {
    let e = sum(&mut s)?;
    if s.trim().is_empty() {
        Ok(e)
    } else {
        Err(format!("unexpected `{}`", s.trim()))
    }
}

impl fmt::Display for Expr {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            Expr::Num(n) => write!(f, "{n}"),
            Expr::X => write!(f, "x"),
            Expr::Add(a, b) => write!(f, "{a} + {b}"),
            Expr::Mul(a, b) => {
                // A sum under a product needs parentheses
                // to keep its meaning.
                let wrap = |e: &Expr| match e {
                    Expr::Add(..) => format!("({e})"),
                    _ => e.to_string(),
                };
                write!(f, "{} * {}", wrap(a), wrap(b))
            }
        }
    }
}

/// Walks the tree once and returns one closure;
/// calling it never looks at the tree again.
fn compile(e: &Expr) -> Box<dyn Fn(i64) -> i64> {
    match e {
        &Expr::Num(n) => Box::new(move |_| n),
        Expr::X => Box::new(|x| x),
        Expr::Add(a, b) => {
            let (a, b) = (compile(a), compile(b));
            Box::new(move |x| a(x) + b(x))
        }
        Expr::Mul(a, b) => {
            let (a, b) = (compile(a), compile(b));
            Box::new(move |x| a(x) * b(x))
        }
    }
}

fn main() {
    let e = parse("2 * (x + 1) + x*x").unwrap();
    println!("{e:?}");
    println!("{e}");
    assert_eq!(parse(&e.to_string()), Ok(e.clone()));
    let f = compile(&e);
    println!("{:?}", (0..4).map(&f).collect::<Vec<_>>());
    println!(
        "{:?}  {:?}",
        parse("2 * (x + 1"),
        parse("2 x")
    );
}
```

```text
Add(Mul(Num(2), Add(X, Num(1))), Mul(X, X))
2 * (x + 1) + x * x
[2, 5, 10, 17]
Err("expected `)` at ``")  Err("unexpected `x`")
```

### Operators for your own types

`a & b` is `BitAnd::bitand(a, b)` and `!a` is `Not::not(a)`. Implement the traits from `std::ops` and your type gets the operators. Here is Kleene's three-valued logic, a close cousin of four-state:

```rust
use std::ops::{BitAnd, BitOr, Not};

/// Kleene's three-valued logic: `Maybe` is either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tri {
    No,
    Yes,
    Maybe,
}

impl BitAnd for Tri {
    type Output = Tri;
    fn bitand(self, rhs: Tri) -> Tri {
        match (self, rhs) {
            // A definite No decides it.
            (Tri::No, _) | (_, Tri::No) => Tri::No,
            (Tri::Yes, Tri::Yes) => Tri::Yes,
            _ => Tri::Maybe,
        }
    }
}

impl BitOr for Tri {
    type Output = Tri;
    fn bitor(self, rhs: Tri) -> Tri {
        !(!self & !rhs) // De Morgan
    }
}

impl Not for Tri {
    type Output = Tri;
    fn not(self) -> Tri {
        match self {
            Tri::No => Tri::Yes,
            Tri::Yes => Tri::No,
            Tri::Maybe => Tri::Maybe,
        }
    }
}

fn main() {
    use Tri::*;
    println!(
        "{:?} {:?} {:?}",
        No & Maybe,
        Yes & Maybe,
        Yes | Maybe
    ); // a decided operand wins
    println!("{:?} {:?}", !Maybe, Maybe | No);
}
```

```text
No Maybe Yes
Maybe Maybe
```

`Bit` is the same with two unknowns: z behaves like x in logic, and the result is never z.

### Lazy event streams

An iterator chain does nothing until something pulls on it. `next()` pulls one item, so `first` stops early; `count()` pulls everything.

`windows(2)` pairs each sample with the one before it. `next_back()` pulls from the end without walking the front, because `windows`, `filter` and `map` are all `DoubleEndedIterator`.

A window is cut out of the slice with two binary searches. It keeps one extra sample on the left, so the first crossing inside the window still has its "before".

```rust
/// A level: (time, value), strictly increasing time.
type Samples = [(u64, i32)];

#[derive(Clone, Copy)]
enum Dir {
    Up,
    Down,
}

/// When the level crosses `limit`, lazily: nothing
/// runs until someone pulls.
fn crossings(
    s: &Samples,
    limit: i32,
    dir: Dir,
) -> impl DoubleEndedIterator<Item = u64> {
    // One closure that branches inside, so both
    // directions give the same iterator type.
    let crosses = move |p: i32, v: i32| match dir {
        Dir::Up => p < limit && v >= limit,
        Dir::Down => p >= limit && v < limit,
    };
    s.windows(2)
        .filter(move |w| crosses(w[0].1, w[1].1))
        .map(|w| w[1].0)
}

/// The part of `s` a window [start, end) needs,
/// by binary search instead of a scan.
fn window(s: &Samples, start: u64, end: u64) -> &Samples {
    let lo = s
        .partition_point(|&(t, _)| t < start)
        .saturating_sub(1); // one sample before
    let hi = s.partition_point(|&(t, _)| t < end).max(lo);
    &s[lo..hi]
}

fn main() {
    let level = [
        (0, 1),
        (10, 5),
        (20, 2),
        (30, 7),
        (40, 9),
        (50, 0),
        (60, 8),
    ];
    println!(
        "up:    {:?}",
        crossings(&level, 5, Dir::Up).collect::<Vec<_>>()
    );
    println!(
        "down:  {:?}",
        crossings(&level, 5, Dir::Down).collect::<Vec<_>>()
    );
    println!(
        "first: {:?}",
        crossings(&level, 5, Dir::Up).next()
    ); // stops at the first match
    println!(
        "last:  {:?}",
        crossings(&level, 5, Dir::Up).next_back()
    ); // walks from the end
    println!(
        "count: {}",
        crossings(&level, 5, Dir::Up).count()
    );
    let w = window(&level, 25, 60);
    println!(
        "up in [25, 60): {:?}",
        crossings(w, 5, Dir::Up).collect::<Vec<_>>()
    );
}
```

```text
up:    [10, 30, 60]
down:  [20, 50]
first: Some(10)
last:  Some(60)
count: 3
up in [25, 60): [30]
```

Note the one closure that branches *inside* (`crosses`). Matching outside instead, with one adapter chain per arm, fails with E0308: "`match` arms have incompatible types", with the note "no two closures, even if identical, have the same type".

`impl Iterator` names *one* concrete type. Either keep one type (one closure that branches, as above), or box the arms into `Box<dyn Iterator<Item = u64> + '_>` and pay a pointer call per item.

### What a returned `impl` captures

`-> impl Iterator<Item = u64>` above borrows `s`, and no lifetime is written. In edition 2024 a returned `impl Trait` captures every lifetime in scope. In edition 2021 the same code fails with E0700, "hidden type captures lifetime that does not appear in bounds".

Capturing everything can promise too much. By default, a query's `events(&self, trace: &'t Trace)` also borrows the query, so the iterator can't outlive it.

Writing `-> impl Iterator<Item = u64> + use<'t>` says it borrows only the trace. The compiler then makes you move everything else into the closures.

## Your task

- **`src/lib.rs`**: uncomment `pub mod query;`.
- **`src/query/mod.rs`**: the query language. The starter has every type below and `todo!()` bodies. Split it into `query/parse.rs` and `query/eval.rs` if you like, as long as the names below are public in `waves::query`.
- **`impl BitAnd, BitOr, Not for Bit` and `Trace::resolve`**: their skeletons are at the end of `src/query/mod.rs`, so the stage compiles as it comes. Implement them there, or move them to `src/value.rs` and `src/trace.rs`, but not both.

```rust
// src/value.rs: also BitOr and Not. z acts as x,
// and results are never Z.
impl BitAnd for Bit {
    type Output = Bit;
    // fn bitand(self, rhs: Bit) -> Bit
}

// src/trace.rs
impl Trace {
    pub fn resolve(&self, name: &str)
        -> Result<SignalId, QueryError>;
}
```

```rust
// src/query/: all derive Debug, Clone, PartialEq,
// Eq; the small ones also Copy.
pub enum Agg { List, Count, First, Last }

pub enum Edge { Rise, Fall, Change }

pub struct Event {
    pub edge: Edge,
    pub signal: String,
}

pub enum Expr {
    Signal(String),
    Number(u64),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Eq(Box<Expr>, Box<Expr>),
    Ne(Box<Expr>, Box<Expr>),
}

/// `100ns`, or `25000` ticks.
pub struct TimeLit {
    pub value: u64,
    pub unit: Option<TimeUnit>,
}

#[derive(Default)]
pub struct Window {
    pub start: Option<TimeLit>,
    pub end: Option<TimeLit>,
}

pub struct Query {
    pub agg: Agg,
    pub event: Event,
    pub cond: Option<Expr>,
    pub window: Window,
}

pub enum Answer {
    Times(Vec<u64>),
    Count(usize),
    Time(Option<u64>),
}

pub enum QueryError {
    Syntax { at: usize, message: String },
    UnknownSignal(String),
    Ambiguous {
        name: String,
        candidates: Vec<String>,
    },
    RealSignal(String),
    NoTimescale,
    NotWhole(TimeLit),
}
```

```rust
// FromStr for Query and TimeLit (Err = QueryError).
// Display for Query, Expr, TimeLit and QueryError.
// Error for QueryError.
impl TimeLit {
    pub fn ticks(self, timescale: Option<Timescale>)
        -> Result<u64, QueryError>;
}

impl Query {
    pub fn events<'t>(
        &self,
        trace: &'t Trace,
    ) -> Result<
        impl DoubleEndedIterator<Item = u64> + use<'t>,
        QueryError,
    >;
    pub fn run(&self, trace: &Trace)
        -> Result<Answer, QueryError>;
}

/// The SV logical value of a vector.
pub fn truth(bits: &[Bit]) -> Bit;
/// SV `==` on two vectors.
pub fn logic_eq(a: &[Bit], b: &[Bit]) -> Bit;
```

The grammar, where `|` separates alternatives, `[ ]` is optional and `{ }` repeats:

```text
query  = [ agg ] event [ "where" or ]
         [ "in" window ]
agg    = "count" | "first" | "last" | "list"
event  = ( "rise" | "fall" | "change" )
         "(" NAME ")"
or     = and { ( "|" | "||" ) and }
and    = not { ( "&" | "&&" ) not }
not    = "!" not | cmp
cmp    = atom [ ( "==" | "!=" ) atom ]
atom   = NAME | NUMBER | "(" or ")"
window = [ TIME ] ".." [ TIME ]
```

The tokens:

- **NAME**: a letter or `_`, then letters, digits, `_`, `$` and single dots, such as `tb.dut.count`.
- **NUMBER**: decimal, `0x` hex or `0b` binary, with `_` allowed: `5`, `0x1F`, `0b1010`, `1_000`.
- **TIME**: decimal digits with an optional unit `s`, `ms`, `us`, `ns`, `ps` or `fs`: `100ns`, `25000`.

Parsing:

1. **Keywords in context**: whitespace between tokens is free, and keywords are keywords only where the grammar expects one, so a signal named `count` works in a condition. `where` and `in` can't be bare signal names in a condition; write a longer path.
2. **`!` binds loosely**: looser than `==`, as SQL's `NOT` does, so `!q == 3` is `!(q == 3)`.
3. **Syntax errors**: `Syntax { at, message }`, where `at` is the byte offset of the token that can't be used, or the query's length at the end. It prints as `query syntax error at column {at+1}: {message}`. The checks test `at`; the message is yours.
4. **Canonical `Display`**: no `list`; single spaces around ` & `, ` | `, ` == ` and ` != `; `!` with no space; numbers in decimal; `&&` and `||` printed as `&` and `|`; parentheses only where the tree needs them. `q.to_string().parse() == Ok(q)` for every query.

Evaluation:

5. **`resolve(name)`**: the exact path if there is one, else every var whose path ends with `.name`. None is `UnknownSignal`. If every match is the same `SignalId` (aliases), that one; otherwise `Ambiguous`, with the matching paths sorted. A real signal anywhere in the query is `RealSignal`.
6. **Bit operators**: for `&`, 0 wins, then x; for `|`, 1 wins, then x; `!x` is x. z counts as x.
7. **`truth(bits)`**: any 1 is `One`, all 0 is `Zero`, anything else is `X`. A number used as a condition is `One` when it is non-zero.
8. **`logic_eq(a, b)`**: zero-extend the shorter on the left. A position where both bits are known and differ gives `Zero`; otherwise any x/z gives `X`; otherwise `One`. `!=` is `!(==)`. The operands of `==` are a signal's bits, a number's 64 bits, or a parenthesized condition's one bit.
9. **Events**: they come from one signal's change list, where the first change has x as its "before". `rise` is the LSB going 0→1, 0→x/z or x/z→1. `fall` is 1→0, 1→x/z or x/z→0. `change` is a value that differs from the one before, so a first value of all-x is not a change. The event time is the change time.
10. **`where`**: evaluated at event time t with each signal's value *before* t (no value yet counts as x). The event counts only if the condition is `One`.
11. **`in a..b`**: keeps events with `a <= t < b`, and a missing end is open. A `TIME` with a unit becomes ticks through the header's timescale (`NoTimescale` without one) and must be a whole number of ticks (`100fs` in a `1ps` dump is `NotWhole`). A bare number is ticks. Cut the change list with `partition_point`, keeping one change before the window as the first event's "before".
12. **`run`**: `List` gives `Times` in order, `Count` gives `Count`, and `First` and `Last` give `Time` (or `None`). `first` must stop at the first match with `next()`, and `last` must come from the back with `next_back()`.

An example, on the two fixtures (times in ticks of 1 ps). Where only one answer is given, both dumps agree:

- **`count rise(clk)`**: 11.
- **`count fall(clk)`**: 12, counting the x→0 at #0.
- **`count rise(clk) where zbus != 0xa`**: Icarus 0, Verilator 4.
- **`rise(clk) where !en & rst_n`**: 15000, 65000, 75000.
- **`count rise(clk) where en & !wrap in 20ns..60ns`**: 4.
- **`first rise(clk) where en`**: 25000.
- **`last rise(clk) where en in ..80ns`**: 55000.
- **`count rise(clk) where count == 3`**: Icarus fails with ``Ambiguous: `count` matches tb.count, tb.dut.count``; Verilator gives 1 (its two `count` paths are aliases).
- **`rise(dut.count)`**, its LSB: 25000, 45000, 85000, 105000.
- **`count rise(clk) where clk`**: 0.
- **`first rise(wrap)`**: `None`.

## What the checks test

`tests/stage4_queries.rs`. The checks of stages 1 to 3 run too.

- **bit_ops**: the full 4×4 tables for `&` and `|`, and `!`. A failure usually means z is returned, or x wins over a decided bit.
- **truth_and_eq**: `truth` on 1-, 4- and 128-bit vectors; `logic_eq` of `1x00` and `0000` is 0, of `1x00` and `1000` is x; different widths. A failure usually means comparing as integers.
- **parse_tree**: `a | b & c`, `(a | b) & c`, `!q == 3`, `&&` and `||`, `0x1F`, `0b101`, `1_000`, and every window form. A failure usually means the precedence levels are in the wrong order.
- **display_round_trip**: 30 queries print in canonical form and parse back equal. A failure usually means a missing or extra parenthesis.
- **syntax_errors**: `at` for the ten queries below. A failure usually means positions counted from the token's end.
- **resolve**: exact paths, suffixes, `clk` (an alias) on Icarus, `count` ambiguous on Icarus but not on Verilator, `ount` unknown, and a real. A failure usually means substring matching instead of matching after a `.`.
- **answers**: the example above, on both fixtures. A failure usually means the edges at #0, or sampling at t instead of before it.
- **windows**: `5ns..15ns` counts 1, `5001..15001` counts 1, open ends, `NotWhole`, `NoTimescale` on a dump without `$timescale`, and an edge at the window start. A failure usually means the window lost its "before" value.
- **events_outlive_the_query**: `let it = { let q: Query = …; q.events(&trace)? }; it.count()` compiles. A failure usually means the iterator borrows the query.

The `syntax_errors` queries and their `at`:

```text
""                           0
"count"                      5
"rise()"                     5
"rise(clk where"             9
"count rise(clk) wher en"    16
"rise(clk) where a @ b"      18
"rise(clk) where a =="       20
"rise(clk) where a & & b"    20
"rise(clk) in 3parsec.."     13
"rise(clk) in 10..20..30"    19
```

## Run it by hand

```sh
cargo test --test stage4_queries
```

An `examples/q.rs` runs one query per call:

```rust
use waves::query::Query;
use waves::trace::Trace;

fn main() {
    let mut args = std::env::args().skip(1);
    let file = args.next().expect("FILE");
    let text = args.next().expect("QUERY");
    let src = std::fs::read_to_string(file).unwrap();
    let trace = Trace::parse(&src).unwrap();
    let query: Query =
        text.parse().unwrap_or_else(|e| panic!("{e}"));
    println!("{query}\n{:?}", query.run(&trace));
}
```

Then check the answer against the cursor in Surfer:

```sh
cargo run -q --example q -- \
  tests/data/icarus_counter.vcd \
  'rise(clk) where !en & rst_n'
surfer tests/data/icarus_counter.vcd
```

## When it goes wrong

- **E0308, "`match` arms have incompatible types"**: two closures are two types. Branch inside one closure, or box the arms as `Box<dyn Iterator<Item = u64> + 't>`.
- **E0597 or "borrowed value does not live long enough" in `events_outlive_the_query`**: the iterator captures `&self`. Add `+ use<'t>`, then move the resolved ids and compiled closures into the iterator instead of borrowing them from the query.
- **"borrowed data escapes" on `Box<dyn Fn(u64) -> Bit>`**: a boxed trait object is `+ 'static` unless you say otherwise, and one that reads the trace needs `+ 't`.
- **E0373, "closure may outlive the current function"**: add `move`, so the closure owns its ids.
- **12 falls instead of 11, or `where clk` true**: those are the rules (x before the first change, values before t). `<leader>db` in the edge filter and `<leader>dn` on `answers` show each pair.
- **Seeing the types**: `<leader>th` shows each closure's inferred type in the chain, `K` on `events` shows the opaque type, and `grd` on `filter` lands in std's `Filter`, a struct holding your iterator and your closure.

## Go deeper

Docs, under the rustup doc root (`learn docs rust`):

```text
book/ch15-01-box.html
  "Enabling Recursive Types with Boxes"
book/ch20-02-advanced-traits.html
  "Using Default Generic Parameters and
  Operator Overloading"
book/ch20-04-advanced-functions-and-closures.html
  "Returning Closures"
book/ch13-01-closures.html
  "Capturing References or Moving Ownership"
std/ops/index.html
std/iter/trait.DoubleEndedIterator.html
edition-guide/rust-2024/rpit-lifetime-capture.html
reference/types/impl-trait.html
```

Real code. Each std adapter is a struct holding the inner iterator and your closure, and `impl DoubleEndedIterator for Filter` is a dozen lines:

```text
$(rustc --print sysroot)/lib/rustlib/src/rust/
  library/core/src/iter/adapters/filter.rs
  library/core/src/iter/adapters/map.rs
```

Stretch goals, not checked:

1. `rise(valid & ready)`: an event on a whole condition. Merge the change lists of every signal it uses (a k-way merge over `Peekable`s) and evaluate at each merged time.
2. SVA-style delays, such as `rise(req) where ##[1:4] ack`, checked against the clock edges that follow.
3. Bit-selects (`count[3]`), and `===`, case equality, where x matches x.
4. A nesting limit in the parser: `((((…))))` 100 000 deep overflows the stack today.
