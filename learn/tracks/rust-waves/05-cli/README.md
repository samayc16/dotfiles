# Stage 5 · The `waves` command line

At the end of this stage `waves query dump.vcd 'count rise(clk)'` works from a shell, on a file or on stdin. It prints a table, CSV or JSON, and exits with a code a script can test.

## Where this shows up for real

A query library is useful; a command is what a regression flow actually calls. A nightly script can now fail a test with `waves query run.vcd 'first rise(err)'`, which exits 0 when the error rose. Or it can feed `-f csv` to a spreadsheet, or `-f json` to `jq`.

It reads the VCDs a Verilator testbench writes, such as the one the `cpp-verilator` track's harness produces in its stage `02-verilate`. Because it streams stdin, compressed dumps need no gzip crate: `zcat run.vcd.gz | waves query - …`.

A command-line tool has a contract with the shell, and Rust's defaults don't all honour it.

- **stdout is data, stderr is messages**, and the exit code says which kind of outcome it was.
- **Arguments aren't always UTF-8**: file names on Unix are bytes, and `std::env::args()` panics on a name that isn't UTF-8.
- **`| head` closes the pipe early**: `println!` then panics with "failed printing to stdout: Broken pipe".
- **`std::process::exit` skips destructors**, so a `BufWriter` dies unflushed and the end of the output vanishes.

Errors are written `waves: dump.vcd:41: message`, the compiler's `file:line:` shape, so Neovim's quickfix list can jump straight to the line.

## What you'll learn

- **`std::env::args_os`, `OsString` and `PathBuf`**, and parsing arguments by hand into an enum.
- **`fn main() -> ExitCode`**, and why `process::exit` loses buffered output.
- **`Box<dyn BufRead>`** for "a file or stdin", reading lines into one reused buffer, and carrying the lexer's `Mode` from line to line.
- **`io::Write`**: one `BufWriter` over a locked stdout, and handling `BrokenPipe`.
- **CSV and JSON by hand**, and why `write!` into a `String` needs `fmt::Write`.
- **One error type for two sources**: `LoadError` over `io::Error` and `ParseError`, with `From` for both.
- **Testing a binary**: `env!("CARGO_BIN_EXE_waves")` with `std::process::Command`, plus an in-process `run()` for fast tests.

## Concepts, worked through

### A whole small CLI

`grab [--max N] PATTERN [FILE|-]` prints the lines that contain PATTERN. It has the shape of `waves`, in one file.

`parse_args` takes `impl IntoIterator<Item = OsString>`, so tests can call it with a literal list, and the file name never has to be UTF-8. Options must be text, so they are matched through `arg.to_str()`.

`--` ends the options: `positional.extend(args.by_ref())` moves the rest of the iterator over in one call.

`run` chooses its input at run time. `Box<dyn BufRead>` is one type for both a `BufReader<File>` and `io::stdin().lock()`, which is a `StdinLock<'static>` and so can go in a box.

All output goes through one `BufWriter` over one stdout lock. `println!` takes the lock and writes on every call, which is slow over thousands of lines.

`main` returns `ExitCode`, so destructors run and buffers flush before the process ends. A `BrokenPipe` error means the reader went away, which is normal at the end of `| head`, so it exits quietly.

```rust
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// `grab [--max N] PATTERN [FILE|-]`: print the
/// lines that contain PATTERN.
#[derive(Debug, PartialEq)]
struct Args {
    max: Option<usize>,
    pattern: String,
    file: Option<PathBuf>, // None = stdin
}

fn parse_args(
    args: impl IntoIterator<Item = OsString>,
) -> Result<Args, String> {
    let mut max = None;
    let mut positional: Vec<OsString> = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        // Options must be UTF-8; a file name needn't
        // be, so positionals stay OsString.
        match arg.to_str() {
            Some("--") => positional.extend(args.by_ref()),
            Some("--max") => {
                let v = args
                    .next()
                    .ok_or("--max needs a value")?;
                max =
                    Some(number(v.to_str().unwrap_or(""))?);
            }
            Some(s) if s.starts_with("--max=") => {
                max = Some(number(&s["--max=".len()..])?)
            }
            Some(s) if s.starts_with('-') && s != "-" => {
                return Err(format!(
                    "unknown option `{s}`"
                ));
            }
            _ => positional.push(arg),
        }
    }
    let mut positional = positional.into_iter();
    let pattern =
        positional.next().ok_or("missing PATTERN")?;
    let pattern = pattern
        .into_string()
        .map_err(|_| "PATTERN is not UTF-8")?;
    let file = positional
        .next()
        .filter(|f| f != "-")
        .map(PathBuf::from);
    match positional.next() {
        Some(extra) => Err(format!(
            "unexpected argument `{}`",
            extra.to_string_lossy()
        )),
        None => Ok(Args { max, pattern, file }),
    }
}

fn number(s: &str) -> Result<usize, String> {
    s.parse().map_err(|_| format!("`{s}` is not a number"))
}

fn run(args: &Args) -> io::Result<usize> {
    let input: Box<dyn BufRead> = match &args.file {
        Some(path) => {
            Box::new(BufReader::new(File::open(path)?))
        }
        None => Box::new(io::stdin().lock()),
    };
    // One lock and one buffer for all output, not a
    // lock and a write per line.
    let mut out = BufWriter::new(io::stdout().lock());
    let mut found = 0;
    for line in input.lines() {
        let line = line?;
        if line.contains(&args.pattern) {
            writeln!(out, "{line}")?;
            found += 1;
            if args.max == Some(found) {
                break;
            }
        }
    }
    out.flush()?;
    Ok(found)
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args_os().skip(1))
    {
        Ok(args) => args,
        Err(msg) => {
            eprintln!(
                "grab: {msg}\n\
                 usage: grab [--max N] PATTERN [FILE|-]"
            );
            return ExitCode::from(2);
        }
    };
    match run(&args) {
        Ok(0) => ExitCode::from(1),
        Ok(_) => ExitCode::SUCCESS,
        // `grab … | head -1`: the reader went away.
        // Not an error worth a message.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("grab: {e}");
            ExitCode::from(3)
        }
    }
}
```

Tried by hand, on its own source:

```text
$ grab fn src/main.rs | head -1
fn parse_args(
$ printf 'a\nfn x\n' | grab fn -; echo $?
fn x
0
$ grab fn nope.rs; echo $?
grab: No such file or directory (os error 2)
3
$ grab zzzz Cargo.toml; echo $?
1
$ grab -- --max src/main.rs | head -1
/// `grab [--max N] PATTERN [FILE|-]`: print the
```

Note that the `No such file` message doesn't name the file: `io::Error` never knows the path. Add it yourself, as `waves` must.

### Broken pipes

Here is the default behaviour:

```rust
fn main() {
    for i in 0..1_000_000 {
        println!("line {i}");
    }
}
```

Run it as `… | head -1`. It prints `line 0`, then panics with "failed printing to stdout: Broken pipe (os error 32)" and exits 101.

Rust ignores the SIGPIPE signal that would quietly kill a C program, so every write after the reader closes returns an `io::Error` of kind `BrokenPipe`, and `println!` turns that error into a panic. Write with `writeln!(out, …)?` instead, and treat `BrokenPipe` as success.

### CSV and JSON by hand

RFC 4180 CSV quotes a field that holds a comma, a quote or a line break, and doubles the quotes inside it. RFC 8259 JSON escapes `"`, `\` and control characters, and passes everything else, UTF-8 included, through as is.

```rust
// `write!` into a String needs fmt::Write, not io::Write.
use std::fmt::Write as _;

/// RFC 4180: quote a field holding a comma, quote or
/// line break, and double the quotes inside.
fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// RFC 8259: a JSON string literal, quotes included.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                write!(out, "\\u{:04x}", u32::from(c))
                    .unwrap()
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn main() {
    let rows = [
        ("top.u_fifo", "say \"hi\", twice"),
        ("top.\\esc", "tab\there"),
    ];
    for (path, note) in rows {
        println!("{},{}", csv_field(path), csv_field(note));
    }
    for (path, note) in rows {
        let (p, n) = (json_string(path), json_string(note));
        println!("{{\"path\":{p},\"note\":{n}}}");
    }
    println!("{}", json_string("ctrl-A is \u{1}"));
}
```

```text
top.u_fifo,"say ""hi"", twice"
top.\esc,tab	here
{"path":"top.u_fifo","note":"say \"hi\", twice"}
{"path":"top.\\esc","note":"tab\there"}
"ctrl-A is \u0001"
```

The tab in the second line is a real tab: CSV needs no escape for it.

`write!` works on anything with a `write_fmt` method, and there are two traits that provide one. `std::io::Write` is for byte sinks (files, stdout, `Vec<u8>`); `std::fmt::Write` is for `String`. Import `fmt::Write as _` to write into a `String` without the names clashing.

### Testing the binary

Cargo builds the binary before any integration test, and sets `CARGO_BIN_EXE_<name>` to its path. `std::process::Command` runs it and captures stdout, stderr and the exit status:

```rust
use std::process::Command;

#[test]
fn finds_lines_and_sets_the_exit_code() {
    let out = Command::new(env!("CARGO_BIN_EXE_grab"))
        .args(["--max=1", "fn", "src/main.rs"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .count(),
        1
    );

    let none = Command::new(env!("CARGO_BIN_EXE_grab"))
        .args(["zzzz", "Cargo.toml"])
        .output()
        .unwrap();
    assert_eq!(none.status.code(), Some(1));

    let usage = Command::new(env!("CARGO_BIN_EXE_grab"))
        .arg("--loud")
        .output()
        .unwrap();
    assert_eq!(usage.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&usage.stderr)
            .starts_with("grab: unknown option `--loud`")
    );
}
```

Spawning processes is slow, though, and hides panics behind an exit code. So `waves` puts everything in `cli::run(args, out, err)`, which writes to any `&mut dyn Write`. Most checks call it with `Vec<u8>` buffers in-process, and only stdin and broken-pipe behaviour need a real process.

## Your task

New files:

- **`src/load.rs`**: streaming input.
- **`src/output.rs`**: tables, CSV and JSON.
- **`src/cli.rs`**: arguments, commands, messages and exit codes.
- **`src/main.rs`**: the binary, a few lines (Cargo finds it by name).

Uncomment `pub mod cli;`, `pub mod load;` and `pub mod output;` in `src/lib.rs`. The starter's `src/main.rs` is already complete (it is the code below); the other three files are skeletons.

`load` needs stage 3's body loop. If that loop lives inside `Trace::parse`, move it into a `pub(crate)` builder with a `feed(token)` method that both use: a refactor under the stage 3 checks, which keep running.

```rust
// src/load.rs
#[derive(Debug)]
pub enum LoadError {
    Io(std::io::Error),
    Parse(ParseError),
}
// Display: Io is "read failed" (source: the
// io::Error); Parse is the ParseError's message
// (source: its source). Error. From<io::Error>
// and From<ParseError>.

/// Reads lines until the header is complete.
/// Returns it, the number of lines it used, and
/// whatever followed `$enddefinitions $end` on
/// its last line.
pub fn read_header(reader: &mut impl BufRead)
    -> Result<(Header, usize, String), LoadError>;

/// The same Trace as Trace::parse, read one line
/// at a time.
pub fn load(reader: impl BufRead)
    -> Result<Trace, LoadError>;
```

```rust
// src/output.rs
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell { Int(u64), Text(String) }

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

// FromStr: "table", "csv", "json". Err = String,
// the name that didn't match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format { Table, Csv, Json }

pub fn csv_field(s: &str) -> String;
pub fn json_string(s: &str) -> String;
pub fn write(
    table: &Table,
    format: Format,
    out: &mut dyn std::io::Write,
) -> std::io::Result<()>;
```

```rust
// src/cli.rs: all derive Debug, Clone, PartialEq
// and Eq.
pub enum Input { Stdin, Path(PathBuf) }

pub enum Command {
    Help,
    Info,
    List { pattern: Option<String> },
    Value { signal: String, time: String },
    Query { query: String },
}

/// Stage 6 adds a field: build it, don't
/// destructure it.
pub struct Args {
    pub command: Command,
    pub input: Input,
    pub format: Format,
}

// Display
pub enum ArgsError {
    NoCommand,
    UnknownCommand(String),
    UnknownOption(String),
    MissingValue(String),
    BadValue { option: String, value: String },
    Missing(&'static str),
    Extra(String),
    NotUtf8,
}

pub const USAGE: &str;

pub fn parse_args(
    args: impl IntoIterator<Item = OsString>,
) -> Result<Args, ArgsError>;

/// Runs one command; flushes `out` before it
/// returns.
pub fn run(
    args: impl IntoIterator<Item = OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode;
```

```rust
// src/main.rs
use std::io::{self, BufWriter};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut out = BufWriter::new(io::stdout().lock());
    let args = std::env::args_os().skip(1);
    waves::cli::run(args, &mut out, &mut io::stderr())
}
```

`USAGE`, which `--help` prints to stdout:

```text
usage: waves <command> [options] <file|->
commands:
  info  FILE              header summary
  list  FILE [PATTERN]    paths containing PATTERN
  value FILE SIGNAL TIME  a value at TIME
                          (25ns, or 25000 ticks)
  query FILE QUERY        run a query, e.g.
                          'count rise(clk) where en'
options:
  -f, --format FORMAT     table (default), csv, json
  -h, --help              show this help
```

Arguments:

1. **Positionals**: the command, then `FILE` (`-` is stdin), then the command's own: `PATTERN` (optional), `SIGNAL TIME`, or `QUERY`.
2. **Options anywhere**: `-f FMT`, `--format FMT` or `--format=FMT`. `-h` or `--help` anywhere gives `Command::Help` and ignores the rest. `--` ends the options. Any other argument that starts with `-`, except `-` itself, is `UnknownOption`.
3. **Errors**: no arguments is `NoCommand`; an unknown command is `UnknownCommand`; a missing positional is `Missing("FILE")`, `Missing("SIGNAL")`, `Missing("TIME")` or `Missing("QUERY")`; one too many is `Extra`. An option without its value is `MissingValue(option)`, and a bad format is `BadValue { option, value }`, with the option as written.
4. **Text**: `FILE` stays an `OsString` and becomes a `PathBuf`, so names that aren't UTF-8 work. Every other argument must be UTF-8, else `NotUtf8`.

The `ArgsError` messages:

- **`NoCommand`**: `no command given`
- **`UnknownCommand(c)`**: ``unknown command `c` ``
- **`UnknownOption(o)`**: ``unknown option `o` ``
- **`MissingValue(o)`**: `` `o` needs a value``
- **`BadValue { option, value }`**: ``bad value `value` for `option` ``
- **`Missing(what)`**: `missing FILE` (or `SIGNAL`, `TIME`, `QUERY`)
- **`Extra(a)`**: ``unexpected argument `a` ``
- **`NotUtf8`**: `an argument is not valid UTF-8`

Input:

5. **One loader**: a path is read through a `BufReader`, `-` through `io::stdin().lock()`, and both go through `load`.
6. **Same answer as `parse`**: `load` must give the same `Trace` as `Trace::parse`, and the same `ParseError`s with the same lines, on any input whose value changes each fit on one line, as every simulator writes them. That includes multi-line comments, and `$enddefinitions $end #0 1!` on one line. It reads one line at a time into a reused buffer, and carries the lexer's `Mode` from line to line.
7. **Bad bytes**: invalid UTF-8 is `LoadError::Io`, of kind `InvalidData`, as `read_line` reports it.

Output:

8. **`table`**: columns separated by two spaces and padded to the widest cell, counting `chars`, not bytes. A column with at least one row whose cells are all `Int` is right-aligned, header included; other columns are left-aligned. Trailing spaces are trimmed. The header line is always printed.
9. **`csv`**: a header line, then one line per row, fields joined by `,` and quoted by RFC 4180 when they contain `,`, `"`, CR or LF (quotes doubled). Lines end with `\n`.
10. **`json`**: `[]` with no rows. Otherwise `[`, then one object per row on its own line, indented two spaces, as `{"header":value,…}` with no spaces, rows separated by `,`, then `]`. `Int` is a number. `Text` is a string with `\"`, `\\`, `\n`, `\r`, `\t` and `\u00XX` for other control characters; everything else is kept as is.
11. **Time columns** are named `time_<unit>` (`time_ps`), or just `time` with no timescale, and hold ticks × magnitude.

Commands:

12. **`info`**: columns `field` and `value`. Rows `date`, `version` and `timescale` (text, empty when missing), then `vars`, `signals` and `changes` (numbers), then `end_time_<unit>`.
13. **`list`**: columns `path`, `width`, `kind` and `id`, in header order. With a `PATTERN`, only paths that contain it.
14. **`value`**: columns `path`, `time_<unit>` and `value`. `SIGNAL` goes through `Trace::resolve`, and the path shown is the first one in header order with that id. `TIME` is a `TimeLit`. The value is its `Display`, or `-` before the first change.
15. **`query`**: `count` gives a `count` column with one row; a list gives the time column with one row per event; `first` and `last` give the time column with zero or one row.

Exit codes and messages:

16. **The codes**: 0 is success. For `query`, `value` and `list`, success means something was found; 1 means the command ran and found nothing. 2 is a usage error: bad arguments, query syntax, an unknown or ambiguous signal, a real signal, or a bad time. 3 is an input error: a file that can't be opened or read, or a VCD that doesn't parse. `--help` prints `USAGE` to stdout and exits 0.
17. **The messages** go to `err`, each starting `waves: `. An `ArgsError` prints, then ``try `waves --help` `` on the next line. A query syntax error prints, then the query indented two spaces, then a `^` under the failing column. A parse error is `waves: FILE:LINE: ` and the `report()` of its kind, with `<stdin>` as the name for `-`. An I/O error is `waves: FILE: ` and the error.
18. **Broken pipe**: a closed stdout ends the command quietly with exit 0: no message and no panic.

An example session on the fixtures:

```text
$ waves info tests/data/icarus_counter.vcd
field        value
date         Sat Nov 28 17:06:59 2026
version      Icarus Verilog
timescale    1ps
vars         14
signals      10
changes      75
end_time_ps  112000
$ waves list tests/data/verilator_counter.vcd \
    count
path          width  kind  id
tb.count          8  wire  %
tb.dut.count      8  wire  %
$ waves value tests/data/icarus_counter.vcd \
    tb.count 25ns
path      time_ps  value
tb.count    25000  8'h01
$ waves query tests/data/icarus_counter.vcd \
    'rise(clk) where !en & rst_n' -f json
[
  {"time_ps":15000},
  {"time_ps":65000},
  {"time_ps":75000}
]
$ waves query tests/data/icarus_counter.vcd \
    'count rise(clk) where en'
count
    7
```

And the failures, each followed by its exit code:

```text
$ waves query tests/data/icarus_counter.vcd \
    'first rise(wrap)'; echo $?
time_ps
1
$ waves query tests/data/icarus_counter.vcd \
    'count rise(clk) wher en'; echo $?
waves: query syntax error at column 17:
  unexpected `wher`
  count rise(clk) wher en
                  ^
2
$ waves query tests/data/icarus_counter.vcd \
    'rise(count)'; echo $?
waves: `count` matches tb.count, tb.dut.count
2
$ waves --loud info x.vcd; echo $?
waves: unknown option `--loud`
try `waves --help`
2
$ waves info nope.vcd; echo $?
waves: nope.vcd: No such file or directory
  (os error 2)
3
$ waves info bad.vcd; echo $?
waves: bad.vcd:2: bad $var width: invalid digit
  found in string
3
```

(Long messages are wrapped here, and indented on their second line. Each is a single line, except the syntax error's query and caret lines.)

## What the checks test

`tests/stage5_cli.rs`. The checks of stages 1 to 4 run too.

- **args_commands**: each command with its positionals, and `-` as stdin. A failure usually means positionals are counted before the options are removed.
- **args_options**: `-f csv`, `--format csv` and `--format=json` before, between and after positionals; `--` making `-x` positional; `-h` anywhere. A failure usually means options are only looked for at the front.
- **args_errors**: every `ArgsError` variant from rule 3, with its `Display`. A failure usually means `Extra` and `Missing` are mixed up.
- **non_utf8_path**: a path made from invalid bytes (`OsStringExt::from_vec`) parses into `Input::Path` with the same bytes. A failure usually means `to_string_lossy` or `into_string` was used on the path.
- **output_table**: exact text for a table with numbers, text, an empty cell and a multi-byte name. A failure usually means padding by bytes, or a trailing space.
- **output_csv_json**: exact text for the same table, including a comma, a quote, a newline and `\u0001`, plus an empty table. A failure usually means a missing escape, or `[\n]` instead of `[]`.
- **load_equals_parse**: `load` gives the same `Trace` as `parse` on both fixtures, a generated dump, multi-line comments, and a body starting on the `$enddefinitions` line. A failure usually means the `Mode` isn't carried between lines.
- **load_errors**: the stage 3 bad bodies give the same `ParseError` from `load`; a reader that fails halfway gives `LoadError::Io`; invalid UTF-8 gives `Io` of kind `InvalidData`. A failure usually means line numbers restart for each line.
- **commands**: the example session, byte for byte, through `cli::run`, plus `-f csv` and a dump without `$timescale` (its column is `time`). A failure usually means the time column name or scale is wrong.
- **exit_codes**: twenty invocations covering rule 16, through `cli::run`. A failure usually means exit 1 and 2 are confused.
- **messages**: the first stderr line of each failure in the example, plus the caret line. A failure usually means the path is missing from an I/O error.
- **stdin**: the binary, fed a fixture on stdin with `-`, prints its count; an empty stdin is an input error (exit 3). A failure usually means stdin is never read.
- **broken_pipe**: the binary prints the 100 000 clock changes of a generated dump, the test reads one line and closes the pipe, and the process must exit 0 with an empty stderr. A failure usually means `println!`, or an error message on `BrokenPipe`.
- **help**: the binary run with `--help` exits 0, and its stdout starts with `usage: waves`. A failure usually means `main` doesn't return `run`'s exit code.

## Run it by hand

```sh
cargo run -q -- info tests/data/icarus_counter.vcd
cargo run -q -- query tests/data/icarus_counter.vcd \
  'count rise(clk) where en' -f csv
```

A release build, used from anywhere:

```sh
cargo build --release
./target/release/waves --help
cargo install --path .   # into ~/.cargo/bin
```

On the dump your Verilator testbench writes (any `--trace` VCD), and on a compressed dump through stdin:

```sh
waves list build/wave.vcd valid
zcat run.vcd.gz | waves query - 'count rise(clk)'
```

In Neovim, parse errors land in the quickfix list:

```vim
:set errorformat=waves:\ %f:%l:\ %m
:cexpr system('waves info bad.vcd')
```

Then `:copen`, and Enter on the entry jumps to the line.

## When it goes wrong

- **"failed printing to stdout: Broken pipe" panic**: something still uses `println!`. Write through `out` with `writeln!` and `?`, and map `BrokenPipe` to exit 0.
- **Output cut short**: `std::process::exit` was called with an unflushed `BufWriter`. Return the `ExitCode` from `main` instead, and flush in `run`.
- **A panic on a strange file name**: `std::env::args()` panics on arguments that aren't UTF-8. Use `args_os()`.
- **E0277, "`?` couldn't convert the error to `LoadError`"**: a missing `From<io::Error>` or `From<ParseError>`.
- **Different lines from `load` and `parse`**: the line count must keep going across `read_line` calls, starting after the header's lines. `<leader>db` in the body loop and `<leader>dn` on `load_errors` show it.
- **Slow output on big lists**: one `println!` per row locks stdout and flushes per line. Lock once, and wrap it in a `BufWriter`.
- **Reading the docs**: `K` on `args_os`, `ExitCode` or `BufRead::read_line` shows them. `grd` on `println!` leads to the panic message in std.

## Go deeper

Docs, under the rustup doc root (`learn docs rust`):

```text
book/ch12-01-accepting-command-line-arguments.html
book/ch12-06-writing-to-stderr-instead-of-stdout.html
book/ch11-03-test-organization.html
std/env/fn.args_os.html
std/ffi/struct.OsString.html
std/process/struct.ExitCode.html
std/io/trait.BufRead.html
std/io/struct.BufWriter.html
std/fmt/trait.Write.html
cargo/reference/environment-variables.html
  CARGO_BIN_EXE_<name>
```

Real code. Where `println!` turns an I/O error into a panic (search for "failed printing to"), and how `BufWriter` batches writes (on this toolchain std's I/O lives in `alloc`):

```text
$(rustc --print sysroot)/lib/rustlib/src/rust/
  library/std/src/io/stdio.rs
  library/alloc/src/io/buffered/bufwriter.rs
```

Two argument-parser libraries are already fetched. Compare their declarative designs with your hand-written loop: what do they gain, and what do they cost in compile time and binary size?

```text
~/learn/projects/cpp/argparse
~/learn/projects/swift/swift-argument-parser
```

Stretch goals, not checked:

1. Pad and colour the table only when stdout is a terminal, using `std::io::IsTerminal`.
2. A `--quiet` flag: print nothing, and report only through the exit code.
3. Several queries in one run, all over one loaded trace.
