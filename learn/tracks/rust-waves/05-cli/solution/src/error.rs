//! Stage 2 (body variants from stage 3): what went wrong, and on which line.

use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

use crate::header::TimescaleError;
use crate::value::ValueError;

/// An error in a VCD file: what went wrong, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub kind: ErrorKind,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ErrorKind {
    UnexpectedEof {
        expected: &'static str,
    },
    Unexpected {
        found: String,
        expected: &'static str,
    },
    BadWidth(ParseIntError),
    BadTimescale(TimescaleError),
    UnbalancedUpscope,
    UnclosedScope(String),
    BadValue(ValueError),
    UnknownId(String),
    TimeWentBackwards {
        from: u64,
        to: u64,
    },
    TypeMismatch {
        id: String,
    },
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ErrorKind::UnexpectedEof { expected } => {
                write!(f, "unexpected end of input, expected {expected}")
            }
            ErrorKind::Unexpected { found, expected } => {
                write!(f, "expected {expected}, found `{found}`")
            }
            ErrorKind::BadWidth(_) => f.write_str("bad $var width"),
            ErrorKind::BadTimescale(_) => f.write_str("bad $timescale"),
            ErrorKind::UnbalancedUpscope => f.write_str("$upscope without a matching $scope"),
            ErrorKind::UnclosedScope(name) => {
                write!(f, "scope `{name}` is still open at $enddefinitions")
            }
            ErrorKind::BadValue(_) => f.write_str("bad value"),
            ErrorKind::UnknownId(id) => write!(f, "unknown id code `{id}`"),
            ErrorKind::TimeWentBackwards { from, to } => {
                write!(f, "time goes backwards from #{from} to #{to}")
            }
            ErrorKind::TypeMismatch { id } => write!(f, "wrong kind of value for `{id}`"),
        }
    }
}

impl Error for ErrorKind {
    // Display names the problem; the cause underneath comes from here, never both.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ErrorKind::BadWidth(e) => Some(e),
            ErrorKind::BadTimescale(e) => Some(e),
            ErrorKind::BadValue(e) => Some(e),
            _ => None,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.kind)
    }
}

impl Error for ParseError {
    // Display already printed the kind, so the chain goes on with the kind's own cause.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.kind.source()
    }
}

impl From<ParseIntError> for ErrorKind {
    fn from(e: ParseIntError) -> Self {
        ErrorKind::BadWidth(e)
    }
}

impl From<TimescaleError> for ErrorKind {
    fn from(e: TimescaleError) -> Self {
        ErrorKind::BadTimescale(e)
    }
}

impl From<ValueError> for ErrorKind {
    fn from(e: ValueError) -> Self {
        ErrorKind::BadValue(e)
    }
}

/// The error, then each of its sources, joined by ": ".
pub fn report(err: &dyn Error) -> String {
    let mut out = err.to_string();
    let mut cause = err.source();
    while let Some(e) = cause {
        out.push_str(": ");
        out.push_str(&e.to_string());
        cause = e.source();
    }
    out
}
