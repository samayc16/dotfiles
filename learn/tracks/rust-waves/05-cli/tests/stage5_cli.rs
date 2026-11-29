//! Stage 5 checks: the command line. Read-only: `learn check` refreshes this file.

mod common;

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Cursor, Read, Write};
use std::path::PathBuf;
use std::process::{Command as Process, ExitCode, Stdio};

use waves::cli::{self, ArgsError, Command, Input};
use waves::load::{self, LoadError};
use waves::output::{self, Cell, Format, Table};
use waves::trace::Trace;

fn os(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

/// Runs `waves` in-process: (exit code, stdout, stderr).
fn waves(args: &[&str]) -> (ExitCode, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(os(args), &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// A file in the system's temp directory, removed when dropped.
struct TempFile(PathBuf);

impl TempFile {
    fn new(name: &str, contents: &str) -> TempFile {
        let path = std::env::temp_dir().join(format!("waves-{}-{name}", std::process::id()));
        std::fs::write(&path, contents).expect("write a temp file");
        TempFile(path)
    }

    fn path(&self) -> &str {
        self.0.to_str().expect("a UTF-8 temp path")
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

const ICARUS: &str = "tests/data/icarus_counter.vcd";
const VERILATOR: &str = "tests/data/verilator_counter.vcd";

#[test]
fn args_commands() {
    let args = cli::parse_args(os(&["info", "a.vcd"])).unwrap();
    assert_eq!(
        (args.command, args.input, args.format),
        (Command::Info, Input::Path("a.vcd".into()), Format::Table)
    );
    let list = cli::parse_args(os(&["list", "a.vcd"])).unwrap();
    assert_eq!(list.command, Command::List { pattern: None });
    let list = cli::parse_args(os(&["list", "a.vcd", "clk"])).unwrap();
    assert_eq!(
        list.command,
        Command::List {
            pattern: Some("clk".into())
        }
    );
    let value = cli::parse_args(os(&["value", "a.vcd", "tb.count", "25ns"])).unwrap();
    assert_eq!(
        value.command,
        Command::Value {
            signal: "tb.count".into(),
            time: "25ns".into()
        }
    );
    let query = cli::parse_args(os(&["query", "-", "rise(clk)"])).unwrap();
    assert_eq!(
        (query.command, query.input),
        (
            Command::Query {
                query: "rise(clk)".into()
            },
            Input::Stdin
        )
    );
}

#[test]
fn args_options() {
    let format = |args: &[&str]| cli::parse_args(os(args)).map(|a| a.format);
    assert_eq!(format(&["-f", "csv", "info", "a.vcd"]), Ok(Format::Csv));
    assert_eq!(
        format(&["info", "--format", "json", "a.vcd"]),
        Ok(Format::Json)
    );
    assert_eq!(format(&["info", "a.vcd", "--format=csv"]), Ok(Format::Csv));
    assert_eq!(format(&["info", "a.vcd", "-f", "table"]), Ok(Format::Table));
    let dash = cli::parse_args(os(&["query", "a.vcd", "--", "-x"])).unwrap();
    assert_eq!(
        dash.command,
        Command::Query { query: "-x".into() },
        "`--` ends the options"
    );
    for args in [
        &["-h"][..],
        &["info", "-h"],
        &["--help", "frob"],
        &["info", "a.vcd", "--loud", "--help"],
    ] {
        assert_eq!(
            cli::parse_args(os(args)).map(|a| a.command),
            Ok(Command::Help),
            "{args:?}"
        );
    }
}

#[test]
fn args_errors() {
    let cases: [(&[&str], ArgsError, &str); 10] = [
        (&[], ArgsError::NoCommand, "no command given"),
        (
            &["frob", "a.vcd"],
            ArgsError::UnknownCommand("frob".into()),
            "unknown command `frob`",
        ),
        (
            &["--loud", "info", "a.vcd"],
            ArgsError::UnknownOption("--loud".into()),
            "unknown option `--loud`",
        ),
        (
            &["info", "a.vcd", "-f"],
            ArgsError::MissingValue("-f".into()),
            "`-f` needs a value",
        ),
        (
            &["info", "a.vcd", "--format=xml"],
            ArgsError::BadValue {
                option: "--format".into(),
                value: "xml".into(),
            },
            "bad value `xml` for `--format`",
        ),
        (&["info"], ArgsError::Missing("FILE"), "missing FILE"),
        (
            &["value", "a.vcd"],
            ArgsError::Missing("SIGNAL"),
            "missing SIGNAL",
        ),
        (
            &["value", "a.vcd", "clk"],
            ArgsError::Missing("TIME"),
            "missing TIME",
        ),
        (
            &["query", "a.vcd"],
            ArgsError::Missing("QUERY"),
            "missing QUERY",
        ),
        (
            &["info", "a.vcd", "b.vcd"],
            ArgsError::Extra("b.vcd".into()),
            "unexpected argument `b.vcd`",
        ),
    ];
    for (args, error, message) in cases {
        assert_eq!(
            cli::parse_args(os(args)).map(|a| a.command),
            Err(error.clone()),
            "{args:?}"
        );
        assert_eq!(error.to_string(), message);
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let bad = OsString::from_vec(vec![b'q', 0xff]);
        let args = vec![bad, OsString::from("a.vcd")];
        assert_eq!(
            cli::parse_args(args).map(|a| a.command),
            Err(ArgsError::NotUtf8)
        );
        assert_eq!(
            ArgsError::NotUtf8.to_string(),
            "an argument is not valid UTF-8"
        );
    }
}

#[test]
fn non_utf8_path() {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let name = OsString::from_vec(vec![b'w', 0xff, b'.', b'v', b'c', b'd']);
        let args = vec![OsString::from("info"), name.clone()];
        let parsed = cli::parse_args(args).expect("a non-UTF-8 file name is fine");
        assert_eq!(parsed.input, Input::Path(PathBuf::from(name)));
    }
}

fn sample() -> Table {
    Table {
        headers: vec!["name".into(), "n".into(), "note".into()],
        rows: vec![
            vec![
                Cell::Text("tb.clk".into()),
                Cell::Int(5),
                Cell::Text(String::new()),
            ],
            vec![
                Cell::Text("tb.über".into()),
                Cell::Int(12345),
                Cell::Text("say \"hi\", twice".into()),
            ],
            vec![
                Cell::Text("x".into()),
                Cell::Int(0),
                Cell::Text("line\nbreak\ttab\u{1}".into()),
            ],
        ],
    }
}

fn written(table: &Table, format: Format) -> String {
    let mut out = Vec::new();
    output::write(table, format, &mut out).expect("writing to a Vec");
    String::from_utf8(out).expect("UTF-8 output")
}

#[test]
fn output_table() {
    let expected = "name         n  note\n\
                    tb.clk       5\n\
                    tb.über  12345  say \"hi\", twice\n\
                    x            0  line\nbreak\ttab\u{1}\n";
    assert_eq!(written(&sample(), Format::Table), expected);
    let text_only = Table {
        headers: vec!["a".into(), "bb".into()],
        rows: vec![vec![Cell::Text("ccc".into()), Cell::Int(1)]],
    };
    assert_eq!(written(&text_only, Format::Table), "a    bb\nccc   1\n");
    let empty = Table {
        headers: vec!["count".into()],
        rows: vec![],
    };
    assert_eq!(
        written(&empty, Format::Table),
        "count\n",
        "a header with no rows"
    );
    assert_eq!("table".parse(), Ok(Format::Table));
    assert_eq!("xml".parse::<Format>(), Err("xml".to_string()));
}

#[test]
fn output_csv_json() {
    let csv = "name,n,note\ntb.clk,5,\ntb.über,12345,\"say \"\"hi\"\", twice\"\nx,0,\"line\nbreak\ttab\u{1}\"\n";
    assert_eq!(written(&sample(), Format::Csv), csv);
    let json = "[\n  {\"name\":\"tb.clk\",\"n\":5,\"note\":\"\"},\n  \
                {\"name\":\"tb.über\",\"n\":12345,\"note\":\"say \\\"hi\\\", twice\"},\n  \
                {\"name\":\"x\",\"n\":0,\"note\":\"line\\nbreak\\ttab\\u0001\"}\n]\n";
    assert_eq!(written(&sample(), Format::Json), json);
    let empty = Table {
        headers: vec!["time_ps".into()],
        rows: vec![],
    };
    assert_eq!(written(&empty, Format::Json), "[]\n");
    assert_eq!(written(&empty, Format::Csv), "time_ps\n");
    assert_eq!(output::csv_field("a,b"), "\"a,b\"");
    assert_eq!(output::csv_field("plain"), "plain");
    assert_eq!(output::json_string("a\\b\r"), "\"a\\\\b\\r\"");
}

fn loaded(src: &str) -> Result<Trace, LoadError> {
    load::load(BufReader::new(Cursor::new(src.as_bytes().to_vec())))
}

const HEAD: &str = "$timescale 1ns $end\n$scope module t $end\n$var wire 1 ! a $end\n\
                    $var wire 4 $ v $end\n$upscope $end\n$enddefinitions $end\n";

#[test]
fn load_equals_parse() {
    let mut inputs: Vec<String> = vec![
        common::fixture(common::ICARUS),
        common::fixture(common::VERILATOR),
    ];
    inputs.extend((1..=3).map(|seed| common::generated(seed, 400)));
    inputs.push("$scope module t $end $var wire 1 ! a $end $upscope $end $enddefinitions $end #0 1! #5 0!\n".into());
    inputs.push(format!(
        "$comment\nmulti\n#3 line\n$end\n{HEAD}#0\n1!\n$comment\n#4\n$end\n#5 0!"
    ));
    inputs.push(format!("{HEAD}#0\n$dumpvars\nb1 $\n1!\n$end\n#2\nbx $\n"));
    for (n, src) in inputs.iter().enumerate() {
        let parsed = Trace::parse(src).unwrap_or_else(|e| panic!("input {n}: {e}"));
        let streamed = loaded(src).unwrap_or_else(|e| panic!("input {n}: {e}"));
        assert!(parsed == streamed, "input {n}: load and parse disagree");
    }
}

/// Gives `data`, then fails.
struct Failing(Cursor<Vec<u8>>);

impl Read for Failing {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buf)? {
            0 => Err(io::Error::other("disk on fire")),
            n => Ok(n),
        }
    }
}

#[test]
fn load_errors() {
    let bodies = [
        "#0\n1!\n#5\n0!\n#3\n1!\n",
        "#0\n1!\n#5\n2!\n",
        "#0\n1!\n#5\n1?\n",
        "#0\nb10101 $\n",
        "#0\nr1.5 !\n",
        "#0\n1!\n#7\n$scope module x $end\n",
        "#0\nb012 $\n",
        "#0\n$dumpvars\n1!\nb1",
    ];
    for body in bodies {
        let src = format!("{HEAD}{body}");
        let expected = Trace::parse(&src).expect_err(body);
        match loaded(&src) {
            Err(LoadError::Parse(got)) => assert_eq!(got, expected, "for the body {body:?}"),
            other => panic!("{body:?}: expected {expected}, got {other:?}"),
        }
    }
    let header_error = loaded("$scope module t $end\n$var wire x ! a $end\n");
    assert!(
        matches!(&header_error, Err(LoadError::Parse(e)) if e.line == 2),
        "{header_error:?}"
    );
    let failing = BufReader::new(Failing(Cursor::new(format!("{HEAD}#0\n1!\n").into_bytes())));
    match load::load(failing) {
        Err(LoadError::Io(e)) => assert_eq!(e.to_string(), "disk on fire"),
        other => panic!("expected LoadError::Io, got {other:?}"),
    }
    let mut bad = format!("{HEAD}#0\n").into_bytes();
    bad.extend_from_slice(b"\xff!\n");
    match load::load(BufReader::new(Cursor::new(bad))) {
        Err(LoadError::Io(e)) => assert_eq!(e.kind(), io::ErrorKind::InvalidData),
        other => panic!("expected InvalidData, got {other:?}"),
    }
}

#[test]
fn commands() {
    let ok = |args: &[&str], expected: &str| {
        let (code, out, err) = waves(args);
        assert_eq!(out, expected, "stdout of waves {}", args.join(" "));
        assert_eq!(
            (code, err.as_str()),
            (ExitCode::SUCCESS, ""),
            "waves {}",
            args.join(" ")
        );
    };
    ok(
        &["info", ICARUS],
        "field        value\ndate         Sat Nov 28 17:06:59 2026\nversion      Icarus Verilog\ntimescale    1ps\n\
         vars         14\nsignals      10\nchanges      75\nend_time_ps  112000\n",
    );
    ok(
        &["list", VERILATOR, "count"],
        "path          width  kind  id\ntb.count          8  wire  %\ntb.dut.count      8  wire  %\n",
    );
    ok(
        &["value", ICARUS, "tb.count", "25ns"],
        "path      time_ps  value\ntb.count    25000  8'h01\n",
    );
    ok(
        &["value", VERILATOR, "zbus", "0"],
        "path     time_ps  value\ntb.zbus        0  4'h0\n",
    );
    ok(
        &["query", ICARUS, "rise(clk) where !en & rst_n", "-f", "json"],
        "[\n  {\"time_ps\":15000},\n  {\"time_ps\":65000},\n  {\"time_ps\":75000}\n]\n",
    );
    ok(
        &["query", ICARUS, "count rise(clk) where en"],
        "count\n    7\n",
    );
    ok(
        &["query", ICARUS, "first rise(clk) where en", "-f", "csv"],
        "time_ps\n25000\n",
    );
    let bare = TempFile::new(
        "bare.vcd",
        "$scope module t $end\n$var wire 1 ! a $end\n$upscope $end\n$enddefinitions $end\n#10 1!\n",
    );
    ok(&["query", bare.path(), "rise(a)"], "time\n  10\n");
}

#[test]
fn exit_codes() {
    let late = TempFile::new(
        "late.vcd",
        "$timescale 1ns $end\n$scope module t $end\n$var wire 1 ! a $end\n$upscope $end\n$enddefinitions $end\n#10 1!\n",
    );
    let bad = TempFile::new("bad.vcd", "$scope module t $end\n$var wire x ! a $end\n");
    let cases: [(&[&str], u8); 20] = [
        (&["info", ICARUS], 0),
        (&["list", ICARUS], 0),
        (&["list", ICARUS, "nothing-matches"], 1),
        (&["value", ICARUS, "tb.count", "25ns"], 0),
        (&["value", late.path(), "a", "5"], 1),
        (&["query", ICARUS, "count rise(clk)"], 0),
        (&["query", ICARUS, "count rise(wrap)"], 1),
        (&["query", ICARUS, "first rise(wrap)"], 1),
        (&["query", ICARUS, "rise(wrap)"], 1),
        (&["query", ICARUS, "rise(count)"], 2),
        (&["query", ICARUS, "rise(nope)"], 2),
        (&["query", ICARUS, "rise(r)"], 2),
        (&["query", ICARUS, "count rise(clk) wher en"], 2),
        (&["value", ICARUS, "tb.count", "1fs"], 2),
        (&["value", ICARUS, "tb.count", "soon"], 2),
        (&["--loud", "info", ICARUS], 2),
        (&[], 2),
        (&["info", "tests/data/no-such-file.vcd"], 3),
        (&["info", bad.path()], 3),
        (&["--help"], 0),
    ];
    for (args, code) in cases {
        assert_eq!(
            waves(args).0,
            ExitCode::from(code),
            "waves {}",
            args.join(" ")
        );
    }
}

#[test]
fn messages() {
    let first = |args: &[&str]| waves(args).2.lines().next().unwrap_or("").to_string();
    let (_, out, err) = waves(&["query", ICARUS, "first rise(wrap)"]);
    assert_eq!(
        (out.as_str(), err.as_str()),
        ("time_ps\n", ""),
        "nothing found is not an error"
    );
    let (_, _, err) = waves(&["query", ICARUS, "count rise(clk) wher en"]);
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines,
        [
            "waves: query syntax error at column 17: unexpected `wher`",
            "  count rise(clk) wher en",
            "                  ^"
        ]
    );
    assert_eq!(
        first(&["query", ICARUS, "rise(count)"]),
        "waves: `count` matches tb.count, tb.dut.count"
    );
    let usage: Vec<String> = waves(&["--loud", "info", ICARUS])
        .2
        .lines()
        .map(String::from)
        .collect();
    assert_eq!(
        usage,
        ["waves: unknown option `--loud`", "try `waves --help`"]
    );
    assert_eq!(
        first(&["info", "tests/data/no-such-file.vcd"]),
        "waves: tests/data/no-such-file.vcd: No such file or directory (os error 2)"
    );
    let bad = TempFile::new(
        "messages.vcd",
        "$scope module t $end\n$var wire x ! a $end\n",
    );
    assert_eq!(
        first(&["info", bad.path()]),
        format!(
            "waves: {}:2: bad $var width: invalid digit found in string",
            bad.path()
        )
    );
    assert_eq!(
        first(&["value", ICARUS, "tb.count", "soon"]),
        "waves: `soon` is not a time"
    );
}

fn binary() -> Process {
    Process::new(env!("CARGO_BIN_EXE_waves"))
}

#[test]
fn stdin() {
    let mut child = binary()
        .args(["query", "-", "count rise(clk)", "-f", "csv"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the waves binary");
    let mut input = child.stdin.take().expect("stdin");
    input
        .write_all(common::fixture(common::VERILATOR).as_bytes())
        .expect("write the dump");
    drop(input);
    let out = child.wait_with_output().expect("waves finishes");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "count\n11\n");
    assert_eq!(
        out.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let named = binary()
        .args(["info", "-"])
        .stdin(Stdio::null())
        .output()
        .expect("run");
    assert_eq!(
        named.status.code(),
        Some(3),
        "an empty stdin is an input error"
    );
}

#[test]
fn broken_pipe() {
    let dump = TempFile::new("pipe.vcd", &common::generated(7, 100_000));
    let mut child = binary()
        .args(["query", dump.path(), "change(clk)"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run the waves binary");
    let mut stdout = BufReader::new(child.stdout.take().expect("stdout"));
    let mut line = String::new();
    stdout.read_line(&mut line).expect("the first line");
    assert_eq!(line, "time_ns\n");
    drop(stdout); // like `| head -1`: the reader goes away
    let out = child.wait_with_output().expect("waves finishes");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(
        (out.status.code(), err.as_ref()),
        (Some(0), ""),
        "a closed pipe ends quietly"
    );
}

#[test]
fn help() {
    let out = binary()
        .arg("--help")
        .output()
        .expect("run the waves binary");
    assert_eq!(out.status.code(), Some(0));
    assert!(
        String::from_utf8_lossy(&out.stdout).starts_with("usage: waves "),
        "--help prints the usage"
    );
}
