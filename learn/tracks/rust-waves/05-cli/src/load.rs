//! Stage 5: loading from any `BufRead`, one line at a time.

use std::error::Error;
use std::fmt;
use std::io::{self, BufRead};

use crate::error::ParseError;
use crate::header::Header;
use crate::trace::Trace;

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    Parse(ParseError),
}

impl fmt::Display for LoadError {
    /// `Io`: "read failed". `Parse`: the `ParseError`'s message.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for LoadError::{self:?}")
    }
}

impl Error for LoadError {
    /// `Io`: the `io::Error`. `Parse`: the `ParseError`'s own source.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        todo!("LoadError::source")
    }
}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        todo!("From<io::Error>: {e}")
    }
}

impl From<ParseError> for LoadError {
    fn from(e: ParseError) -> Self {
        todo!("From<ParseError>: {e:?}")
    }
}

/// Reads lines until the header is complete. Returns it, the number of lines it used, and
/// whatever followed `$enddefinitions $end` on its last line.
pub fn read_header(reader: &mut impl BufRead) -> Result<(Header, usize, String), LoadError> {
    let _ = reader;
    todo!("read_header")
}

/// The same `Trace` as `Trace::parse`, read one line at a time into one reused buffer.
pub fn load(reader: impl BufRead) -> Result<Trace, LoadError> {
    let _ = reader;
    todo!("load")
}
