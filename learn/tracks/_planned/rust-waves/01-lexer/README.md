# Stage 1 · The lexer: a zero-copy VCD tokenizer

At the end of this stage `Lexer::new(&text)` turns a real Icarus or Verilator dump into tokens that
point into the text instead of copying it, each with the line it came from.

## Where this shows up for real

VCD is the format every simulator can write: Icarus with `$dumpvars`, Verilator with `--trace`, and
VCS, Xcelium and Questa as well. It is plain text, so regression scripts grep it for an error flag,
and it grows fast: one test on a large design can dump gigabytes. Waveform viewers (GTKWave, Surfer)
and every script that answers "did `irq` ever rise?" start the same way, by cutting the text into
tokens. Almost every token is tiny (an id code is one to four bytes), so building a `String` for
each would cost more than reading it. A Rust lexer can hand out `&str` slices of the input instead,
and the borrow checker proves that no slice outlives the text it points into.

A loop over `split_whitespace()` gets most of the way, and then the two real dumps in `tests/data`
break it. First, `$comment`, `$date` and `$version` hold free text, and a comment may well contain
`#5`. Second, an id code can be any printable ASCII character: both dumps contain
`$var wire 8 $ count [7:0] $end`, a signal whose id is `$`. In the body the same characters mean a
keyword (`$end`), a time (`#5`) or a value change (`0!`). So the lexer needs a mode, the way a
protocol monitor decodes the same bits differently depending on its state. It also counts lines,
because every error message from stage 2 on needs one.

## What you'll learn

- **Types that borrow** (`Token<'a>`, `Lexer<'a>`): tokens are views into the input; lexing
  allocates nothing.
- **`impl<'a> Iterator for Lexer<'a>`** with `Item = Token<'a>`: items borrow the *input*, not the
  lexer, so they stay valid after the lexer is gone.
- **Bytes vs chars**: scan `as_bytes()`, and slice the `&str` only where a char boundary is certain.
- **A mode enum**: a lexer is a small state machine whose state can be saved and resumed.
- **`Copy` enums, `FusedIterator`**, and a std parsing gotcha (`"+5"` is a valid `u64`).

## Concepts, worked through

### A lexer that borrows its input

A struct holding a reference needs a lifetime parameter: `struct Lex<'a> { src: &'a str, … }` says
"a `Lex` can't outlive the string it reads". The key line is the `Iterator` impl: `type Item =
Tok<'a>` ties each token to that same `'a`, the input, rather than to the `&mut self` that `next`
borrows for one call. So `tokens()` below can return tokens after the lexer that made them is
dropped. Every field of `Tok` is `Copy` (`&str` is), so `Tok` derives `Copy` and moves around like
an integer. `take_while` returns `&'a str` because it slices `self.src`, which is an `&'a str`;
slicing a borrowed string gives a borrow of the same string, not of `self`. The `text_mode` flag is
the state machine: after `echo`, the rest of the line is one token, the way the rest of a `$comment`
is.

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok<'a> {
    Word(&'a str),
    Text(&'a str), // the rest of the line after `echo`
}

struct Lex<'a> {
    src: &'a str,
    pos: usize,
    text_mode: bool,
}

impl<'a> Lex<'a> {
    /// Skips bytes while `keep` holds and returns what it skipped, as a slice of `src`.
    fn take_while(&mut self, keep: impl Fn(u8) -> bool) -> &'a str {
        let start = self.pos;
        while self.pos < self.src.len() && keep(self.src.as_bytes()[self.pos]) {
            self.pos += 1;
        }
        &self.src[start..self.pos]
    }
}

impl<'a> Iterator for Lex<'a> {
    type Item = Tok<'a>;

    fn next(&mut self) -> Option<Tok<'a>> {
        if std::mem::take(&mut self.text_mode) {
            self.take_while(|b| b == b' ' || b == b'\t');
            return Some(Tok::Text(self.take_while(|b| b != b'\n').trim_end()));
        }
        self.take_while(|b| b.is_ascii_whitespace());
        let word = self.take_while(|b| !b.is_ascii_whitespace());
        self.text_mode = word == "echo";
        (!word.is_empty()).then_some(Tok::Word(word))
    }
}

// Compiles only because the tokens borrow `src`, not the lexer, which is dropped in here.
fn tokens(src: &str) -> Vec<Tok<'_>> {
    Lex { src, pos: 0, text_mode: false }.collect()
}

fn main() {
    let src = String::from("repeat 3\n  echo héllo,  world  \nstop");
    println!("{:?}", tokens(&src));
}
```

```
[Word("repeat"), Word("3"), Word("echo"), Text("héllo,  world"), Word("stop")]
```

Line numbers fit the same shape: count `\n` bytes inside `take_while`, and record the count when a
token starts. `std::mem::take` returns a value and leaves its default behind (`false` here), which
reads and clears the flag in one step. When you print tokens with `while let Some(t) = lx.next()`,
note that `for t in lx` would move the lexer into the loop, and then `lx.line()` is out of reach.

### Why the lifetime goes on the struct

Try the other design, an iterator that owns its text: `struct Lines { text: String, pos: usize }`
with `impl<'a> Iterator for Lines { type Item = &'a str; … }`. It fails with `error[E0207]: the
lifetime parameter 'a is not constrained by the impl trait, self type, or predicates`. `next` gets a
fresh, short borrow of `self` on every call and `Item` can't name it: an iterator that lends out
pieces of *itself* is not something `Iterator` can express. Borrow the input from outside instead
(`Lexer<'a>` holding `&'a str`), and every item can carry `'a`.

### Bytes, chars and where you may slice

A `&str` is UTF-8, and `s[a..b]` panics unless both ends are char boundaries:

```rust
fn main() {
    let s = "héllo";
    println!("{} bytes, {} chars, boundary at 2: {}", s.len(), s.chars().count(), s.is_char_boundary(2));
    let _first = &s[0..2]; // panics: byte 2 is inside 'é'
}
```

It prints `6 bytes, 5 chars, boundary at 2: false`, then panics with `end byte index 2 is not a
char boundary; it is inside 'é' (bytes 1..3 of string)`. Everything structural in VCD is ASCII, so scan `src.as_bytes()` and slice at the positions you
stopped on. In UTF-8 every byte of a multi-byte character is 0x80 or above, so an ASCII byte is
never inside one: a position at, or just after, an ASCII byte is always a boundary, and a comment
holding `é` passes through intact. Scanning bytes also skips UTF-8 decoding, which `chars()` does.

### Three gotchas

- `"+5".parse::<u64>()` is `Ok(5)`. `#+5` is not a VCD time: check the text after `#` is all ASCII
  digits before parsing, and treat an overflow as a plain word rather than panicking.
- `u8::is_ascii_whitespace` is space, `\t`, `\n`, form feed and `\r`. `\r\n` files need no special
  case, since lines are counted at `\n`.
- `$end` must be a whole word: `$enddefinitions` starts with `$end`, so searching a comment for the
  substring `$end` cuts short a comment that mentions `$enddefinitions`.

## Your task

Write `src/lexer.rs`. `src/lib.rs` already has `pub mod lexer;`; each later stage adds a line.
Don't edit `Cargo.toml`, `tests/` or `tests/data/` (`learn check` uses its own copies).

```rust
// src/lexer.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    Comment, Date, Version, Timescale, Scope, Upscope, Var, EndDefinitions,
    DumpVars, DumpAll, DumpOn, DumpOff, End,
}
impl Keyword {
    pub fn from_word(word: &str) -> Option<Keyword>; // "$var" -> Some(Var); "var", "$END" -> None
    pub fn as_str(self) -> &'static str;              // Var -> "$var"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Top, Words, Text }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token<'a> {
    Keyword(Keyword),                      // a known $keyword
    UnknownKeyword(&'a str),               // another $word outside a command, e.g. "$attrbegin"
    Text(&'a str),                         // trimmed body of $comment, $date or $version
    Word(&'a str),                         // a word inside a command, or anything unclassifiable
    Time(u64),                             // #120
    Scalar { value: char, id: &'a str },   // 0!   X#
    Vector { bits: &'a str, id: &'a str }, // b10x1 $   (bits without the b)
    Real { value: &'a str, id: &'a str },  // r0.5 )    (number without the r)
}

pub struct Lexer<'a> { /* private */ }
impl<'a> Lexer<'a> {
    pub fn new(src: &'a str) -> Lexer<'a>;                             // resume(src, Mode::Top, 1)
    pub fn resume(src: &'a str, mode: Mode, line: usize) -> Lexer<'a>; // src starts on `line`
    pub fn line(&self) -> usize;   // line the last returned token started on
    pub fn mode(&self) -> Mode;    // mode the next token will be read in
    pub fn rest(&self) -> &'a str; // input not consumed yet
}
impl<'a> Iterator for Lexer<'a> { type Item = Token<'a>; /* fn next */ }
impl std::iter::FusedIterator for Lexer<'_> {}
```

1. Words are separated by ASCII whitespace. Lines are counted at `\n`, starting from `line`.
2. **Top mode**, a word starting with `$`: `Keyword(k)` if `from_word` knows it, else
   `UnknownKeyword`. Afterwards the mode is `Text` for `$comment`, `$date`, `$version`; `Words` for
   `$timescale`, `$scope`, `$upscope`, `$var`, `$enddefinitions` and unknown keywords; `Top` for
   `$dumpvars`, `$dumpall`, `$dumpon`, `$dumpoff`, `$end`.
3. **Top mode**, other words, by first character:
   - `#` and one or more ASCII digits that fit a `u64`: `Time`. Otherwise (`#`, `#x`, `#+5`, an
     overflow): `Word`.
   - `0 1 x X z Z` and at least one more character: `Scalar { value, id }`, value as written.
   - `b`/`B`: `Vector { bits: rest of the word (may be empty), id: the next word }`, even if that
     is on the next line; `r`/`R`: `Real` the same way. No next word: `Word`. The lexer doesn't
     check bits or numbers (stage 3 does).
   - anything else (`2!`, `1`, `hello`): `Word`.
4. **Words mode**: `$end` is `Keyword(End)` and returns to `Top`. Any other word is a `Word`, even
   `$`, `#5`, `0!`, `$end2` or `$var`.
5. **Text mode**: the text runs to the first `$end` followed by whitespace or the end of input.
   Emit `Text(trimmed)` unless empty; that `$end` then lexes as `Keyword(End)` in `Top`. With no
   such `$end`, the rest of the input is the `Text` and the mode stays `Text`.
6. `line()` is the line of the token's first byte (the `b`/`r` word for `Vector`/`Real`). After
   `next()` returns `None`, it keeps the last token's line.
7. Every `&str` in a token is a slice of `src`. After the first `None`, `next()` always returns
   `None`.

The example the `header_tokens` check uses, with each line's tokens:

```
 1  $timescale 1ns $end             Keyword(Timescale) Word("1ns") Keyword(End)
 2  $scope module top $end          Keyword(Scope) Word("module") Word("top") Keyword(End)
 3  $var wire 1 # clk $end          Keyword(Var) Word("wire") Word("1") Word("#") Word("clk") Keyword(End)
 4  $var reg 4 $ q [3:0] $end       Keyword(Var) Word("reg") Word("4") Word("$") Word("q") Word("[3:0]") Keyword(End)
 5  $upscope $end                   Keyword(Upscope) Keyword(End)
 6  $enddefinitions $end            Keyword(EndDefinitions) Keyword(End)
 7  $comment #5 is not a time $end  Keyword(Comment) Text("#5 is not a time") Keyword(End)
 8  #0                              Time(0)
 9  $dumpvars                       Keyword(DumpVars)
10  0#                              Scalar { value: '0', id: "#" }
11  bxx01 $                         Vector { bits: "xx01", id: "$" }
12  $end                            Keyword(End)
13  #5                              Time(5)
14  1#                              Scalar { value: '1', id: "#" }
```

## What the checks test

`tests/stage1_lexer.rs`. This is the first stage, so these are all the checks there are.

| check | what it verifies | a failure usually means |
|---|---|---|
| `keywords_round_trip` | `from_word(k.as_str()) == Some(k)` for all 13; `"$foo"`, `"var"`, `"$END"` are `None` | a typo in one arm |
| `header_tokens` | the example above, token for token and line for line | the mode after a keyword |
| `ids_that_look_like_tokens` | `$`, `#`, `#5`, `0!`, `$end2` as `$var` id codes are `Word`s | classifying without the mode |
| `body_tokens` | the six scalar characters, vectors and reals, an id on the next line, a `$dumpvars … $end` block | `b`/`r` and the id read as two tokens |
| `text_blocks` | `$comment see $enddefinitions below $end`; a three-line `$date`; `$comment $end` gives no `Text`; a comment holding `#5 b1 !` | substring match for `$end`; an empty `Text` |
| `malformed_words` | `#`, `#x`, `#+5`, `#99999999999999999999`, `1`, `2!`, a final `b1010` without id: all `Word` | `parse()` accepting `+`; an overflow panic |
| `line_numbers` | `line()` after each token of the example, of a `\r\n` file and a multi-line comment, and after `None` | counting lines only between tokens |
| `resume` | `resume("tail of it $end #5 1!", Mode::Text, 40)`: `Text("tail of it")` on line 40, then `End`, `Time(5)`, `Scalar`; `mode()` after each | `resume` ignoring its arguments |
| `rest` | after the `$end` of `$enddefinitions $end #0 1!`, `rest()` is `" #0 1!"` | `pos` not past the token |
| `zero_copy` | every `&str` in every token of both fixtures lies inside the input (`as_ptr_range`) | building `String`s or returning literals |
| `tokens_outlive_the_lexer` | `fn ids(src: &str) -> Vec<&str>` built on `Lexer::new(src)` compiles and works | `Item` tied to `&self` |
| `fused` | three more `next()` calls after `None` are `None` | a mode switch restarting the scan |
| `real_dumps` | both fixtures: no `UnknownKeyword`, no `Word` outside commands, the expected count of each token kind | a rule only real simulator output hits |

## Run it by hand

```sh
cd ~/learn/workspace/rust-waves
cargo test --test stage1_lexer
cargo test --test stage1_lexer -- line_numbers --nocapture   # one check, with its output
```

`cargo` is on `PATH` in an interactive shell. In scripts, prepend rustup's proxies:
`PATH="/opt/homebrew/opt/rustup/bin:$PATH" cargo …` (`rustup run stable cargo test` fails here:
cargo then can't find `rustc`).

To see real tokens, add `examples/lex.rs` (examples are yours; the checks ignore them):

```rust
fn main() {
    let path = std::env::args().nth(1).expect("usage: lex FILE");
    let src = std::fs::read_to_string(path).unwrap();
    let mut lexer = waves::lexer::Lexer::new(&src);
    while let Some(tok) = lexer.next() {
        println!("{:>4}  {tok:?}", lexer.line());
    }
}
```

Run `cargo run -q --example lex -- tests/data/verilator_counter.vcd | less` next to the file, or the
waveform itself in `surfer tests/data/verilator_counter.vcd`. Both fixtures come from
`tests/data/counter.v`; `iverilog -g2012 -o target/sim tests/data/counter.v && vvp -n target/sim`
regenerates the Icarus one as `icarus.vcd` in the current directory.

## When it goes wrong

- **E0106 / E0207, a missing or unconstrained lifetime.** It goes on the struct and the impl:
  `impl<'a> Iterator for Lexer<'a>`. `<leader>ce` explains the code; `<leader>th` shows the
  lifetimes rust-analyzer inferred, which shows where a result got tied to `self`.
- **"byte index N is not a char boundary".** A slice end you didn't reach by stopping on an ASCII
  byte. `<leader>db` on the slice, `<leader>dn` to debug the failing check, then look at `pos`.
- **A check that never finishes.** Some path through `next` returns without moving `pos`. Break at
  the top of `next` and `<leader>dc` a few times.
- **`Time(5)` from `#+5`, or a `Keyword` for the id `$`.** See the gotchas; in Words mode only
  `$end` is special.
- **Lines off by one.** Record the line *after* skipping whitespace and *before* reading the word.
  `]d` walks the warnings; clippy's `misnamed_getters` fires if `fn line` returns a field of
  another name.
- `K` on `as_bytes` or `split_at` shows the docs; `grd` on `split_whitespace` jumps into std's code.

## Go deeper

- Docs (`learn docs rust`, or under `$(rustc --print sysroot)/share/doc/rust/html/`):
  `book/ch10-03-lifetime-syntax.html` ("In Struct Definitions"), `book/ch13-02-iterators.html`,
  `book/ch08-02-strings.html` ("Slicing Strings", "Iterating Over Strings"),
  `rust-by-example/scope/lifetime/struct.html`, `reference/lifetime-elision.html`,
  `std/iter/trait.FusedIterator.html`. `rustup doc std::str` opens the `str` module.
- Code: std's `SplitWhitespace` and `Split` in
  `$(rustc --print sysroot)/lib/rustlib/src/rust/library/core/src/str/iter.rs` (`grd` on
  `split_whitespace`): a borrowed `&'a str` plus a position, like yours. Once the build-out pins
  them under `~/learn/projects/rust/`: rust-vcd's `src/parser.rs` (a streaming parser that
  allocates per command) and wellen's `wellen/src/vcd.rs` (`read_command`, `parse_body`: bytes and a
  small state enum).
- Stretch goals (not checked):
  1. Lex `&[u8]` instead of `&str`, and measure it on a big dump (stage 6 has a generator).
  2. Some writers emit string values as `s<text> id`, an extension wellen accepts: add
     `Token::String`.
  3. Wrap the lexer in `Peekable` and see why `line()` is out of reach. What would a `peek` on
     `Lexer` itself need to store?
