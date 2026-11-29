# Stage 2 · The header: a typed model and errors with line numbers

At the end of this stage `Header::parse(&text)` turns a dump's declarations into a scope tree, a
list of variables (path, width, kind, id code) and a timescale, or into an error that says what is
wrong and on which line.

## Where this shows up for real

The header is the design hierarchy as the simulator saw it. `$scope module tb` / `$scope module dut`
is the instance tree, and each `$var` is a net or variable with its width and id code. Every tool
needs three things from it: the path-to-id map (to find `tb.dut.count`), the widths (to extend
short values in stage 3) and the timescale (to turn `#25000` into 25 ns). It also records aliasing.
In the Icarus fixture `tb.clk` and `tb.dut.clk` are one net, so both have id `%` and the body
changes it once. Icarus gives `tb.count` and `tb.dut.count` different ids, while Verilator gives
both `%`.

The error side matters as much. "parse error" on a 2 GB file is useless, but `line 41: expected
$end, found $var` you can act on (`sed -n 41p dump.vcd`). In Rust errors are values: an enum the
caller can `match` on, `Display` for people, `source()` for the cause underneath, and `From` so that
`?` converts as it propagates. The design splits *what* went wrong (`ErrorKind`) from *where*
(`ParseError { line, kind }`): the code that parses a width has no idea which line it is on, and
the loop that drives the lexer does.

Finally, simulators extend the format: `$scope interface`, `$var logic`, GTKWave's
`$attrbegin … $end`. A reader that rejects them can't open real dumps. The rule here is to be
strict about structure and lenient about vocabulary: unknown types are kept as `Other("logic")` and
unknown commands are skipped.

## What you'll learn

- **A custom error type** with `Display`, `std::error::Error` and `source()`, and why an error
  should print its cause or return it from `source()`, never both.
- **`?` with `From`**: `ParseIntError` and your own `TimescaleError` become `ErrorKind`
  automatically; the line is added at the boundary with `map_err`.
- **`FromStr` for your own type**, so `"10 ns".parse::<Timescale>()` works.
- **`#[non_exhaustive]`**: an enum that will grow (stage 3 adds variants) without breaking users.
- **Building a tree with a stack** of owned nodes instead of parent pointers.
- **Driving one iterator from many functions** through `&mut`.

## Concepts, worked through

### An error type in two layers

`DelayError` below is the *kind*: what went wrong in one string. `ConfigError` adds the line, which
only the loop knows. `impl From<ParseIntError> for DelayError` is what lets `?` convert: on an
`Err(e)`, `?` returns `Err(From::from(e))`. There is no `From<DelayError> for ConfigError`, since it
couldn't know the line; `map_err` adds it where it is known. `source()` exposes the error
underneath, so a reporter can print the chain, as `main` does (and as your `report()` will).

```rust
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug)]
enum DelayError {
    Number(ParseIntError),
    Unit(String),
}

impl fmt::Display for DelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DelayError::Number(_) => write!(f, "bad number"),
            DelayError::Unit(u) => write!(f, "unknown unit `{u}`"),
        }
    }
}

impl Error for DelayError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            DelayError::Number(e) => Some(e),
            DelayError::Unit(_) => None,
        }
    }
}

impl From<ParseIntError> for DelayError {
    fn from(e: ParseIntError) -> Self {
        DelayError::Number(e)
    }
}

/// `250ms` or `3 s`, in milliseconds.
fn millis(s: &str) -> Result<u64, DelayError> {
    let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    let n: u64 = s[..split].parse()?; // ParseIntError -> DelayError, through From
    match s[split..].trim() {
        "ms" => Ok(n),
        "s" => Ok(n * 1000),
        unit => Err(DelayError::Unit(unit.to_string())),
    }
}

#[derive(Debug)]
struct ConfigError {
    line: usize,
    kind: DelayError,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.kind)
    }
}

impl Error for ConfigError {
    // Display already printed `kind`, so the chain goes on with *its* cause.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.kind.source()
    }
}

fn total(config: &str) -> Result<u64, ConfigError> {
    let mut sum = 0;
    for (i, line) in config.lines().enumerate() {
        // `millis` can't know the line number: the caller adds it.
        sum += millis(line).map_err(|kind| ConfigError { line: i + 1, kind })?;
    }
    Ok(sum)
}

fn main() {
    println!("{:?}", total("250ms\n3 s"));
    for bad in ["250ms\n3 parsecs", "1s\n99999999999999999999ms"] {
        let err = total(bad).unwrap_err();
        let (mut msg, mut cause) = (err.to_string(), err.source());
        while let Some(e) = cause {
            msg = format!("{msg}: {e}");
            cause = e.source();
        }
        println!("{msg}");
    }
}
```

```
Ok(3250)
line 2: unknown unit `parsecs`
line 2: bad number: number too large to fit in target type
```

Make `ConfigError::source` return `Some(&self.kind)` and the second line becomes `line 2: unknown
unit `parsecs`: unknown unit `parsecs``. That is the rule: each layer either prints its cause in
`Display` or returns it from `source()`, not both. `ConfigError`'s `Display` already includes the
kind, so its `source()` skips to the kind's own cause. `FromStr` is the same pattern with a fixed
name: `impl FromStr for Timescale { type Err = TimescaleError; fn from_str(s: &str) -> … }`, and
then `"1ns".parse::<Timescale>()` calls it.

### `#[non_exhaustive]`: an enum that will grow

Stage 3 adds variants to `ErrorKind` (bad values, unknown ids). Any crate that matches on it
exhaustively would stop compiling, and `tests/` files are separate crates that use yours from
outside. `#[non_exhaustive]` on the enum makes the compiler require a `_ =>` arm *outside* your
crate, so adding a variant is never a breaking change. Inside your crate nothing changes. std uses
it for `std::num::IntErrorKind` and `std::io::ErrorKind`.

### A tree from push and pop

`$scope` / `$upscope` is a push/pop protocol, and the natural Rust way to build the tree is a stack
of owned, unfinished nodes. Holding a `&mut` to the current node while also pushing children into
it fights the borrow checker; a stack doesn't. When a node closes, it moves into its parent.

```rust
#[derive(Debug, Default)]
struct Dir {
    name: String,
    files: Vec<String>,
    dirs: Vec<Dir>,
}

fn build(script: &str) -> Result<Dir, String> {
    // Open directories, innermost last. Each is owned by the stack until it closes, then
    // moves into its parent: no parent pointers, no `&mut` into the tree.
    let mut open = vec![Dir { name: "/".into(), ..Dir::default() }];
    for line in script.lines() {
        match line.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["cd", ".."] if open.len() > 1 => {
                let done = open.pop().unwrap();
                open.last_mut().unwrap().dirs.push(done);
            }
            ["cd", name] if *name != ".." => open.push(Dir { name: name.to_string(), ..Dir::default() }),
            ["file", name] => open.last_mut().unwrap().files.push(name.to_string()),
            _ => return Err(format!("can't do `{line}` here")),
        }
    }
    while let Some(done) = open.pop() {
        match open.last_mut() {
            Some(parent) => parent.dirs.push(done),
            None => return Ok(done),
        }
    }
    unreachable!("the root is never popped inside the loop")
}

fn main() {
    let root = build("file a.txt\ncd src\nfile main.rs\ncd ..\ncd docs").unwrap();
    println!("{} holds {:?} and {:?}", root.name, root.files, root.dirs);
    println!("{:?}", build("cd .."));
}
```

```
/ holds ["a.txt"] and [Dir { name: "src", files: ["main.rs"], dirs: [] }, Dir { name: "docs", files: [], dirs: [] }]
Err("can't do `cd ..` here")
```

Slice patterns (`["cd", name]`) check the length and the literal words at once, and a guard
(`if open.len() > 1`) refuses to pop the root. For VCD the stack holds open `Scope`s, and at
`$enddefinitions` it must be empty.

### One lexer, many functions, and a non-zero width

`parse_header` takes `&mut Lexer` so it can stop right after `$enddefinitions $end` and leave the
lexer on the first body token for stage 3. Helpers such as `expect_end(lexer)` and
`next_word(lexer, "a width")` take the same `&mut`, so each carries on where the last stopped. An
adapter works the same way: `take_while` consumes the iterator it's called on, but `&mut I` is
itself an iterator, so `lexer.by_ref().take_while(…)` uses up only the borrow, and the lexer (with
its `line()`) is still yours afterwards.

`"0".parse::<NonZeroU32>()` fails with a `ParseIntError` ("number would be zero for non-zero
type"), so a zero width and a non-number width share one error type and one `From` impl.

## Your task

New files `src/error.rs` and `src/header.rs`; add `pub mod error;` and `pub mod header;` to
`src/lib.rs`; add `impl Display for Token<'_>` to `src/lexer.rs` (errors quote the token).

```rust
// src/error.rs
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError { pub line: usize, pub kind: ErrorKind }

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    UnexpectedEof { expected: &'static str },
    Unexpected { found: String, expected: &'static str },
    BadWidth(std::num::ParseIntError),
    BadTimescale(crate::header::TimescaleError),
    UnbalancedUpscope,
    UnclosedScope(String),
}
// impl Display + Error for ErrorKind (source: the inner error of BadWidth and BadTimescale)
// impl Display for ParseError ("line {line}: {kind}"); impl Error (source = kind.source())
// impl From<ParseIntError> for ErrorKind (BadWidth); impl From<TimescaleError> (BadTimescale)
pub fn report(err: &dyn std::error::Error) -> String; // err, then each source, joined by ": "

// src/header.rs: every type derives Debug, Clone, PartialEq, Eq (+ Copy for the small ones)
pub enum TimeUnit { S, Ms, Us, Ns, Ps, Fs }
impl TimeUnit { pub fn as_str(self) -> &'static str; pub fn femtos(self) -> u128 } // Ns -> 1_000_000
pub struct Timescale { pub magnitude: u32, pub unit: TimeUnit } // FromStr + Display ("10ns")
pub enum TimescaleError { Empty, Magnitude(String), Unit(String) } // Display + Error
pub enum ScopeKind { Module, Task, Function, Begin, Fork, Other(String) }
pub enum VarKind { Event, Integer, Parameter, Real, Realtime, Reg, Supply0, Supply1, Time,
                   Tri, Triand, Trior, Trireg, Tri0, Tri1, Wand, Wire, Wor, Other(String) }
// ScopeKind::from_word(&str) -> ScopeKind; VarKind::from_word(&str) -> VarKind,
// VarKind::name(&self) -> &str (the word back), VarKind::is_real(&self) (Real, Realtime)
pub struct Var { pub kind: VarKind, pub width: u32, pub id: String, pub name: String,
                 pub index: Option<String>, pub path: String }
pub struct Scope { pub kind: ScopeKind, pub name: String, pub vars: Vec<usize>, pub scopes: Vec<Scope> }
#[derive(Default)]
pub struct Header { pub date: Option<String>, pub version: Option<String>,
                    pub timescale: Option<Timescale>, pub comments: Vec<String>,
                    pub scopes: Vec<Scope>, pub vars: Vec<Var> }
pub fn parse_header(lexer: &mut Lexer<'_>) -> Result<Header, ParseError>;
impl Header { pub fn parse(src: &str) -> Result<Header, ParseError> } // parse_header(&mut Lexer::new(src))
```

1. `parse_header` reads commands until `$enddefinitions $end` and returns, leaving the lexer just
   past that `$end`.
2. `$date`, `$version`, `$comment`: the `Text` (or `""` if none) up to `$end`. A later `$date` or
   `$version` replaces the earlier; comments are kept in order.
3. `$timescale`: its words joined without spaces (`1 ns` → `1ns`), parsed with `Timescale::from_str`.
   `from_str` trims, reads the digits (`1`, `10` or `100`, else `Magnitude(digits)`, possibly
   empty), skips spaces, and reads the unit (`s ms us ns ps fs`, else `Unit(rest)`); `""` is `Empty`.
4. `$scope kind name $end` opens a scope; `$upscope $end` closes the innermost (none open:
   `UnbalancedUpscope`); `$enddefinitions $end` with a scope still open: `UnclosedScope(innermost)`.
5. `$var kind width id name [index…] $end`. `width` is parsed as `NonZeroU32` (`BadWidth` on
   failure, including `0`). Any words after `name`, joined without spaces, are the `index`; they
   must form `[…]`, else `Unexpected { found: first extra word, expected: "$end" }`. `path` is the
   open scopes' names and `name`, joined with `.` (a var outside any scope: just `name`). Vars are
   kept in file order; the innermost open scope lists the var's position in `vars`.
6. An unknown keyword is skipped to its `$end`. Anything else at the top (`#0`, `1!`, `$dumpvars`,
   a stray `$end`): `Unexpected { found: token, expected: "a declaration command" }`.
7. Missing words: `Unexpected` (a token in the wrong place) or `UnexpectedEof` (input ended), with
   `expected` one of `"a scope type"`, `"a scope name"`, `"a var type"`, `"a width"`,
   `"an id code"`, `"a reference name"`, `"$end"`, `"$enddefinitions"`.
8. `line` is `lexer.line()` when the error is found: the line of the token in `found`, of the last
   token for `UnexpectedEof`, of the width word for `BadWidth`, of `$timescale` for `BadTimescale`.
9. `Display`, after `line N: ` for a `ParseError`:

| value | message |
|---|---|
| `UnexpectedEof { expected }` | `unexpected end of input, expected {expected}` |
| `Unexpected { found, expected }` | ``expected {expected}, found `{found}` `` |
| `BadWidth(_)` / `BadTimescale(_)` | `bad $var width` / `bad $timescale` |
| `UnbalancedUpscope` | `$upscope without a matching $scope` |
| `UnclosedScope(name)` | ``scope `{name}` is still open at $enddefinitions`` |
| `TimescaleError::Empty` / `Magnitude(m)` / `Unit(u)` | `no time given` / ``magnitude must be 1, 10 or 100, found `{m}` `` / ``unknown time unit `{u}` `` |
| `Token` | as written: `$var`, `wire`, `#5`, `1!`, `b10 $`, `r0.5 (`; `Text` as is |

Example: `$scope module top $end` then `$var wire x # clk $end` gives
`ParseError { line: 2, kind: BadWidth(ParseIntError { kind: InvalidDigit }) }`, which prints
`line 2: bad $var width`; `report()` gives `line 2: bad $var width: invalid digit found in string`.
The stage 1 example parses to a `Header` whose `vars` are `top.clk` (`wire`, 1 bit, id `#`) and
`top.q` (`reg`, 4 bits, id `$`, index `[3:0]`), under one `Module` scope `top` with `vars: [0, 1]`.

## What the checks test

`tests/stage2_header.rs`, and stage 1's `tests/stage1_lexer.rs` runs too.

| check | what it verifies | a failure usually means |
|---|---|---|
| `timescale_from_str` | `"1ps"`, `"10 ns"`, `" 100fs "`, `"1s"` parse; `"2ns"`, `"1 parsec"`, `""`, `"ns"` give the right `TimescaleError`; `Display` round-trips | trimming, or the magnitude check |
| `time_units` | `as_str` and `femtos` for all six | a power of ten off |
| `kinds` | every IEEE var and scope type, `logic` and `interface` as `Other`, `name()` round-trips, `is_real` | a missing arm |
| `token_display` | `Display` of every `Token` variant | `Vector` without its space |
| `icarus_header` | date, version, `1ps`, all 14 vars in order (path, width, kind, id, index), the tree `tb { dut }`, the `%` alias | path built from the wrong scopes |
| `verilator_header` | one-line `$timescale`, indented lines, `real` of width 64, `tb.count` and `tb.dut.count` both `%` | — |
| `lenient` | `$scope interface`, `$var logic`, `$attrbegin … $end` skipped, `[7` `:` `0]` joined, a var outside any scope | rejecting extensions |
| `errors` | the ten bad headers below: exact `line`, `kind` and `to_string()` | the line taken at the wrong moment |
| `error_chain` | `source()` is `Some` for `BadWidth`/`BadTimescale` only; `report()` strings | `Display` repeating the cause |
| `stops_after_enddefinitions` | the next token after `parse_header` is the first body token, on the right line | reading one token too many |

The `errors` cases (`\n` is a line break), each with its `to_string()`:

```
$scope module top $end\n$var wire x # clk $end           line 2: bad $var width
$var wire 0 # clk $end                                    line 1: bad $var width
$timescale 2ns $end                                       line 1: bad $timescale
$timescale 1 parsec $end                                  line 1: bad $timescale
$scope module $end                                        line 1: expected a scope name, found `$end`
$scope module top $end\n$var wire 1 # clk\n$var wire 1 ! d $end   line 3: expected $end, found `$var`
$upscope $end                                             line 1: $upscope without a matching $scope
$scope module top $end\n$enddefinitions $end              line 2: scope `top` is still open at $enddefinitions
$date today\n                                             line 1: unexpected end of input, expected $end
#0                                                        line 1: expected a declaration command, found `#0`
```

## Run it by hand

```sh
cargo test --test stage2_header
cargo test                        # every stage so far, as learn check does
```

An `examples/header.rs` that prints `{:#?}` of `waves::header::Header::parse(&text)` for a path
argument shows the whole model; try it on both fixtures and on a header you break on purpose.

## When it goes wrong

- **E0277 "`?` couldn't convert the error to `ParseError`".** `?` on a `ParseIntError` inside a
  function returning `ParseError` has no `From` to use, and shouldn't: it can't know the line.
  `.map_err(|e| ParseError { line: lexer.line(), kind: e.into() })?` adds it. `<leader>ce` explains.
- **E0499 / E0502 while building the tree.** You hold a `&mut` into the tree and push at the same
  time. Keep open scopes on a stack and move each into its parent when it closes.
- **`stops_after_enddefinitions` fails.** The parser read one token past `$end`, or `Header::parse`
  checked for trailing input.
- **The wrong line.** `lexer.line()` is the *last token read*: take it right after the `next()` that
  found the problem, before reading on.
- `gra` on `impl Error for …` or `impl fmt::Display for …` fills in the missing methods; `K` on
  `.parse()` shows which `FromStr` it calls; `grd` on `ParseIntError` shows std's own error type.

## Go deeper

- Docs: `book/ch09-02-recoverable-errors-with-result.html` ("Propagating Errors", "The ? Operator
  Shortcut"), `std/error/trait.Error.html` ("Error source"), `std/convert/trait.From.html`,
  `std/str/trait.FromStr.html`, `reference/attributes/type_system.html` (`non_exhaustive`),
  `rust-by-example/error/multiple_error_types/wrap_error.html`, `std/num/type.NonZeroU32.html`.
- Code: `library/core/src/num/error.rs` under `$(rustc --print sysroot)/lib/rustlib/src/rust/`:
  `ParseIntError` wraps a `#[non_exhaustive] IntErrorKind`, the same split as yours. Once pinned:
  rust-vcd's `src/scope.rs` and `src/timescale.rs`, and wellen's `read_hierarchy` in `vcd.rs`.
- Stretch goals (not checked):
  1. Print the scope tree like `tree` does, with widths, from a recursive function over `&Scope`.
  2. Some writers attach the index to the name (`data[7:0]`); wellen's `extract_suffix_index`
     handles it. Split a trailing `[…]` off `name` into `index`.
  3. An extension trait `trait AtLine<T> { fn at(self, line: usize) -> Result<T, ParseError>; }`
     for `Result<T, ErrorKind>`, so `x.parse::<NonZeroU32>().map_err(ErrorKind::from).at(line)?`
     reads left to right.
