//! Stage 5 (`-j` and `stats` from stage 6): arguments, commands, messages and exit codes.

use std::ffi::OsString;
use std::fmt;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use crate::error::report;
use crate::fast::{self, CountingReader, Options};
use crate::load::LoadError;
use crate::output::{self, Cell, Format, Table};
use crate::query::{Answer, Query, QueryError, TimeLit};
use crate::trace::Trace;

pub const USAGE: &str = "\
usage: waves <command> [options] <file|->
commands:
  info  FILE              header summary
  list  FILE [PATTERN]    paths containing PATTERN
  value FILE SIGNAL TIME  a value at TIME
                          (25ns, or 25000 ticks)
  query FILE QUERY        run a query, e.g.
                          'count rise(clk) where en'
  stats FILE              load time and throughput
options:
  -f, --format FORMAT     table (default), csv, json
  -j, --threads N         loader threads
                          (0, the default: all cores)
  -h, --help              show this help";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Stdin,
    Path(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help,
    Info,
    List { pattern: Option<String> },
    Value { signal: String, time: String },
    Query { query: String },
    Stats,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    pub input: Input,
    pub format: Format,
    pub threads: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

impl fmt::Display for ArgsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArgsError::NoCommand => f.write_str("no command given"),
            ArgsError::UnknownCommand(c) => write!(f, "unknown command `{c}`"),
            ArgsError::UnknownOption(o) => write!(f, "unknown option `{o}`"),
            ArgsError::MissingValue(o) => write!(f, "`{o}` needs a value"),
            ArgsError::BadValue { option, value } => {
                write!(f, "bad value `{value}` for `{option}`")
            }
            ArgsError::Missing(what) => write!(f, "missing {what}"),
            ArgsError::Extra(a) => write!(f, "unexpected argument `{a}`"),
            ArgsError::NotUtf8 => f.write_str("an argument is not valid UTF-8"),
        }
    }
}

impl std::error::Error for ArgsError {}

fn utf8(arg: OsString) -> Result<String, ArgsError> {
    arg.into_string().map_err(|_| ArgsError::NotUtf8)
}

pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Args, ArgsError> {
    let args: Vec<OsString> = args.into_iter().collect();
    // `-h` anywhere before `--` wins over everything else, mistakes included.
    let help = args
        .iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "-h" || a == "--help");
    if help {
        return Ok(Args {
            command: Command::Help,
            input: Input::Stdin,
            format: Format::Table,
            threads: 0,
        });
    }
    let mut format = Format::Table;
    let mut threads = 0;
    let mut positional: Vec<OsString> = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        // Options must be UTF-8; a file name needn't be, so positionals stay OsString.
        let Some(text) = arg.to_str() else {
            positional.push(arg);
            continue;
        };
        let (name, inline) = match text.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value.to_string())),
            _ => (text, None),
        };
        match name {
            "--" => positional.extend(args.by_ref()),
            "-f" | "--format" | "-j" | "--threads" => {
                let value = match inline {
                    Some(value) => value,
                    None => utf8(
                        args.next()
                            .ok_or_else(|| ArgsError::MissingValue(name.to_string()))?,
                    )?,
                };
                let bad = || ArgsError::BadValue {
                    option: name.to_string(),
                    value: value.clone(),
                };
                if name == "-f" || name == "--format" {
                    format = value.parse().map_err(|_| bad())?;
                } else {
                    threads = value.parse().map_err(|_| bad())?;
                }
            }
            _ if text.starts_with('-') && text != "-" => {
                return Err(ArgsError::UnknownOption(text.to_string()));
            }
            _ => positional.push(arg),
        }
    }
    let mut positional = positional.into_iter();
    let command = utf8(positional.next().ok_or(ArgsError::NoCommand)?)?;
    let input = match positional.next() {
        None => return Err(ArgsError::Missing("FILE")),
        Some(file) if file == "-" => Input::Stdin,
        Some(file) => Input::Path(PathBuf::from(file)),
    };
    let mut next = |what: &'static str| {
        positional
            .next()
            .ok_or(ArgsError::Missing(what))
            .and_then(utf8)
    };
    let command = match command.as_str() {
        "info" => Command::Info,
        "stats" => Command::Stats,
        "list" => Command::List {
            pattern: next("PATTERN").ok(),
        },
        "value" => Command::Value {
            signal: next("SIGNAL")?,
            time: next("TIME")?,
        },
        "query" => Command::Query {
            query: next("QUERY")?,
        },
        other => return Err(ArgsError::UnknownCommand(other.to_string())),
    };
    if let Some(extra) = positional.next() {
        return Err(ArgsError::Extra(extra.to_string_lossy().into_owned()));
    }
    Ok(Args {
        command,
        input,
        format,
        threads,
    })
}

/// Why a command failed, by the exit code it gets.
enum Failure {
    Usage(String),
    Input(String),
    Output(io::Error),
}

fn input_name(input: &Input) -> String {
    match input {
        Input::Stdin => "<stdin>".to_string(),
        Input::Path(path) => path.display().to_string(),
    }
}

fn open(input: &Input) -> io::Result<Box<dyn BufRead>> {
    Ok(match input {
        Input::Stdin => Box::new(io::stdin().lock()),
        Input::Path(path) => Box::new(BufReader::with_capacity(1 << 16, File::open(path)?)),
    })
}

/// The time column: named after the timescale's unit, holding ticks × magnitude.
fn time_column(trace: &Trace) -> (String, u64) {
    match trace.header().timescale {
        Some(ts) => (
            format!("time_{}", ts.unit.as_str()),
            u64::from(ts.magnitude),
        ),
        None => ("time".to_string(), 1),
    }
}

fn table(headers: &[&str], rows: Vec<Vec<Cell>>) -> Table {
    Table {
        headers: headers.iter().map(|h| h.to_string()).collect(),
        rows,
    }
}

fn text(s: impl Into<String>) -> Cell {
    Cell::Text(s.into())
}

fn query_error(query: &str, e: QueryError) -> Failure {
    match e {
        QueryError::Syntax { at, .. } => {
            Failure::Usage(format!("{e}\n  {query}\n  {}^", " ".repeat(at)))
        }
        other => Failure::Usage(other.to_string()),
    }
}

fn total_changes(trace: &Trace) -> u64 {
    let ids = trace
        .paths()
        .map(|(_, id)| id)
        .collect::<std::collections::BTreeSet<_>>();
    ids.into_iter()
        .map(|id| trace.changes(id).len() as u64)
        .sum()
}

/// Runs one command: `Ok(found something)`, or the failure.
fn execute(args: &Args, out: &mut dyn Write) -> Result<bool, Failure> {
    let name = input_name(&args.input);
    let reader = open(&args.input).map_err(|e| Failure::Input(format!("{name}: {e}")))?;
    let mut counted = CountingReader::new(reader);
    let threads = match args.threads {
        0 => std::thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    };
    let start = Instant::now();
    let trace = fast::load(
        &mut counted,
        &Options {
            threads,
            ..Options::default()
        },
    )
    .map_err(|e| match e {
        LoadError::Io(e) => Failure::Input(format!("{name}: {e}")),
        LoadError::Parse(p) => Failure::Input(format!("{name}:{}: {}", p.line, report(&p.kind))),
    })?;
    let took = start.elapsed();
    let (time_col, scale) = time_column(&trace);
    let (result, found) = match &args.command {
        Command::Help => (table(&[], Vec::new()), true),
        Command::Info => {
            let h = trace.header();
            let rows = vec![
                vec![text("date"), text(h.date.clone().unwrap_or_default())],
                vec![text("version"), text(h.version.clone().unwrap_or_default())],
                vec![
                    text("timescale"),
                    text(h.timescale.map(|t| t.to_string()).unwrap_or_default()),
                ],
                vec![text("vars"), Cell::Int(h.vars.len() as u64)],
                vec![text("signals"), Cell::Int(trace.signal_count() as u64)],
                vec![text("changes"), Cell::Int(total_changes(&trace))],
                vec![
                    text(time_col.replacen("time", "end_time", 1)),
                    Cell::Int(trace.end_time() * scale),
                ],
            ];
            (table(&["field", "value"], rows), true)
        }
        Command::Stats => {
            let bytes = counted.count();
            let mb_per_s = (bytes as f64 / 1e6 / took.as_secs_f64().max(1e-9)) as u64;
            let rows = [
                ("bytes", bytes),
                ("signals", trace.signal_count() as u64),
                ("changes", total_changes(&trace)),
                ("threads", threads as u64),
                ("load_ms", took.as_millis() as u64),
                ("mb_per_s", mb_per_s),
            ];
            let rows = rows
                .into_iter()
                .map(|(k, v)| vec![text(k), Cell::Int(v)])
                .collect();
            (table(&["field", "value"], rows), true)
        }
        Command::List { pattern } => {
            let rows: Vec<Vec<Cell>> = trace
                .header()
                .vars
                .iter()
                .filter(|v| pattern.as_deref().is_none_or(|p| v.path.contains(p)))
                .map(|v| {
                    let kind = v.kind.name().to_string();
                    vec![
                        text(v.path.clone()),
                        Cell::Int(u64::from(v.width)),
                        text(kind),
                        text(v.id.clone()),
                    ]
                })
                .collect();
            let found = !rows.is_empty();
            (table(&["path", "width", "kind", "id"], rows), found)
        }
        Command::Value { signal, time } => {
            let id = trace
                .resolve(signal)
                .map_err(|e| Failure::Usage(e.to_string()))?;
            let lit: TimeLit = time
                .parse()
                .map_err(|_| Failure::Usage(format!("`{time}` is not a time")))?;
            let t = lit
                .ticks(trace.header().timescale)
                .map_err(|e| Failure::Usage(e.to_string()))?;
            let path = trace
                .paths()
                .find(|&(_, i)| i == id)
                .map_or(signal.clone(), |(p, _)| p.to_string());
            let value = trace.value_at(id, t);
            let shown = value.map_or("-".to_string(), ToString::to_string);
            let rows = vec![vec![text(path), Cell::Int(t * scale), text(shown)]];
            (table(&["path", &time_col, "value"], rows), value.is_some())
        }
        Command::Query { query } => {
            let parsed: Query = query.parse().map_err(|e| query_error(query, e))?;
            match parsed.run(&trace).map_err(|e| query_error(query, e))? {
                Answer::Count(n) => (table(&["count"], vec![vec![Cell::Int(n as u64)]]), n > 0),
                Answer::Times(times) => {
                    let found = !times.is_empty();
                    let rows = times
                        .into_iter()
                        .map(|t| vec![Cell::Int(t * scale)])
                        .collect();
                    (table(&[&time_col], rows), found)
                }
                Answer::Time(t) => {
                    let rows = t.into_iter().map(|t| vec![Cell::Int(t * scale)]).collect();
                    (table(&[&time_col], rows), t.is_some())
                }
            }
        }
    };
    output::write(&result, args.format, out).map_err(Failure::Output)?;
    Ok(found)
}

/// Runs one command line. Exit codes: 0 found, 1 nothing found, 2 usage, 3 input.
pub fn run(
    args: impl IntoIterator<Item = OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    let args = match parse_args(args) {
        Ok(args) => args,
        Err(e) => {
            let _ = writeln!(err, "waves: {e}\ntry `waves --help`");
            return ExitCode::from(2);
        }
    };
    let result = if args.command == Command::Help {
        writeln!(out, "{USAGE}")
            .map(|()| true)
            .map_err(Failure::Output)
    } else {
        execute(&args, out)
    };
    let result = result.and_then(|found| out.flush().map(|()| found).map_err(Failure::Output));
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        // `waves … | head`: the reader went away, which is not an error worth a message.
        Err(Failure::Output(e)) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(Failure::Output(e)) => {
            let _ = writeln!(err, "waves: {e}");
            ExitCode::from(3)
        }
        Err(Failure::Usage(message)) => {
            let _ = writeln!(err, "waves: {message}");
            ExitCode::from(2)
        }
        Err(Failure::Input(message)) => {
            let _ = writeln!(err, "waves: {message}");
            ExitCode::from(3)
        }
    }
}
