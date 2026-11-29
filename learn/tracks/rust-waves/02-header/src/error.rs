//! Stage 2: what went wrong, and on which line. The README lists every message.

use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

use crate::header::TimescaleError;
use crate::lexer::Token;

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
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for ErrorKind::{self:?}")
    }
}

impl Error for ErrorKind {
    /// The inner error of `BadWidth` and `BadTimescale`; `None` for the others.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!("ErrorKind::source")
    }
}

impl fmt::Display for ParseError {
    /// `line {line}: {kind}`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for ParseError")
    }
}

impl Error for ParseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!("ParseError::source")
    }
}

impl From<ParseIntError> for ErrorKind {
    fn from(e: ParseIntError) -> Self {
        todo!("From<ParseIntError>: {e}")
    }
}

impl From<TimescaleError> for ErrorKind {
    fn from(e: TimescaleError) -> Self {
        todo!("From<TimescaleError>: {e:?}")
    }
}

/// The error, then each of its sources, joined by ": ".
pub fn report(err: &dyn Error) -> String {
    let _ = err;
    todo!("report")
}

// Errors quote the token they choke on. This impl can stay here, or move to src/lexer.rs.
impl fmt::Display for Token<'_> {
    /// As written: `$var`, `wire`, `#5`, `1!`, `b10 $`, `r0.5 (`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for Token::{self:?}")
    }
}
