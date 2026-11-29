# Stage 1 · A zero-copy VCD lexer

At the end of this stage `Lexer::new(&text)` turns a real Icarus or Verilator dump into tokens that point into the text instead of copying it, each with the line it came from.

## Where this shows up for real

VCD is the format every simulator can write: Icarus with `$dumpvars`, Verilator with `--trace`, and VCS, Xcelium and Questa too. It is plain text, so regression scripts grep it for an error flag, and it grows fast: one test on a large design can dump gigabytes.

Waveform viewers (GTKWave, Surfer) and every script that asks "did `irq` ever rise?" start the same way, by cutting the text into tokens. Almost every token is tiny (an id code is one to four bytes), so a `String` per token would cost more than reading it. A Rust lexer can hand out `&str` slices of the input instead, and the borrow checker proves no slice outlives the text it points into.

A loop over `split_whitespace()` gets most of the way, and then the two real dumps in `tests/data` break it. `$comment`, `$date` and `$version` hold free text, and a comment may well contain `#5`. And an id code can be any printable ASCII character: both dumps declare `$var wire 8 $ count [7:0] $end`, a signal whose id is `$`.

In the body the same characters mean a keyword (`$end`), a time (`#5`) or a value change (`0!`). So the lexer needs a mode, the way a protocol monitor decodes the same bits differently in different states. It also counts lines, because every error message from stage 2 on needs one.

## What you'll learn

- **Types that borrow** (`Token<'a>`, `Lexer<'a>`): tokens are views into the input, so lexing allocates nothing.
- **A borrowed `Item`**: `impl<'a> Iterator for Lexer<'a>` with `Item = Token<'a>` ties tokens to the input, not the lexer, so they outlive it.
- **Bytes vs chars**: scan `as_bytes()` and slice the `&str` only where a char boundary is certain.
- **A mode enum**: a lexer is a small state machine, and its state can be saved and resumed.
- **`Copy` enums and `FusedIterator`**, plus a std gotcha: `"+5"` parses as a `u64`.

## Concepts, worked through

### A lexer that borrows its input

A struct holding a reference needs a lifetime parameter. `struct Lex<'a> { src: &'a str, … }` says "a `Lex` can't outlive the string it reads".

The key line is `type Item = Tok<'a>`. It ties each token to the same `'a`, the input, and not to the `&mut self` that `next` borrows for one call. That is why `tokens()` below can return tokens after the lexer that made them is dropped.

`take_while` returns `&'a str` because it slices `self.src`, which is an `&'a str`. Slicing a borrowed string gives a borrow of that string, not of `self`.

Every field of `Tok` is `Copy` (`&str` is), so `Tok` derives `Copy` and moves around like an integer. The `text_mode` flag is the state machine: after `echo`, the rest of the line is one token, the way the rest of a `$comment` is.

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
    /// Skips bytes while `keep` holds; returns them
    /// as a slice of `src`.
    fn take_while(
        &mut self,
        keep: impl Fn(u8) -> bool,
    ) -> &'a str {
        let start = self.pos;
        while self.pos < self.src.len()
            && keep(self.src.as_bytes()[self.pos])
        {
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
            return Some(Tok::Text(
                self.take_while(|b| b != b'\n').trim_end(),
            ));
        }
        self.take_while(|b| b.is_ascii_whitespace());
        let word =
            self.take_while(|b| !b.is_ascii_whitespace());
        self.text_mode = word == "echo";
        (!word.is_empty()).then_some(Tok::Word(word))
    }
}

// Compiles only because the tokens borrow `src`,
// not the lexer, which is dropped in here.
fn tokens(src: &str) -> Vec<Tok<'_>> {
    Lex {
        src,
        pos: 0,
        text_mode: false,
    }
    .collect()
}

fn main() {
    let src = String::from(
        "repeat 3\n  echo héllo,  world  \nstop",
    );
    println!("{:?}", tokens(&src));
}
```

```text
[Word("repeat"), Word("3"), Word("echo"),
 Text("héllo,  world"), Word("stop")]
```

(The output is one line; it is wrapped here.) Line numbers fit the same shape: count `\n` bytes in `take_while`, and record the count when a token starts.

`std::mem::take` returns a value and leaves its default behind (`false` here), so it reads and clears the flag in one step.

To print tokens with their lines, loop with `while let Some(t) = lx.next()`. A `for t in lx` loop moves the lexer into the loop, and then `lx.line()` is out of reach.

### Why the lifetime is on the struct

Try the other design, an iterator that owns its text:

```rust
// Does not compile: error[E0207]
struct Lines {
    text: String,
    pos: usize,
}

impl<'a> Iterator for Lines {
    type Item = &'a str;
    fn next(&mut self) -> Option<&'a str> {
        todo!()
    }
}
fn main() {}
```

The error reads: the lifetime parameter `'a` is not constrained by the impl trait, self type, or predicates.

`next` gets a fresh, short borrow of `self` on every call, and `Item` can't name it. An iterator that lends out pieces of *itself* is not something `Iterator` can express. Borrow the input from outside instead (`Lexer<'a>` holding `&'a str`), and every item can carry `'a`.

### Bytes, chars and slicing

A `&str` is UTF-8, and `s[a..b]` panics unless both ends are char boundaries:

```rust
fn main() {
    let s = "héllo";
    println!(
        "{} bytes, {} chars, boundary at 2: {}",
        s.len(),
        s.chars().count(),
        s.is_char_boundary(2)
    );
    let _first = &s[0..2]; // panics: byte 2 is inside 'é'
}
```

It prints `6 bytes, 5 chars, boundary at 2: false`, then panics: end byte index 2 is not a char boundary; it is inside 'é' (bytes 1..3 of string).

Everything structural in VCD is ASCII, so scan `src.as_bytes()` and slice at the positions you stopped on. In UTF-8 every byte of a multi-byte character is 0x80 or above, so an ASCII byte is never inside one.

A position at, or just after, an ASCII byte is therefore always a boundary, and a comment holding `é` passes through intact. Scanning bytes also skips the UTF-8 decoding that `chars()` does.

### Three gotchas

- **`"+5".parse::<u64>()` is `Ok(5)`**: `#+5` is not a VCD time. Check that the text after `#` is all ASCII digits before parsing, and treat an overflow as a plain word rather than panicking.
- **What counts as whitespace**: `u8::is_ascii_whitespace` is space, `\t`, `\n`, form feed and `\r`. `\r\n` files need no special case, since lines are counted at `\n`.
- **`$end` is a whole word**: `$enddefinitions` starts with `$end`, so searching a comment for the substring `$end` cuts short a comment that mentions `$enddefinitions`.

## Your task

Write `src/lexer.rs`. The starter has the types below, a working constructor (keep it or not) and `todo!()` bodies. `src/lib.rs` declares `pub mod lexer;`, and lists each later stage's modules as comments, to uncomment when you get there.

Don't edit `Cargo.toml`, `tests/` or `tests/data/`: `learn check` puts back its own copies.

```rust
// src/lexer.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    Comment, Date, Version, Timescale,
    Scope, Upscope, Var, EndDefinitions,
    DumpVars, DumpAll, DumpOn, DumpOff, End,
}

impl Keyword {
    /// "$var" -> Some(Var); "var", "$END" -> None
    pub fn from_word(word: &str) -> Option<Keyword>;
    /// Var -> "$var"
    pub fn as_str(self) -> &'static str;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode { Top, Words, Text }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token<'a> {
    /// A known `$keyword`.
    Keyword(Keyword),
    /// Another `$word` outside a command.
    UnknownKeyword(&'a str),
    /// The trimmed body of $comment/$date/$version.
    Text(&'a str),
    /// A word in a command, or anything unknown.
    Word(&'a str),
    /// `#120`
    Time(u64),
    /// `0!`, `X#`: the value as written.
    Scalar { value: char, id: &'a str },
    /// `b10x1 $`: the bits without the `b`.
    Vector { bits: &'a str, id: &'a str },
    /// `r0.5 )`: the number without the `r`.
    Real { value: &'a str, id: &'a str },
}

pub struct Lexer<'a> { /* private */ }

impl<'a> Lexer<'a> {
    /// Same as resume(src, Mode::Top, 1).
    pub fn new(src: &'a str) -> Lexer<'a>;
    /// Lexes `src`, whose first line is `line`.
    pub fn resume(
        src: &'a str,
        mode: Mode,
        line: usize,
    ) -> Lexer<'a>;
    /// The line the last token returned started on.
    pub fn line(&self) -> usize;
    /// The mode the next token will be read in.
    pub fn mode(&self) -> Mode;
    /// The input not consumed yet.
    pub fn rest(&self) -> &'a str;
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token<'a>;
    // fn next(&mut self) -> Option<Token<'a>>
}

impl std::iter::FusedIterator for Lexer<'_> {}
```

The rules:

1. Words are separated by ASCII whitespace. Lines are counted at `\n`, starting from `line`.
2. **Top mode, a word starting with `$`**: `Keyword(k)` if `from_word` knows it, else `UnknownKeyword`. The mode afterwards is `Text` for `$comment`, `$date` and `$version`; `Words` for `$timescale`, `$scope`, `$upscope`, `$var`, `$enddefinitions` and unknown keywords; `Top` for `$dumpvars`, `$dumpall`, `$dumpon`, `$dumpoff` and `$end`.
3. **Top mode, `#`**: `#` and one or more ASCII digits that fit a `u64` is a `Time`. Anything else (`#`, `#x`, `#+5`, an overflow) is a `Word`.
4. **Top mode, `0 1 x X z Z`** followed by at least one more character: `Scalar { value, id }`, with the value as written.
5. **Top mode, `b`/`B` or `r`/`R`**: `Vector { bits, id }` or `Real { value, id }`, where `bits`/`value` is the rest of the word (possibly empty) and `id` is the next word, even on the next line. With no next word, it is a `Word`. The lexer doesn't check the bits or the number; stage 3 does.
6. **Top mode, anything else** (`2!`, `1`, `hello`): `Word`.
7. **Words mode**: `$end` is `Keyword(End)` and returns to `Top`. Every other word is a `Word`, even `$`, `#5`, `0!`, `$end2` or `$var`.
8. **Text mode**: the text runs to the first `$end` that is a whole word, with whitespace (or the start or end of the input) on both sides. Emit `Text(trimmed)` unless it is empty; that `$end` then lexes as `Keyword(End)` in `Top`. With no such `$end`, the rest of the input is the `Text` and the mode stays `Text`.
9. **Lines**: `line()` is the line of the token's first byte (the `b`/`r` word for `Vector` and `Real`). After `next()` returns `None`, it keeps the last token's line.
10. **Zero-copy and fused**: every `&str` in a token is a slice of `src`. After the first `None`, `next()` always returns `None`.

The example the `header_tokens` check uses:

```text
$timescale 1ns $end
$scope module top $end
$var wire 1 # clk $end
$var reg 4 $ q [3:0] $end
$upscope $end
$enddefinitions $end
$comment #5 is not a time $end
#0
$dumpvars
0#
bxx01 $
$end
#5
1#
```

Each token, after the line it starts on:

```text
 1  Keyword(Timescale)
 1  Word("1ns")
 1  Keyword(End)
 2  Keyword(Scope)
 2  Word("module")
 2  Word("top")
 2  Keyword(End)
 3  Keyword(Var)
 3  Word("wire")
 3  Word("1")
 3  Word("#")
 3  Word("clk")
 3  Keyword(End)
 4  Keyword(Var)
 4  Word("reg")
 4  Word("4")
 4  Word("$")
 4  Word("q")
 4  Word("[3:0]")
 4  Keyword(End)
 5  Keyword(Upscope)
 5  Keyword(End)
 6  Keyword(EndDefinitions)
 6  Keyword(End)
 7  Keyword(Comment)
 7  Text("#5 is not a time")
 7  Keyword(End)
 8  Time(0)
 9  Keyword(DumpVars)
10  Scalar { value: '0', id: "#" }
11  Vector { bits: "xx01", id: "$" }
12  Keyword(End)
13  Time(5)
14  Scalar { value: '1', id: "#" }
```

## What the checks test

`tests/stage1_lexer.rs`. This is the first stage, so these are all the checks there are.

- **keywords_round_trip**: `from_word(k.as_str()) == Some(k)` for all 13 keywords, and `"$foo"`, `"var"` and `"$END"` give `None`. A failure usually means a typo in one match arm.
- **header_tokens**: the example above, token for token and line for line. A failure usually means the mode after a keyword is wrong.
- **ids_that_look_like_tokens**: `$`, `#`, `#5`, `0!`, `$end2`, `b1` and `r0` as `$var` id codes all lex as `Word`. A failure usually means words are classified without looking at the mode.
- **body_tokens**: the six scalar characters, vectors and reals, an id on the next line, an empty `b`, a `$dumpvars … $end` block. A failure usually means `b`/`r` and the id were read as two tokens.
- **text_blocks**: `$comment see $enddefinitions below $end`, a three-line `$date`, `$comment $end` (no `Text` at all), a comment holding `#5 b1 !`, and `$version tool$end 2 $end`. A failure usually means a substring match for `$end`, or an empty `Text`.
- **malformed_words**: `#`, `#x`, `#+5`, `#99999999999999999999`, `1`, `2!` and a final `b1010` with no id are all `Word`s. A failure usually means `parse()` accepted `+`, or an overflow panicked.
- **line_numbers**: `line()` after every token of the example, of a `\r\n` file and of a multi-line comment, and after `None`. A failure usually means lines are only counted between tokens.
- **resume**: `resume("tail of it $end #5 1!", Mode::Text, 40)` gives `Text("tail of it")` on line 40, then `End`, `Time(5)`, `Scalar`, with the right `mode()` after each. A failure usually means `resume` ignores its arguments.
- **rest**: after the `$end` of `$enddefinitions $end #0 1!`, `rest()` is `" #0 1!"`. A failure usually means `pos` didn't move past the token.
- **zero_copy**: every `&str` in every token of both fixtures lies inside the input, by `as_ptr_range`. A failure usually means a `String` was built, or a literal returned.
- **tokens_outlive_the_lexer**: a helper `fn ids(src: &str) -> Vec<&str>` built on `Lexer::new(src)` compiles and works. A failure usually means `Item` is tied to `&self`.
- **fused**: three more `next()` calls after `None` all return `None`. A failure usually means a mode switch restarts the scan.
- **real_dumps**: both fixtures lex with no `UnknownKeyword`, no `Word` outside a command, and the expected count of each token kind. A failure usually means a rule that only real simulator output hits.

## Run it by hand

From the workspace:

```sh
cd ~/learn/workspace/rust-waves
cargo test --test stage1_lexer
```

One check, with its printed output:

```sh
cargo test --test stage1_lexer -- \
  line_numbers --nocapture
```

`cargo` is on `PATH` in an interactive shell. A script needs rustup's proxies on `PATH` (`rustup run stable cargo test` fails here, because cargo then can't find `rustc`):

```sh
PATH="/opt/homebrew/opt/rustup/bin:$PATH" \
  cargo test
```

To see real tokens, add `examples/lex.rs`. Examples are yours; the checks ignore them.

```rust
use waves::lexer::Lexer;

fn main() {
    let path = std::env::args().nth(1).expect("FILE");
    let src = std::fs::read_to_string(path).unwrap();
    let mut lexer = Lexer::new(&src);
    while let Some(tok) = lexer.next() {
        println!("{:>4}  {tok:?}", lexer.line());
    }
}
```

Run it next to the file itself, or next to the waveform in Surfer:

```sh
cargo run -q --example lex -- \
  tests/data/verilator_counter.vcd | less
surfer tests/data/verilator_counter.vcd
```

Both fixtures come from `tests/data/counter.v`, and these commands regenerate them in the current directory (Icarus first, then Verilator):

```sh
iverilog -g2012 -o target/sim tests/data/counter.v
vvp -n target/sim       # icarus_counter.vcd
verilator --binary --trace --timing \
  --top-module tb -Mdir target/vl \
  tests/data/counter.v
target/vl/Vtb           # verilator_counter.vcd
```

## When it goes wrong

- **E0106 or E0207, a lifetime error**: the lifetime goes on the struct and the impl, `impl<'a> Iterator for Lexer<'a>`. `<leader>ce` explains the code. `<leader>th` shows the lifetimes rust-analyzer inferred, which shows where a result got tied to `self`.
- **"byte index N is not a char boundary"**: a slice end you didn't reach by stopping on an ASCII byte. Set `<leader>db` on the slice, debug the failing check with `<leader>dn`, and look at `pos`.
- **A check that never finishes**: some path through `next` returns without moving `pos`. Break at the top of `next` and press `<leader>dc` a few times.
- **`Time(5)` from `#+5`, or a `Keyword` for the id `$`**: see the gotchas. In Words mode only `$end` is special.
- **Lines off by one**: take the line *after* skipping whitespace and *before* reading the word. `]d` walks the warnings. Clippy's `misnamed_getters` fires if `fn line` returns a field with another name.
- **What does that std method do?** `K` on `as_bytes` or `split_at` shows the docs. `grd` on `split_whitespace` jumps into std's own lexer-like code.

## Go deeper

The offline docs open with `learn docs rust`. These pages are under the rustup doc root:

```sh
cd "$(rustc --print sysroot)/share/doc/rust/html"
```

```text
book/ch10-03-lifetime-syntax.html
  section "In Struct Definitions"
book/ch13-02-iterators.html
book/ch08-02-strings.html
  sections "Slicing Strings",
  "Iterating Over Strings"
rust-by-example/scope/lifetime/struct.html
reference/lifetime-elision.html
std/iter/trait.FusedIterator.html
```

`rustup doc std::str` opens the `str` module directly.

Real code to read. std's own tokenizer is `SplitWhitespace` and `Split`: a borrowed `&'a str` and a position, like your lexer. `grd` on `split_whitespace` gets there, or:

```text
$(rustc --print sysroot)/lib/rustlib/src/rust/
  library/core/src/str/iter.rs
```

Two real VCD readers, once `learn/fetch.sh` fetches them into `~/learn/projects/rust/` (still to do: see PLAN.md). Read the first for a streaming parser that allocates per command, and the second for byte-level parsing with a small state enum (`read_command`, `parse_body`):

```text
rust-vcd/src/parser.rs
wellen/wellen/src/vcd.rs
```

Stretch goals, not checked:

1. Lex `&[u8]` instead of `&str`, and measure both on a big dump (stage 6 has a generator).
2. Some writers emit string values as `s<text> id`, an extension wellen accepts. Add `Token::String`.
3. Wrap the lexer in `Peekable` and see why `line()` is out of reach. What would a `peek` on `Lexer` itself need to store?
