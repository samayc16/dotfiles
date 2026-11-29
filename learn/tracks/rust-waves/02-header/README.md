# Stage 2 · The header and its errors

At the end of this stage `Header::parse(&text)` turns a dump's declarations into a scope tree, a list of variables (path, width, kind, id code) and a timescale. Or it returns an error that says what is wrong and on which line.

## Where this shows up for real

The header is the design hierarchy as the simulator saw it. `$scope module tb` / `$scope module dut` is the instance tree, and each `$var` is a net or variable with its width and id code.

Every tool needs three things from it: the path-to-id map (to find `tb.dut.count`), the widths (to extend short values in stage 3) and the timescale (to turn `#25000` into 25 ns).

It also records aliasing. In the Icarus fixture `tb.clk` and `tb.dut.clk` are one net, so both have id `%` and the body changes it once. Icarus gives `tb.count` and `tb.dut.count` different ids, while Verilator gives both `%`.

The error side matters as much. "parse error" on a 2 GB file is useless; `line 41: expected $end, found $var` is something you can act on (`sed -n 41p dump.vcd`).

In Rust, errors are values: an enum the caller can `match` on, `Display` for people, `source()` for the cause underneath, and `From` so that `?` converts as it propagates.

The design splits *what* went wrong (`ErrorKind`) from *where* (`ParseError { line, kind }`). The code that parses a width has no idea which line it is on; the loop driving the lexer does.

Simulators also extend the format: `$scope interface`, `$var logic`, GTKWave's `$attrbegin … $end`. A reader that rejects them can't open real dumps. The rule here is strict about structure and lenient about vocabulary: unknown types are kept as `Other("logic")`, and unknown commands are skipped.

## What you'll learn

- **A custom error type**: `Display`, `std::error::Error` and `source()`, and why each layer prints its cause or returns it from `source()`, never both.
- **`?` with `From`**: `ParseIntError` and your own `TimescaleError` become an `ErrorKind` automatically, and `map_err` adds the line at the boundary.
- **`FromStr` for your own type**: `"10 ns".parse::<Timescale>()`.
- **`#[non_exhaustive]`**: an enum that will grow (stage 3 adds variants) without breaking its users.
- **A tree built with a stack** of owned nodes, instead of parent pointers.
- **One iterator, many functions**: passing `&mut Lexer` around.

## Concepts, worked through

### An error type in two layers

`DelayError` below is the *kind*: what went wrong in one string. `ConfigError` adds the line, which only the loop knows.

`impl From<ParseIntError> for DelayError` is what lets `?` convert: on an `Err(e)`, `?` returns `Err(From::from(e))`.

There is no `From<DelayError> for ConfigError`, because it couldn't know the line. `map_err` adds the line where it is known.

`source()` exposes the error underneath, so a reporter can print the whole chain, as `main` does (and as your `report()` will).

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
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            DelayError::Number(_) => {
                write!(f, "bad number")
            }
            DelayError::Unit(u) => {
                write!(f, "unknown unit `{u}`")
            }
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
    let split = s
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(s.len());
    // ParseIntError -> DelayError, through From:
    let n: u64 = s[..split].parse()?;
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
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.kind)
    }
}

impl Error for ConfigError {
    // Display already printed `kind`, so the chain
    // goes on with *its* cause.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.kind.source()
    }
}

fn total(config: &str) -> Result<u64, ConfigError> {
    let mut sum = 0;
    for (i, line) in config.lines().enumerate() {
        // `millis` can't know the line: add it here.
        sum += millis(line).map_err(|kind| {
            ConfigError { line: i + 1, kind }
        })?;
    }
    Ok(sum)
}

fn main() {
    println!("{:?}", total("250ms\n3 s"));
    for bad in
        ["250ms\n3 parsecs", "1s\n99999999999999999999ms"]
    {
        let err = total(bad).unwrap_err();
        let (mut msg, mut cause) =
            (err.to_string(), err.source());
        while let Some(e) = cause {
            msg = format!("{msg}: {e}");
            cause = e.source();
        }
        println!("{msg}");
    }
}
```

```text
Ok(3250)
line 2: unknown unit `parsecs`
line 2: bad number: number too large to fit in
  target type
```

(The last line is one line, wrapped here.) Now make `ConfigError::source` return `Some(&self.kind)`. The second line becomes ``line 2: unknown unit `parsecs`: unknown unit `parsecs` ``: the cause is printed twice.

That is the rule: each layer either prints its cause in `Display` or returns it from `source()`, not both. `ConfigError`'s `Display` already includes the kind, so its `source()` skips straight to the kind's own cause.

`FromStr` is the same pattern under a fixed name: `impl FromStr for Timescale { type Err = TimescaleError; … }`, and then `"1ns".parse::<Timescale>()` calls it.

### An enum that will grow

Stage 3 adds variants to `ErrorKind` (bad values, unknown ids). Any crate that matches on it exhaustively would stop compiling, and each `tests/` file is a separate crate that uses yours from outside.

`#[non_exhaustive]` on the enum makes the compiler demand a `_ =>` arm *outside* your crate, so adding a variant is never a breaking change. Inside your crate nothing changes. std does the same for `std::num::IntErrorKind` and `std::io::ErrorKind`.

### A tree from push and pop

`$scope` / `$upscope` is a push/pop protocol. The natural Rust way to build the tree is a stack of owned, unfinished nodes.

Holding a `&mut` to the current node while also pushing children into the tree fights the borrow checker; a stack doesn't. When a node closes, it moves into its parent.

```rust
#[derive(Debug, Default)]
struct Dir {
    name: String,
    files: Vec<String>,
    dirs: Vec<Dir>,
}

fn build(script: &str) -> Result<Dir, String> {
    // Open directories, innermost last. Each is
    // owned by the stack until it closes, then moves
    // into its parent: no parent pointers, no `&mut`
    // into the tree.
    let mut open = vec![Dir {
        name: "/".into(),
        ..Dir::default()
    }];
    for line in script.lines() {
        match line
            .split_whitespace()
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["cd", ".."] if open.len() > 1 => {
                let done = open.pop().unwrap();
                open.last_mut().unwrap().dirs.push(done);
            }
            ["cd", name] if *name != ".." => {
                open.push(Dir {
                    name: name.to_string(),
                    ..Dir::default()
                })
            }
            ["file", name] => open
                .last_mut()
                .unwrap()
                .files
                .push(name.to_string()),
            _ => {
                return Err(format!(
                    "can't do `{line}` here"
                ));
            }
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
    let script =
        "file a.txt\ncd src\nfile main.rs\ncd ..\ncd docs";
    let root = build(script).unwrap();
    println!("{}: {:?}", root.name, root.files);
    for d in &root.dirs {
        println!("{}{}: {:?}", root.name, d.name, d.files);
    }
    println!("{:?}", build("cd .."));
}
```

```text
/: ["a.txt"]
/src: ["main.rs"]
/docs: []
Err("can't do `cd ..` here")
```

Slice patterns (`["cd", name]`) check the length and the literal words at once. The guard `if open.len() > 1` refuses to pop the root.

For VCD, the stack holds open `Scope`s, and at `$enddefinitions` it must be empty.

### One lexer, many functions

`parse_header` takes `&mut Lexer`, so it can stop right after `$enddefinitions $end` and leave the lexer on the first body token for stage 3.

Helpers such as `expect_end(lexer)` and `next_word(lexer, "a width")` take the same `&mut`, so each carries on where the last one stopped.

Adapters work the same way. `take_while` consumes the iterator it's called on, but `&mut I` is itself an iterator. So `lexer.by_ref().take_while(…)` uses up only the borrow, and the lexer (with its `line()`) is still yours afterwards.

### A width that can't be zero

`"0".parse::<NonZeroU32>()` fails with a `ParseIntError` ("number would be zero for non-zero type"). So a zero width and a non-number width share one error type, and one `From` impl covers both.

## Your task

- **New files**: `src/error.rs` and `src/header.rs`.
- **`src/lib.rs`**: uncomment `pub mod error;` and `pub mod header;`. Until you do, every stage 2 check says so.
- **`impl Display for Token<'_>`**: errors quote the token they choke on. Its skeleton is at the end of `src/error.rs`; keep it there or move it to `src/lexer.rs`, but not both.

The starter files hold every type below in full, and `todo!()` bodies.

```rust
// src/error.rs
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub kind: ErrorKind,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    UnexpectedEof { expected: &'static str },
    Unexpected {
        found: String,
        expected: &'static str,
    },
    BadWidth(std::num::ParseIntError),
    BadTimescale(crate::header::TimescaleError),
    UnbalancedUpscope,
    UnclosedScope(String),
}

// impl Display + Error for ErrorKind.
//   source(): the inner error of BadWidth and
//   BadTimescale, None otherwise.
// impl Display for ParseError: "line {line}: {kind}".
// impl Error for ParseError: source() is
//   kind.source().
// impl From<ParseIntError> for ErrorKind: BadWidth.
// impl From<TimescaleError> for ErrorKind:
//   BadTimescale.

/// The error, then each source, joined by ": ".
pub fn report(err: &dyn std::error::Error) -> String;
```

```rust
// src/header.rs: every type derives Debug, Clone,
// PartialEq and Eq; the small enums also Copy.
pub enum TimeUnit { S, Ms, Us, Ns, Ps, Fs }

impl TimeUnit {
    pub fn as_str(self) -> &'static str; // "ns"
    pub fn femtos(self) -> u128; // Ns: 1_000_000
}

// FromStr (Err = TimescaleError), Display: "10ns"
pub struct Timescale {
    pub magnitude: u32,
    pub unit: TimeUnit,
}

// Display + Error
pub enum TimescaleError {
    Empty,
    Magnitude(String),
    Unit(String),
}

pub enum ScopeKind {
    Module, Task, Function, Begin, Fork,
    Other(String),
}

pub enum VarKind {
    Event, Integer, Parameter, Real, Realtime,
    Reg, Supply0, Supply1, Time, Tri, Triand,
    Trior, Trireg, Tri0, Tri1, Wand, Wire, Wor,
    Other(String),
}

impl ScopeKind {
    pub fn from_word(word: &str) -> ScopeKind;
}

impl VarKind {
    pub fn from_word(word: &str) -> VarKind;
    /// The word back: Wire -> "wire".
    pub fn name(&self) -> &str;
    /// Real and Realtime.
    pub fn is_real(&self) -> bool;
}

pub struct Var {
    pub kind: VarKind,
    pub width: u32,
    pub id: String,
    pub name: String,
    pub index: Option<String>,
    pub path: String,
}

pub struct Scope {
    pub kind: ScopeKind,
    pub name: String,
    /// Positions in Header::vars.
    pub vars: Vec<usize>,
    pub scopes: Vec<Scope>,
}

#[derive(Default)]
pub struct Header {
    pub date: Option<String>,
    pub version: Option<String>,
    pub timescale: Option<Timescale>,
    pub comments: Vec<String>,
    pub scopes: Vec<Scope>,
    pub vars: Vec<Var>,
}

pub fn parse_header(
    lexer: &mut Lexer<'_>,
) -> Result<Header, ParseError>;

impl Header {
    /// parse_header(&mut Lexer::new(src))
    pub fn parse(src: &str) -> Result<Header, ParseError>;
}
```

The rules:

1. **Where it stops**: `parse_header` reads commands until `$enddefinitions $end` and returns, leaving the lexer just past that `$end`.
2. **`$date`, `$version`, `$comment`**: the `Text` up to `$end`, or `""` if there is none. A later `$date` or `$version` replaces the earlier one; comments are kept in order.
3. **`$timescale`**: its words joined without spaces (`1 ns` becomes `1ns`), then parsed with `Timescale::from_str`.
4. **`Timescale::from_str`**: trim; read the digits, which must be `1`, `10` or `100` (else `Magnitude(digits)`, possibly empty); skip spaces; read the unit, one of `s ms us ns ps fs` (else `Unit(rest)`). An empty string is `Empty`.
5. **Scopes**: `$scope kind name $end` opens a scope. `$upscope $end` closes the innermost one; with none open it is `UnbalancedUpscope`. `$enddefinitions $end` with a scope still open is `UnclosedScope(innermost name)`.
6. **`$var kind width id name [index…] $end`**: `width` is parsed as `NonZeroU32`, so a non-number or `0` is `BadWidth`. Any words after `name`, joined without spaces, are the `index`; they must form `[…]`, else `Unexpected { found: first extra word, expected: "$end" }`.
7. **Paths**: `path` is the open scopes' names and `name`, joined with `.`; a var outside any scope has just `name`. Vars are kept in file order, and the innermost open scope lists each var's position in `vars`.
8. **Everything else**: an unknown keyword is skipped up to its `$end`. Any other token at the top level (`#0`, `1!`, `$dumpvars`, a stray `$end`) is `Unexpected { found: token, expected: "a declaration command" }`.
9. **Missing words**: `Unexpected` if a token is in the wrong place, `UnexpectedEof` if the input ended. `expected` is one of `"a scope type"`, `"a scope name"`, `"a var type"`, `"a width"`, `"an id code"`, `"a reference name"`, `"$end"`, `"$enddefinitions"`.
10. **Lines**: `line` is `lexer.line()` when the error is found: the token in `found`, the last token for `UnexpectedEof`, the width word for `BadWidth`, and the `$timescale` keyword for `BadTimescale`.
11. **Token display**: as written, `$var`, `wire`, `#5`, `1!`, `b10 $`, `r0.5 (`; `Text` and `Word` as they are.

The messages, printed after `line N: ` for a `ParseError`:

- **`UnexpectedEof { expected }`**: `unexpected end of input, expected {expected}`
- **`Unexpected { found, expected }`**: ``expected {expected}, found `{found}` ``
- **`BadWidth(_)`**: `bad $var width`
- **`BadTimescale(_)`**: `bad $timescale`
- **`UnbalancedUpscope`**: `$upscope without a matching $scope`
- **`UnclosedScope(name)`**: ``scope `{name}` is still open at $enddefinitions``
- **`TimescaleError::Empty`**: `no time given`
- **`TimescaleError::Magnitude(m)`**: ``magnitude must be 1, 10 or 100, found `{m}` ``
- **`TimescaleError::Unit(u)`**: ``unknown time unit `{u}` ``

An example. This header:

```text
$scope module top $end
$var wire x # clk $end
```

gives this error, which prints as `line 2: bad $var width`:

```text
ParseError {
    line: 2,
    kind: BadWidth(ParseIntError {
        kind: InvalidDigit,
    }),
}
```

`report()` on it gives the whole chain: `line 2: bad $var width: invalid digit found in string`.

The stage 1 example parses to a `Header` with timescale `1ns` and two vars: `top.clk` (`wire`, 1 bit, id `#`) and `top.q` (`reg`, 4 bits, id `$`, index `[3:0]`). Both sit under one `Module` scope `top`, whose `vars` is `[0, 1]`.

## What the checks test

`tests/stage2_header.rs`. Stage 1's `tests/stage1_lexer.rs` runs too.

- **timescale_from_str**: `"1ps"`, `"10 ns"`, `" 100fs "` and `"1s"` parse; `"2ns"`, `"1 parsec"`, `""` and `"ns"` give the right `TimescaleError`; `Display` round-trips. A failure usually means trimming, or the magnitude check.
- **time_units**: `as_str` and `femtos` for all six units. A failure usually means a power of ten is off.
- **kinds**: every IEEE var and scope type; `logic` and `interface` as `Other`; `name()` round-trips; `is_real`. A failure usually means a missing match arm.
- **token_display**: `Display` of every `Token` variant. A failure usually means `Vector` lost its space.
- **icarus_header**: date, version, `1ps`, all 14 vars in order (path, width, kind, id, index), the tree `tb { dut }`, and the `%` alias. A failure usually means the path was built from the wrong scopes.
- **verilator_header**: a one-line `$timescale`, indented lines, a `real` of width 64, and `tb.count` and `tb.dut.count` both on `%`.
- **lenient**: `$scope interface`, `$var logic`, a skipped `$attrbegin … $end`, an index split as `[7` `:` `0]`, a var outside any scope, two comments kept in order, and an empty `$date` as `""`. A failure usually means an extension was rejected.
- **errors**: the ten bad headers below, each with its exact `line`, `kind` and `to_string()`. A failure usually means the line was taken at the wrong moment.
- **error_chain**: `source()` is `Some` for `BadWidth` and `BadTimescale` only, and `report()` gives the expected strings. A failure usually means `Display` repeats the cause.
- **stops_after_enddefinitions**: the next token after `parse_header` is the first body token, on the right line. A failure usually means one token too many was read.

The ten `errors` cases. Each input is followed by `=>` and its `to_string()`:

```text
$scope module top $end
$var wire x # clk $end
=> line 2: bad $var width

$var wire 0 # clk $end
=> line 1: bad $var width

$timescale 2ns $end
=> line 1: bad $timescale

$timescale 1 parsec $end
=> line 1: bad $timescale

$scope module $end
=> line 1: expected a scope name, found `$end`

$scope module top $end
$var wire 1 # clk
$var wire 1 ! d $end
=> line 3: expected $end, found `$var`

$upscope $end
=> line 1: $upscope without a matching $scope

$scope module top $end
$enddefinitions $end
=> line 2: scope `top` is still open at
   $enddefinitions

$date today
=> line 1: unexpected end of input, expected $end

#0
=> line 1: expected a declaration command,
   found `#0`
```

## Run it by hand

```sh
cargo test --test stage2_header
cargo test   # every stage so far, as learn check
```

An `examples/header.rs` prints the whole model, or the error chain:

```rust
use waves::header::Header;

fn main() {
    let path = std::env::args().nth(1).expect("FILE");
    let src = std::fs::read_to_string(path).unwrap();
    match Header::parse(&src) {
        Ok(header) => println!("{header:#?}"),
        Err(e) => println!("{}", waves::error::report(&e)),
    }
}
```

Try it on both fixtures, and on a header you break on purpose:

```sh
cargo run -q --example header -- \
  tests/data/icarus_counter.vcd
```

## When it goes wrong

- **E0277, "`?` couldn't convert the error to `ParseError`"**: `?` on a `ParseIntError` in a function that returns `ParseError` has no `From` to use, and shouldn't have one, since it can't know the line. Add it with `.map_err(|e| ParseError { line: lexer.line(), kind: e.into() })?`. `<leader>ce` explains the error code.
- **E0499 or E0502 while building the tree**: you hold a `&mut` into the tree and push at the same time. Keep the open scopes on a stack and move each into its parent when it closes.
- **`stops_after_enddefinitions` fails**: the parser read one token past `$end`, or `Header::parse` checked for trailing input.
- **The wrong line**: `lexer.line()` is the *last token read*. Take it right after the `next()` that found the problem, before reading on.
- **Writing the trait impls**: `gra` on `impl Error for …` or `impl fmt::Display for …` fills in the missing methods. `K` on `.parse()` shows which `FromStr` it calls. `grd` on `ParseIntError` shows std's own error type.

## Go deeper

Docs, under the rustup doc root (`learn docs rust`):

```text
book/ch09-02-recoverable-errors-with-result.html
  sections "Propagating Errors",
  "The ? Operator Shortcut"
std/error/trait.Error.html
  section "Error source"
std/convert/trait.From.html
std/str/trait.FromStr.html
reference/attributes/type_system.html
  (non_exhaustive)
rust-by-example/error/multiple_error_types/
  wrap_error.html
std/num/type.NonZeroU32.html
```

Real code. std's `ParseIntError` wraps a `#[non_exhaustive] IntErrorKind`, the same split as yours:

```text
$(rustc --print sysroot)/lib/rustlib/src/rust/
  library/core/src/num/error.rs
```

Once `learn/fetch.sh` fetches them (see PLAN.md): rust-vcd's scope and timescale types, and wellen's header reader (`read_hierarchy`):

```text
rust-vcd/src/scope.rs
rust-vcd/src/timescale.rs
wellen/wellen/src/vcd.rs
```

Stretch goals, not checked:

1. Print the scope tree the way `tree` does, with widths, from a recursive function over `&Scope`.
2. Some writers attach the index to the name (`data[7:0]`); wellen's `extract_suffix_index` handles that. Split a trailing `[…]` off `name` into `index`.
3. Write an extension trait `AtLine<T>` with `fn at(self, line: usize) -> Result<T, ParseError>` for `Result<T, ErrorKind>`, so a width parse reads left to right: `w.parse::<NonZeroU32>().map_err(ErrorKind::from).at(line)?`.
