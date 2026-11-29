# Rust · Build: waves

`waves` is a command-line tool that answers questions about simulation dumps. It reads VCD, the one waveform format every simulator writes, and answers queries such as `count rise(clk) where valid & ready in 100ns..2us` with SystemVerilog's four-state rules and SVA-style sampling. Results come out as a table, CSV or JSON, with exit codes a regression script can test. It uses std only, so it builds and runs offline.

It is built for someone who already knows waveforms and simulators and has done the Rust koans, and wants Rust used for real. Each stage is one layer of a real tool, and each teaches the Rust that layer needs: borrowed tokens and lifetimes for a zero-copy lexer; error enums for a parser with line numbers; enums, `FromStr` and binary search for four-state values over time; a recursive syntax tree, operator traits, closures and lazy iterators for the query language; `std::env`, `std::io` and `ExitCode` for a CLI that behaves in a pipe; and measurement, allocation control and scoped threads for gigabyte dumps. Every stage's checks keep running, so later refactors (a builder in stage 5, a new loader in stage 6) happen under the earlier tests, as they would in a real repository.

## Stages

- **01-lexer, a zero-copy VCD lexer**: `Lexer<'a>` yields `Token<'a>` slices of the input, with modes for `$comment` text and `$var` words, line numbers, and `resume` across lines. Concepts: lifetimes on structs, a borrowed `Iterator::Item`, bytes vs chars, state enums, `FusedIterator`. Checks: 13, on hand-written input and both fixtures.
- **02-header, the header and its errors**: `Header` holds the scope tree, vars (path, width, kind, id), timescale and comments. `ParseError { line, kind }`. Concepts: error enums with `Display`, `Error` and `source()`; `?` with `From`; `map_err`; `FromStr`; `#[non_exhaustive]`; a tree built with a stack. Checks: 10, including ten exact error messages.
- **03-values, four-state values over time**: `Bit`, `Value`, left-extension, `Trace` with sorted per-signal change lists, `value_at` and `value_before` by binary search. Concepts: derives and `f64`, collecting into `Result`, consuming methods, `Vec` vs `BTreeMap` (measured), `Borrow`, invariants. Checks: 11, including 2-state vs 4-state.
- **04-queries, a query language, run lazily**: the grammar, recursive-descent parser, canonical `Display`, four-state operators, SV `==`, posedge/negedge, sampling before t, windows. Concepts: `Box` recursion, `std::ops`, closures as compiled code, `impl Trait` and `use<'t>`, `DoubleEndedIterator`. Checks: 9.
- **05-cli, the `waves` command line**: `info`, `list`, `value` and `query` over a file or stdin; table, CSV and JSON; exit codes 0, 1, 2 and 3; quickfix-friendly messages. Concepts: `args_os`, `OsString`, `ExitCode`, `Box<dyn BufRead>`, `BufWriter`, broken pipes, `fmt::Write`, `CARGO_BIN_EXE`. Checks: 14, three of them through the real binary.
- **06-fast, gigabyte dumps, fast**: `fast::load` on scoped threads with a bounded queue, a reorder buffer, dense id decoding, speculate-and-repair at block seams, early stop, `-j`, and `stats`. Concepts: profiling, counting allocators, SipHash cost, `thread::scope`, `sync_channel`, `Mutex<Receiver>`, `Arc`, the `while let` lock trap. Checks: 8, including an allocation budget.

## The finished crate

```text
~/learn/workspace/rust-waves/
├── Cargo.toml        provided; no dependencies
├── src/
│   ├── lib.rs        one `pub mod` per stage
│   ├── lexer.rs      1: Token, Keyword, Mode, Lexer
│   ├── error.rs      2: ParseError, ErrorKind (+3)
│   ├── header.rs     2: Header, Scope, Var, units
│   ├── value.rs      3: Bit, Value (+4: operators)
│   ├── trace.rs      3: Trace, SignalId (+4: resolve)
│   ├── query/        4: Query, Expr, events, run
│   │   └── mod.rs       (parse.rs, eval.rs optional)
│   ├── load.rs       5: LoadError, read_header, load
│   ├── output.rs     5: Table, Cell, Format
│   ├── cli.rs        5: Args, run (+6: -j, stats)
│   ├── main.rs       5: fn main() -> ExitCode
│   └── fast.rs       6: parallel load, decode_id
├── examples/
│   └── gen_vcd.rs    6: provided dump generator
└── tests/
    ├── data/         provided fixtures, counter.v
    ├── stage1_lexer.rs
    ├── stage2_header.rs
    ├── stage3_values.rs
    ├── stage4_queries.rs
    ├── stage5_cli.rs
    └── stage6_fast.rs
```

`waves` is both a library and a binary with the same name, so every check uses the public API from outside. `src/main.rs` holds three lines; the binary is `cli::run`.

How the parts connect:

```text
file or stdin
  -> BufRead: load (stage 5) or fast::load (6)
  -> Lexer: Token<'a>, borrowed from a line or block
  -> parse_header -> Header (scopes, vars, ids)
  -> body tokens -> builder -> Trace
       (one sorted change list per id code)
  -> Query: parse, resolve, compile to closures
  -> events(): lazy iterator of times
  -> Answer -> Table -> table, CSV or JSON
```

The provided `Cargo.toml`:

```toml
[package]
name = "waves"
version = "0.1.0"
edition = "2024"
publish = false

[profile.release]
debug = "line-tables-only"

# A project of its own, even inside a workspace.
[workspace]
```

With Cargo's defaults every `tests/*.rs` file is its own test target, and `src/main.rs` becomes the `waves` binary as soon as it exists.

## Toolchain

Verified on the machine the track was built on (macOS, Apple silicon). The checks need Rust 1.88 or newer (let chains in edition 2024); `check.sh` says so and exits 127 on an older one.

- **rustup**: 1.29.3, Homebrew's keg-only build. Its proxies live in `/opt/homebrew/opt/rustup/bin`, which the dotfiles' `zshrc` puts on `PATH`.
- **Rust**: stable `rustc 1.100.1 (2026-11-25)` and `cargo 1.100.1`. Edition 2024 builds every example in the READMEs. Components installed: `rust-docs`, `rust-src`, `clippy`, `rustfmt`, `rust-analyzer`.
- **`rustup run stable cargo build` fails**: cargo can't find `rustc` ("could not execute process `rustc -vV`"). So `check.sh` looks for cargo on `PATH`, then in `~/.cargo/bin` and Homebrew's keg-only rustup, then through `rustup which cargo`, putting that toolchain's own `bin/` on `PATH`; with none, it exits 127 and says what to install.
- **Docs**: `learn docs rust` opens the rustup doc root, and `rustup doc --path std::iter::Iterator` prints one page's path. Every page the READMEs cite exists in this toolchain's docs.
- **std source**: under `$(rustc --print sysroot)/lib/rustlib/src/rust/library`. On this toolchain `BufReader` and `BufWriter` live in `alloc/src/io/buffered/`, not under `std/`.
- **Simulators**: Icarus Verilog 13.0 (`iverilog`, `vvp`), Verilator 5.054 and the Surfer viewer are installed; GTKWave is not.
- **Profilers**: `sample` (part of macOS) and `xctrace` 16.0 with the Time Profiler template both work. `samply` is not installed, and `perf` (Linux) was not tried.

In a script:

```sh
PATH="/opt/homebrew/opt/rustup/bin:$PATH" \
  cargo test
```

## How the checks accumulate

- **One test file per stage**: `tests/stageN_name.rs`, an integration test (a separate crate) that sees only `waves`'s public API, as any user would.
- **Every check runs every stage so far**: `_lib/check.sh` finds cargo, then `_lib/wavescheck.py` refreshes the support files of stages 1 to N in the workspace, builds `--test stage1_lexer … --test stageN_…` in one `cargo test --no-run --no-fail-fast` (so one broken stage doesn't hide the others), runs each test binary from the workspace, and prints a `✓ name` or `✗ name: …` line per check, grouped by stage. Builds go to `$LEARN_HOME/.cache/rust-waves/target`.
- **Learner files are never overwritten**: a stage adds new starter files only. Its starter compiles on top of the previous stage's reference with one edit: uncommenting the stage's `pub mod` lines in `src/lib.rs`, which the checker reports as a ✗ per check until it's done. Skeletons for edits to earlier files (`Display for Token`, the `Bit` operators, `Trace::resolve`) start in the stage's new file, and the README says they may move.
- **Learner edits never break a build**: no check names what a learner must add to an earlier file. Stage 3's checks test the new `ErrorKind` variants through their messages, and stage 6's test `-j` through `cli::run`, never through `Args`, which gains a field.
- **Process-level checks**: stage 5 runs the binary through `env!("CARGO_BIN_EXE_waves")` for stdin, broken pipes and `--help`; everything else calls `cli::run` in-process with `Vec<u8>` buffers.
- **The allocation check**: `stage6_fast.rs` installs its own `#[global_allocator]`, which affects only that test binary. It counts per thread, which is why rule 3 of stage 6 says `threads: 1` must not spawn.
- **Clippy as tips**: as in the koans, clippy runs after the checks pass and its warnings show as tips, not failures.

## How the track is built

- **Starters**: each stage's new files at their project paths (`01-lexer/src/lexer.rs`, …), with the README's interface and `todo!()` bodies. Stage 1 also gives `src/lib.rs`, whose later stages' `pub mod` lines are comments.
- **Support files**: `01-lexer/` holds `Cargo.toml`, `tests/common/mod.rs` (fixture loading and a seeded VCD generator: std has no RNG) and `tests/data/` (the two dumps and `counter.v`). Each stage adds `tests/stageN_name.rs`; stage 6 also adds `examples/gen_vcd.rs`.
- **References**: `solution/` in each stage is the whole crate after that stage, clippy-clean at `-D warnings`. Stage 4 splits the query module into `mod.rs`, `parse.rs` and `eval.rs`.
- **The checker**: `_lib/check.sh` and `_lib/wavescheck.py`, adapted from the koans'. Every stage's `check.sh` is one line that runs it.
- **Verification**: `learn/tracks/_tools/verify.py rust-waves --require` passes: every starter fails with ✗ lines from the checks, every reference passes, and stage N's reference keeps stages 1 to N−1 passing. A cold run took 31 s on a 10-core Apple-silicon laptop.

### CI

The repository's verify job needs, for this track:

- **A runner** with Python 3.8 or newer: `ubuntu-latest` works (macOS too).
- **Rust 1.88 or newer**, the stable toolchain with no extra components. GitHub's Ubuntu images ship rustup and a recent stable; to be sure, run `rustup toolchain install stable --profile minimal` first. No crates are downloaded: the checks build `--offline`.
- **The step**: `python3 learn/tracks/_tools/verify.py rust-waves --require`.
- **Time**: about 3 to 5 minutes on a 4-core runner, almost all of it compiling the crate twelve times in debug mode (each stage's starter and reference). Caching `$LEARN_HOME/.cache/rust-waves` would cut that, but verify.py uses a fresh home each run.

### Still open

- **Pins for the reading list**: rust-vcd at `2e451f83661a72216a3c07e4e171731a62f89055` and wellen at `2ce18a4e73bdfbd0f65c87b76512e7cd92291a39`, to be fetched into `~/learn/projects/rust/` by `fetch.sh`, with a `learn/projects/rust.md` reading guide. Both are MIT or BSD-3 licensed; the files the READMEs cite were checked at those commits. This touches `pins.txt` and `fetch.sh`, outside the track.

The fixture design, `tests/data/counter.v`, and how the two dumps were made:

```verilog
`timescale 1ns/1ps
module counter (
  input  wire       clk,
  input  wire       rst_n,
  input  wire       en,
  output reg  [7:0] count,
  output wire       wrap
);
  assign wrap = (count == 8'hff) & en;
  always @(posedge clk or negedge rst_n)
    if (!rst_n)  count <= 8'd0;
    else if (en) count <= count + 8'd1;
endmodule

module tb;
  reg clk = 0, rst_n = 0, en = 0;
  wire [7:0] count;
  wire wrap;
  wire [3:0] nib;
  real r = 0.5;
  integer cycles = 0;
  wire [3:0] zbus;
  assign zbus = en ? 4'b1010 : 4'bzzzz;
  assign nib = count[3:0];
  counter dut (.clk(clk), .rst_n(rst_n), .en(en),
               .count(count), .wrap(wrap));
  always #5 clk = ~clk;
  always @(posedge clk) cycles <= cycles + 1;
  initial begin
`ifdef VERILATOR
    $dumpfile("verilator_counter.vcd");
`else
    $dumpfile("icarus_counter.vcd");
`endif
    $dumpvars(0, tb);
    #12 rst_n = 1;
    #10 en = 1;
    #40 en = 0; r = 1.25;
    #20 en = 1;
    #30 $finish;
  end
endmodule
```

The commands that produce the two dumps:

```sh
iverilog -g2012 -o target/sim tests/data/counter.v
vvp -n target/sim       # icarus_counter.vcd
verilator --binary --trace --timing \
  --top-module tb -Mdir target/vl \
  tests/data/counter.v
target/vl/Vtb           # verilator_counter.vcd
```

The design is small on purpose, and covers what real dumps contain: aliased nets (`clk` in `tb` and in `dut`), a tri-state bus that is z in Icarus and 0 in Verilator, an `integer`, a `real`, a register that is x until the first clock edge in Icarus only, `$dumpvars`, a `$comment` in the body, and id codes `$` and `#`.

## Open design questions

- **Truncated dumps**: a body may end inside a comment or a `$dumpvars` block, but a half-written last token is an error. A killed simulation usually leaves one. Should `waves` drop an unfinished last line, perhaps behind a `--partial` flag?
- **Memory**: `Vec<Bit>` storage made a 1.63 GB dump take about 4 GB in memory. Packed aval/bval storage is a stretch goal; as a required part of stage 6 it would change `value_at`'s return type (it can't hand out `&Value` from packed bits) and so stage 3's API.
- **Edges at time 0**: `fall(clk)` counts the x→0 at #0, as SystemVerilog's negedge does, so `count fall(clk)` is 12 where a viewer shows 11 falling edges. Faithful but surprising: keep it, or add an option?
- **`$dumpoff` intervals**: the x values in a `$dumpoff` block are stored as ordinary values. Should queries treat those intervals as "no data" instead?
- **Names that can't be written**: escaped identifiers (`\bus[3] `) and names with brackets can't appear in a query. A quoting syntax (backticks) would fix that.
- **Unsupported value kinds**: real signals are rejected in queries, and `s<text>` string values are a lexer stretch goal. FST and compressed formats are out of scope: gzip works through `zcat … | waves query -`, and FST would need a crate.
- **Performance checks without timing**: only the allocation budget and the early-stop bound are checked; throughput is printed by `stats`, not graded, because it depends on the machine. Is a "8 threads not slower than 1" check worth its flakiness?
- **Stage 4's size**: the parser and the evaluator together are the largest stage. They could split into two stages.
- **Value changes split across lines**: the lexer accepts a vector's id on the next line (`bx` then `$`), but the line-by-line and block loaders don't, so stages 5 and 6 promise `parse`'s result only when each value change fits on one line. No simulator writes them otherwise.
- **README length**: with code wrapped at 60 columns, the stage READMEs run 430–650 lines, although the prose is soft-wrapped and short. About half of each is the interface, the rules and the check list.
