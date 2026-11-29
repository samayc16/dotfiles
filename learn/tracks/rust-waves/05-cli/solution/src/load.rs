//! Stage 5: loading from any `BufRead`, one line at a time.

use std::error::Error;
use std::fmt;
use std::io::{self, BufRead};

use crate::error::{ErrorKind, ParseError};
use crate::header::Header;
use crate::lexer::{Keyword, Lexer, Mode, Token};
use crate::trace::{Builder, Trace};

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    Parse(ParseError),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::Io(_) => f.write_str("read failed"),
            LoadError::Parse(e) => write!(f, "{e}"),
        }
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            LoadError::Io(e) => Some(e),
            LoadError::Parse(e) => e.source(),
        }
    }
}

impl From<io::Error> for LoadError {
    fn from(e: io::Error) -> Self {
        LoadError::Io(e)
    }
}

impl From<ParseError> for LoadError {
    fn from(e: ParseError) -> Self {
        LoadError::Parse(e)
    }
}

/// Reads lines until the header is complete. Returns it, the number of lines it used, and
/// whatever followed `$enddefinitions $end` on its last line.
pub fn read_header(reader: &mut impl BufRead) -> Result<(Header, usize, String), LoadError> {
    let mut text = String::new();
    let mut lines = 0;
    let mut mode = Mode::Top;
    let mut after_enddefinitions = false;
    loop {
        let start = text.len();
        if reader.read_line(&mut text)? == 0 {
            // The input ended inside the header: let the parser say what is missing.
            return Err(Header::parse(&text).err().map_or_else(
                || LoadError::Io(io::ErrorKind::UnexpectedEof.into()),
                LoadError::Parse,
            ));
        }
        lines += 1;
        let mut lexer = Lexer::resume(&text[start..], mode, lines);
        while let Some(token) = lexer.next() {
            match token {
                Token::Keyword(Keyword::EndDefinitions) => after_enddefinitions = true,
                Token::Keyword(Keyword::End) if after_enddefinitions => {
                    let rest = lexer.rest().to_string();
                    let header_len = text.len() - rest.len();
                    return Ok((Header::parse(&text[..header_len])?, lines, rest));
                }
                _ => {}
            }
        }
        mode = lexer.mode();
    }
}

/// The same `Trace` as `Trace::parse`, read one line at a time into one reused buffer.
pub fn load(mut reader: impl BufRead) -> Result<Trace, LoadError> {
    let (header, mut line_no, mut line) = read_header(&mut reader)?;
    let mut builder = Builder::new(header);
    let mut mode = Mode::Top;
    loop {
        let mut lexer = Lexer::resume(&line, mode, line_no);
        while let Some(token) = lexer.next() {
            builder.feed(token).map_err(|kind: ErrorKind| ParseError {
                line: lexer.line(),
                kind,
            })?;
        }
        mode = lexer.mode();
        line.clear(); // keeps the capacity: the next line reuses the buffer
        if reader.read_line(&mut line)? == 0 {
            return Ok(builder.finish());
        }
        line_no += 1;
    }
}
