//! Stage 5: arguments, commands, messages and exit codes. The README has the rules.

use std::ffi::OsString;
use std::fmt;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::output::Format;

pub const USAGE: &str = "\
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
}

/// Stage 6 adds a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub command: Command,
    pub input: Input,
    pub format: Format,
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
        let _ = f;
        todo!("Display for ArgsError::{self:?}")
    }
}

impl std::error::Error for ArgsError {}

pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Args, ArgsError> {
    let args: Vec<OsString> = args.into_iter().collect();
    todo!("parse_args({args:?})")
}

/// Runs one command line; flushes `out` before it returns.
pub fn run(
    args: impl IntoIterator<Item = OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> ExitCode {
    let _ = (out, err);
    let args: Vec<OsString> = args.into_iter().collect();
    todo!("run({args:?})")
}
