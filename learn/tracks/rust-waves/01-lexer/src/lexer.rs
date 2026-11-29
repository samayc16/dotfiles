//! Stage 1: a zero-copy VCD lexer. The README's "Your task" has the rules.

use std::iter::FusedIterator;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keyword {
    Comment,
    Date,
    Version,
    Timescale,
    Scope,
    Upscope,
    Var,
    EndDefinitions,
    DumpVars,
    DumpAll,
    DumpOn,
    DumpOff,
    End,
}

impl Keyword {
    /// `"$var"` -> `Some(Var)`; `"var"` and `"$END"` -> `None`.
    pub fn from_word(word: &str) -> Option<Keyword> {
        todo!("Keyword::from_word({word:?})")
    }

    /// `Var` -> `"$var"`.
    pub fn as_str(self) -> &'static str {
        todo!("Keyword::as_str({self:?})")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Top,
    Words,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token<'a> {
    /// A known `$keyword`.
    Keyword(Keyword),
    /// Another `$word` outside a command, such as `$attrbegin`.
    UnknownKeyword(&'a str),
    /// The trimmed body of `$comment`, `$date` or `$version`.
    Text(&'a str),
    /// A word inside a command, or anything that isn't something else.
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

pub struct Lexer<'a> {
    // A suggestion: the input, a byte position in it, the line at that position, the line
    // the last token started on, and the mode. Change these as you like.
    src: &'a str,
    pos: usize,
    at_line: usize,
    line: usize,
    mode: Mode,
}

impl<'a> Lexer<'a> {
    /// The same as `resume(src, Mode::Top, 1)`.
    pub fn new(src: &'a str) -> Lexer<'a> {
        Lexer::resume(src, Mode::Top, 1)
    }

    /// Lexes `src`, whose first line is line `line` of the file, starting in `mode`.
    pub fn resume(src: &'a str, mode: Mode, line: usize) -> Lexer<'a> {
        Lexer {
            src,
            pos: 0,
            at_line: line,
            line,
            mode,
        }
    }

    /// The line the last token returned started on.
    pub fn line(&self) -> usize {
        todo!("Lexer::line")
    }

    /// The mode the next token will be read in.
    pub fn mode(&self) -> Mode {
        todo!("Lexer::mode")
    }

    /// The input not consumed yet.
    pub fn rest(&self) -> &'a str {
        todo!("Lexer::rest")
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        todo!("Lexer::next")
    }
}

impl FusedIterator for Lexer<'_> {}
