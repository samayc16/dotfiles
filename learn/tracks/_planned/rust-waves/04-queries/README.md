# Stage 4 · Queries: a small language, evaluated lazily

At the end of this stage
`"count rise(clk) where valid & ready in 100ns..2us".parse::<Query>()?.run(&trace)?` answers
questions about a dump with SystemVerilog's four-state rules and sampling, and `first` stops
reading at the first match.

## Where this shows up for real

Most questions asked of a dump during debug or regression triage have this shape: how many
handshakes (`count rise(clk) where valid & ready`), when did the error flag first go high
(`first rise(err)`), was `ready` ever low while `valid` was high. Written as ad-hoc scripts they get
the details wrong, and the details are where SystemVerilog has answers you already know:

- **Four-state logic.** `0 & x` is 0 and `1 | x` is 1, and a condition counts only when it is 1,
  as in an `if`. `==` follows IEEE 1800 §11.4.5: a definite mismatch is 0 even next to x bits;
  otherwise any x or z makes the result x.
- **Edges.** `rise` and `fall` follow the posedge/negedge table (§9.4.2): 0→1, 0→x/z and x/z→1
  are rises, and only the LSB of a vector counts. Before its first value a signal is x, so on the
  fixtures `count fall(clk)` is 12, not 11: at #0 the clock goes from x to 0.
- **Sampling.** `where` reads every signal just *before* the event time, like SVA's sampled values
  (the Preponed region). A signal that changes on the same edge reads as the flop saw it, the old
  value, so `count rise(clk) where clk` is 0.

And the same query can give different answers on different simulators: `count rise(clk) where
zbus != 0xa` is 0 on the Icarus dump (zbus is z when not driven, so `!=` is x) and 4 on the
Verilator dump (2-state: zbus is 0).

The Rust design follows from scale. A dump can hold 10⁸ clock edges, so the query is compiled once
into closures with every signal name already resolved, and evaluating an event never matches on
the syntax tree again. The events are a lazy iterator pipeline: change list → edge filter →
condition filter, cut to the window by binary search. `count`, `first` and `last` are just
consumers, so `first` on a gigabyte dump stops at the first match, and `last` walks from the end.

## What you'll learn

- **A recursive enum with `Box`** for the syntax tree, and a `Display` that prints the fewest
  parentheses, so printing and parsing round-trip.
- **Recursive descent parsing**: one function per precedence level, with error positions.
- **Operator overloading**: `impl BitAnd, BitOr, Not for Bit` makes `a & b` four-state.
- **Closures as compiled code**: `Box<dyn Fn(u64) -> Bit + 't>`, built once, called per event.
- **Lazy iterators returned as `impl Trait`**: why two closures are two types, edition 2024's
  capture rules and `use<'t>`, and `DoubleEndedIterator` for `last`.
- **Binary search for a window** instead of scanning to it.

## Concepts, worked through

### A syntax tree, its parser, and its printer

A recursive type needs indirection: `Add(Expr, Expr)` would have infinite size, `Add(Box<Expr>,
Box<Expr>)` is two pointers. The parser is recursive descent with one function per precedence
level, lowest first: `sum` calls `product`, `product` calls `atom`, and `atom` calls `sum` again
for parentheses. Looping (`while eat('+')`) and folding into `left` makes operators
left-associative. Each function takes `s: &mut &str`, a mutable reference to a slice, and moves the
slice forward as it eats; that is how many Rust parsers thread their position. `Display` adds
parentheses only where a child binds less tightly than its parent, so `parse(e.to_string()) == e`.

`compile` walks the tree once and returns one closure. Each arm builds its children's closures and
moves them into a new one (`move |x| a(x) + b(x)`). Different arms create different closure types,
so they are boxed into the one type `Box<dyn Fn(i64) -> i64>`. Calling the result never looks at the
tree again: the matching happened once, at compile time.

```rust
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Num(i64),
    X,
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
}

// One function per precedence level; each eats from the front of `s`:
//   sum := product ("+" product)*   product := atom ("*" atom)*   atom := number | x | "(" sum ")"
fn eat(s: &mut &str, c: char) -> bool {
    *s = s.trim_start();
    let Some(rest) = s.strip_prefix(c) else { return false };
    *s = rest;
    true
}

fn sum(s: &mut &str) -> Result<Expr, String> {
    let mut left = product(s)?;
    while eat(s, '+') {
        left = Expr::Add(Box::new(left), Box::new(product(s)?));
    }
    Ok(left)
}

fn product(s: &mut &str) -> Result<Expr, String> {
    let mut left = atom(s)?;
    while eat(s, '*') {
        left = Expr::Mul(Box::new(left), Box::new(atom(s)?));
    }
    Ok(left)
}

fn atom(s: &mut &str) -> Result<Expr, String> {
    if eat(s, '(') {
        let inner = sum(s)?;
        return if eat(s, ')') { Ok(inner) } else { Err(format!("expected `)` at `{s}`")) };
    }
    if eat(s, 'x') {
        return Ok(Expr::X);
    }
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let n = s[..end].parse().map_err(|_| format!("expected a number at `{s}`"))?;
    *s = &s[end..];
    Ok(Expr::Num(n))
}

fn parse(mut s: &str) -> Result<Expr, String> {
    let e = sum(&mut s)?;
    if s.trim().is_empty() { Ok(e) } else { Err(format!("unexpected `{}`", s.trim())) }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Num(n) => write!(f, "{n}"),
            Expr::X => write!(f, "x"),
            Expr::Add(a, b) => write!(f, "{a} + {b}"),
            Expr::Mul(a, b) => {
                // A sum under a product needs parentheses to keep its meaning.
                let wrap = |e: &Expr| match e {
                    Expr::Add(..) => format!("({e})"),
                    _ => e.to_string(),
                };
                write!(f, "{} * {}", wrap(a), wrap(b))
            }
        }
    }
}

/// Walks the tree once and returns one closure; calling it never looks at the tree again.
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
    println!("{:?}  {:?}", parse("2 * (x + 1"), parse("2 x"));
}
```

```
Add(Mul(Num(2), Add(X, Num(1))), Mul(X, X))
2 * (x + 1) + x * x
[2, 5, 10, 17]
Err("expected `)` at ``")  Err("unexpected `x`")
```

### Operators for your own types

`a & b` is `BitAnd::bitand(a, b)`, `!a` is `Not::not(a)`. Implement the traits from `std::ops` and
your type gets the operators. Here is Kleene's three-valued logic, a close cousin of four-state:

```rust
use std::ops::{BitAnd, BitOr, Not};

/// Kleene's three-valued logic: `Maybe` is "could be either".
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
            (Tri::No, _) | (_, Tri::No) => Tri::No, // a definite No decides it
            (Tri::Yes, Tri::Yes) => Tri::Yes,
            _ => Tri::Maybe,
        }
    }
}

impl BitOr for Tri {
    type Output = Tri;
    fn bitor(self, rhs: Tri) -> Tri {
        !(!self & !rhs) // De Morgan, using the impls above and below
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
    println!("{:?} {:?} {:?}", No & Maybe, Yes & Maybe, Yes | Maybe); // a decided operand wins
    println!("{:?} {:?}", !Maybe, Maybe | No);
}
```

```
No Maybe Yes
Maybe Maybe
```

`Bit` is the same with two unknowns: z behaves like x in logic, and the result is never z.

### Lazy event streams

An iterator chain does nothing until something pulls on it. `next()` pulls one item, so a `first`
stops early, and `count()` pulls everything. `windows(2)` pairs each sample with the one before it,
and `next_back()` pulls from the end without walking the front, because `windows`, `filter` and
`map` are all `DoubleEndedIterator`. A window is cut out of the slice with two binary searches,
keeping one extra sample on the left so the first crossing inside the window has its "before".

```rust
/// A sampled level: (time, value) pairs, strictly increasing in time.
type Samples = [(u64, i32)];

#[derive(Clone, Copy)]
enum Dir {
    Up,
    Down,
}

/// The times at which the level crosses `limit`, lazily: nothing runs until someone pulls.
fn crossings(s: &Samples, limit: i32, dir: Dir) -> impl DoubleEndedIterator<Item = u64> {
    // One closure that matches inside, so both directions are the same iterator type.
    let crosses = move |p: i32, v: i32| match dir {
        Dir::Up => p < limit && v >= limit,
        Dir::Down => p >= limit && v < limit,
    };
    s.windows(2).filter(move |w| crosses(w[0].1, w[1].1)).map(|w| w[1].0)
}

/// The part of `s` a window [start, end) needs, found by binary search instead of a scan.
fn window(s: &Samples, start: u64, end: u64) -> &Samples {
    let lo = s.partition_point(|&(t, _)| t < start).saturating_sub(1); // one sample before
    let hi = s.partition_point(|&(t, _)| t < end).max(lo);
    &s[lo..hi]
}

fn main() {
    let level = [(0, 1), (10, 5), (20, 2), (30, 7), (40, 9), (50, 0), (60, 8)];
    println!("up:    {:?}", crossings(&level, 5, Dir::Up).collect::<Vec<_>>());
    println!("down:  {:?}", crossings(&level, 5, Dir::Down).collect::<Vec<_>>());
    println!("first: {:?}", crossings(&level, 5, Dir::Up).next()); // stops at the first match
    println!("last:  {:?}", crossings(&level, 5, Dir::Up).next_back()); // walks from the end
    println!("count: {}", crossings(&level, 5, Dir::Up).count());
    let w = window(&level, 25, 60);
    println!("up in [25, 60): {:?}", crossings(w, 5, Dir::Up).collect::<Vec<_>>());
}
```

```
up:    [10, 30, 60]
down:  [20, 50]
first: Some(10)
last:  Some(60)
count: 3
up in [25, 60): [30]
```

Note the one closure that matches *inside* (`crosses`). Matching outside, with one adapter chain
per arm, fails:

```
error[E0308]: `match` arms have incompatible types
  = note: no two closures, even if identical, have the same type
```

`impl Iterator` names *one* concrete type. Either keep one type (one closure that branches, as
above), or box the arms into `Box<dyn Iterator<Item = u64> + '_>` and pay a pointer call per item.

`-> impl Iterator<Item = u64>` here borrows `s`, and no lifetime is written. In edition 2024 a
returned `impl Trait` captures every lifetime in scope; in 2021 the same code fails with E0700
("hidden type captures lifetime that does not appear in bounds"). Capturing everything can promise
too much: a query's `events(&self, trace: &'t Trace)` would by default also borrow the query, so
the iterator couldn't outlive it. `-> impl Iterator<Item = u64> + use<'t>` says it borrows only the
trace; the compiler then makes you move everything else into the closures.

## Your task

Add `impl BitAnd, BitOr, Not for Bit` to `src/value.rs` and `Trace::resolve` to `src/trace.rs`.
Write the query language in `src/query/mod.rs` (`pub mod query;` in `src/lib.rs`); split it into
`query/parse.rs` and `query/eval.rs` if you like, as long as the names below are public in
`waves::query`.

```rust
// src/value.rs
impl BitAnd for Bit { type Output = Bit; … }   // also BitOr, Not; z acts as x, results are never Z

// src/trace.rs
impl Trace { pub fn resolve(&self, name: &str) -> Result<SignalId, QueryError> }

// src/query/: all derive Debug, Clone, PartialEq, Eq (and Copy for the small ones)
pub enum Agg { List, Count, First, Last }
pub enum Edge { Rise, Fall, Change }
pub struct Event { pub edge: Edge, pub signal: String }
pub enum Expr { Signal(String), Number(u64), Not(Box<Expr>), And(Box<Expr>, Box<Expr>),
                Or(Box<Expr>, Box<Expr>), Eq(Box<Expr>, Box<Expr>), Ne(Box<Expr>, Box<Expr>) }
pub struct TimeLit { pub value: u64, pub unit: Option<TimeUnit> }     // 100ns, or 25000 ticks
#[derive(Default)] pub struct Window { pub start: Option<TimeLit>, pub end: Option<TimeLit> }
pub struct Query { pub agg: Agg, pub event: Event, pub cond: Option<Expr>, pub window: Window }
pub enum Answer { Times(Vec<u64>), Count(usize), Time(Option<u64>) }
pub enum QueryError { Syntax { at: usize, message: String }, UnknownSignal(String),
                      Ambiguous { name: String, candidates: Vec<String> }, RealSignal(String),
                      NoTimescale, NotWhole(TimeLit) }
// FromStr for Query and TimeLit (Err = QueryError); Display for Query, Expr, TimeLit, QueryError;
// Error for QueryError
impl TimeLit { pub fn ticks(self, timescale: Option<Timescale>) -> Result<u64, QueryError> }
impl Query {
    pub fn events<'t>(&self, trace: &'t Trace)
        -> Result<impl DoubleEndedIterator<Item = u64> + use<'t>, QueryError>;
    pub fn run(&self, trace: &Trace) -> Result<Answer, QueryError>;
}
pub fn truth(bits: &[Bit]) -> Bit;            // SV logical value of a vector
pub fn logic_eq(a: &[Bit], b: &[Bit]) -> Bit; // SV ==
```

The grammar (`|` separates alternatives, `[ ]` is optional, `{ }` repeats):

```
query  = [ "count" | "first" | "last" | "list" ] event [ "where" or ] [ "in" window ]
event  = ( "rise" | "fall" | "change" ) "(" NAME ")"
or     = and { ( "|" | "||" ) and }
and    = not { ( "&" | "&&" ) not }
not    = "!" not | cmp
cmp    = atom [ ( "==" | "!=" ) atom ]
atom   = NAME | NUMBER | "(" or ")"
window = [ TIME ] ".." [ TIME ]
NAME   = a letter or _, then letters, digits, _, $ and single dots     tb.dut.count
NUMBER = decimal, 0x hex or 0b binary; _ allowed                     5  0x1F  0b1010  1_000
TIME   = decimal digits and an optional unit s ms us ns ps fs       100ns  25000
```

Parsing:

1. Whitespace between tokens is free. Keywords are keywords only where the grammar expects one, so
   a signal named `count` works in a condition. (`where` and `in` can't be bare signal names in a
   condition: write a longer path.) Note that `!` binds looser than `==`, as SQL's `NOT` does:
   `!q == 3` is `!(q == 3)`.
2. A syntax error is `Syntax { at, message }`, `at` being the byte offset of the token that can't
   be used, or the query's length at the end. It prints as `query syntax error at column {at+1}:
   {message}`. The checks test `at`; the message is yours.
3. `Display` is canonical: no `list`, single spaces around ` & `, ` | `, ` == `, ` != `, `!` with no
   space, numbers in decimal, `&&`/`||` printed as `&`/`|`, and parentheses only where the tree
   needs them. `q.to_string().parse() == Ok(q)` for every query.

Evaluation:

4. `resolve(name)`: the exact path if there is one; else every var whose path ends with `.name`.
   None: `UnknownSignal`. If all matches are the same `SignalId` (aliases), that one; otherwise
   `Ambiguous` with the matching paths sorted. A real signal anywhere in the query: `RealSignal`.
5. `&`: 0 wins, then x; `|`: 1 wins, then x; `!x` is x; z counts as x.
6. `truth(bits)`: any 1 → `One`, all 0 → `Zero`, else `X`. A number used as a condition is `One`
   when non-zero. `logic_eq(a, b)`: zero-extend the shorter on the left; a position where both bits
   are known and differ → `Zero`; else any x/z → `X`; else `One`. `!=` is `!(==)`. Operands of
   `==` are a signal's bits, a number's 64 bits, or a parenthesized condition's one bit.
7. Events come from one signal's change list, whose first change has x as its "before". `rise`:
   the LSB goes 0→1, 0→x/z or x/z→1. `fall`: 1→0, 1→x/z, x/z→0. `change`: the value differs from
   the one before (so a first value of all-x is not a change). The event time is the change time.
8. `where` is evaluated at event time t with each signal's value *before* t (no value yet: x). The
   event counts only if the condition is `One`.
9. `in a..b` keeps events with `a <= t < b`; a missing end is open. A `TIME` with a unit becomes
   ticks through the header's timescale (`NoTimescale` without one), and must be a whole number of
   ticks (`100fs` in a `1ps` dump: `NotWhole`). A bare number is ticks. Cut the change list with
   `partition_point`, keeping one change before the window as the first event's "before".
10. `run`: `List` → `Times` in order, `Count` → `Count`, `First`/`Last` → `Time` (or `None`). `first`
    must stop at the first match (`next()`), and `last` must come from the back (`next_back()`).

Example, on the two fixtures (times in ticks of 1 ps):

| query | Icarus | Verilator |
|---|---|---|
| `count rise(clk)` / `count fall(clk)` | 11 / 12 | 11 / 12 |
| `count rise(clk) where zbus != 0xa` | 0 | 4 |
| `rise(clk) where !en & rst_n` | 15000, 65000, 75000 | 15000, 65000, 75000 |
| `count rise(clk) where en & !wrap in 20ns..60ns` | 4 | 4 |
| `first rise(clk) where en` / `last rise(clk) where en in ..80ns` | 25000 / 55000 | 25000 / 55000 |
| `count rise(clk) where count == 3` | ``Ambiguous: `count` matches tb.count, tb.dut.count`` | 1 |
| `rise(dut.count)` (its LSB) | 25000, 45000, 85000, 105000 | 25000, 45000, 85000, 105000 |
| `count rise(clk) where clk` / `first rise(wrap)` | 0 / `None` | 0 / `None` |

## What the checks test

`tests/stage4_queries.rs`; stages 1 to 3 run too.

| check | what it verifies | a failure usually means |
|---|---|---|
| `bit_ops` | the full 4×4 tables for `&` and `\|`, and `!` | z returned, or x winning over a decided bit |
| `truth_and_eq` | `truth` on 1-, 4-, 128-bit vectors; `logic_eq(1x00, 0000)` is 0, `(1x00, 1000)` is x, different widths | comparing as integers |
| `parse_tree` | `a \| b & c`, `(a \| b) & c`, `!q == 3`, `&&`/`\|\|`, `0x1F`/`0b101`/`1_000`, all window forms | precedence levels in the wrong order |
| `display_round_trip` | 30 queries print in canonical form and parse back equal | a missing or extra parenthesis |
| `syntax_errors` | `at` for: `""`→0, `count`→5, `rise()`→5, `rise(clk where`→9, `count rise(clk) wher en`→16, `rise(clk) where a @ b`→18, `rise(clk) where a ==`→20, `rise(clk) where a & & b`→20, `rise(clk) in 3parsec..`→13, `rise(clk) in 10..20..30`→19 | positions counted from the token's end |
| `resolve` | exact paths, suffixes, `clk` (aliases) on Icarus, `count` ambiguous on Icarus and not on Verilator, `ount` unknown, a real | substring instead of `.`-suffix matching |
| `answers` | the example table, on both fixtures | edges at #0, or sampling at t instead of before |
| `windows` | `5ns..15ns` counts 1, `5001..15001` counts 1, open ends, `NotWhole`, `NoTimescale` on a dump without `$timescale`, an edge at the window start | a window that loses the "before" value |
| `events_outlive_the_query` | `let it = { let q: Query = …; q.events(&trace)? }; it.count()` compiles | an iterator that borrows the query |

## Run it by hand

```sh
cargo test --test stage4_queries
```

An `examples/q.rs` makes a query REPL out of one line per run:

```rust
fn main() {
    let mut args = std::env::args().skip(1);
    let (path, text) = (args.next().expect("FILE"), args.next().expect("QUERY"));
    let trace = waves::trace::Trace::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let query: waves::query::Query = text.parse().unwrap_or_else(|e| panic!("{e}"));
    println!("{query}\n{:?}", query.run(&trace));
}
```

`cargo run -q --example q -- tests/data/icarus_counter.vcd 'rise(clk) where !en & rst_n'`, then
check the answer against the cursor in `surfer tests/data/icarus_counter.vcd`.

## When it goes wrong

- **E0308 "`match` arms have incompatible types … no two closures have the same type".** Branch
  inside one closure, or box the arms (`Box<dyn Iterator<Item = u64> + 't>`).
- **E0597 / "borrowed value does not live long enough" in `events_outlive_the_query`.** The
  iterator captures `&self`. Add `+ use<'t>`, then move resolved ids and compiled closures into the
  iterator instead of borrowing them from the query.
- **"borrowed data escapes" on `Box<dyn Fn(u64) -> Bit>`.** A boxed trait object is `+ 'static`
  unless you say otherwise; one that reads the trace needs `+ 't`.
- **E0373 "closure may outlive the current function".** Add `move`, so the closure owns its ids.
- **12 vs 11 falls, or `where clk` true.** Those are the rules (x before the first change, values
  before t); `<leader>db` in the edge filter and `<leader>dn` on `answers` shows each pair.
- `<leader>th` shows each closure's inferred type in the chain; `K` on `events` shows the opaque
  type; `grd` on `filter` lands in std's `Filter`, a struct holding your iterator and closure.

## Go deeper

- Docs: `book/ch15-01-box.html` ("Enabling Recursive Types with Boxes"),
  `book/ch20-02-advanced-traits.html` ("Using Default Generic Parameters and Operator Overloading"),
  `book/ch20-04-advanced-functions-and-closures.html` ("Returning Closures"),
  `book/ch13-01-closures.html` ("Capturing References or Moving Ownership"), `std/ops/index.html`,
  `std/iter/trait.DoubleEndedIterator.html`, `edition-guide/rust-2024/rpit-lifetime-capture.html`,
  `reference/types/impl-trait.html`.
- Code: `library/core/src/iter/adapters/filter.rs` and `map.rs` under
  `$(rustc --print sysroot)/lib/rustlib/src/rust/`: each adapter is a struct holding the inner
  iterator and your closure, and `impl DoubleEndedIterator for Filter` is a dozen lines.
- Stretch goals (not checked):
  1. `rise(valid & ready)`: an event on a whole condition. Merge the change lists of every signal
     it uses (a k-way merge over `Peekable`s) and evaluate at each merged time.
  2. SVA-style delays: `rise(req) where ##[1:4] ack`, checked against the following clock edges.
  3. Bit-selects (`count[3]`), and `===` (case equality, where x matches x).
  4. A nesting limit in the parser: `((((…))))` 100 000 deep overflows the stack today.
