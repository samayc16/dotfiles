//! Stage 1: a zero-copy VCD lexer.

use std::fmt;
use std::iter::FusedIterator;

/// The keywords of IEEE 1364 §18 that the lexer knows by name.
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

const KEYWORDS: [(Keyword, &str); 13] = [
    (Keyword::Comment, "$comment"),
    (Keyword::Date, "$date"),
    (Keyword::Version, "$version"),
    (Keyword::Timescale, "$timescale"),
    (Keyword::Scope, "$scope"),
    (Keyword::Upscope, "$upscope"),
    (Keyword::Var, "$var"),
    (Keyword::EndDefinitions, "$enddefinitions"),
    (Keyword::DumpVars, "$dumpvars"),
    (Keyword::DumpAll, "$dumpall"),
    (Keyword::DumpOn, "$dumpon"),
    (Keyword::DumpOff, "$dumpoff"),
    (Keyword::End, "$end"),
];

impl Keyword {
    /// `"$var"` -> `Some(Var)`; anything else, `"var"` and `"$END"` included, -> `None`.
    pub fn from_word(word: &str) -> Option<Keyword> {
        KEYWORDS.iter().find(|(_, w)| *w == word).map(|(k, _)| *k)
    }

    /// `Var` -> `"$var"`.
    pub fn as_str(self) -> &'static str {
        KEYWORDS
            .iter()
            .find(|(k, _)| *k == self)
            .map_or("$end", |(_, w)| w)
    }

    fn mode_after(self) -> Mode {
        match self {
            Keyword::Comment | Keyword::Date | Keyword::Version => Mode::Text,
            Keyword::Timescale
            | Keyword::Scope
            | Keyword::Upscope
            | Keyword::Var
            | Keyword::EndDefinitions => Mode::Words,
            Keyword::DumpVars
            | Keyword::DumpAll
            | Keyword::DumpOn
            | Keyword::DumpOff
            | Keyword::End => Mode::Top,
        }
    }
}

/// What the next word means: it depends on the command the lexer is inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Between commands: keywords, `#time`s and value changes.
    Top,
    /// Inside `$scope`, `$var`, `$timescale`, …: plain words up to `$end`.
    Words,
    /// Inside `$comment`, `$date`, `$version`: free text up to `$end`.
    Text,
}

/// One token, borrowed from the input.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Token<'a> {
    Keyword(Keyword),
    UnknownKeyword(&'a str),
    Text(&'a str),
    Word(&'a str),
    Time(u64),
    Scalar { value: char, id: &'a str },
    Vector { bits: &'a str, id: &'a str },
    Real { value: &'a str, id: &'a str },
}

impl fmt::Display for Token<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Keyword(k) => f.write_str(k.as_str()),
            Token::UnknownKeyword(w) | Token::Text(w) | Token::Word(w) => f.write_str(w),
            Token::Time(t) => write!(f, "#{t}"),
            Token::Scalar { value, id } => write!(f, "{value}{id}"),
            Token::Vector { bits, id } => write!(f, "b{bits} {id}"),
            Token::Real { value, id } => write!(f, "r{value} {id}"),
        }
    }
}

/// A streaming VCD tokenizer over `&'a str`. Tokens borrow the input, not the lexer.
pub struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    at_line: usize,
    line: usize,
    mode: Mode,
}

impl<'a> Lexer<'a> {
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
        self.line
    }

    /// The mode the next token will be read in.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The input not consumed yet.
    pub fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_space(&mut self) {
        let bytes = self.src.as_bytes();
        while let Some(&b) = bytes.get(self.pos) {
            if !b.is_ascii_whitespace() {
                break;
            }
            self.at_line += usize::from(b == b'\n');
            self.pos += 1;
        }
    }

    /// The next whitespace-separated word, if any. It starts and ends next to ASCII bytes (or
    /// the ends of the input), so slicing there is always on a char boundary.
    fn word(&mut self) -> Option<&'a str> {
        self.skip_space();
        let bytes = self.src.as_bytes();
        let start = self.pos;
        while self.pos < bytes.len() && !bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
        (self.pos > start).then(|| &self.src[start..self.pos])
    }

    /// Text mode: everything up to the next `$end` word, trimmed; `None` if that is empty.
    fn text(&mut self) -> Option<Token<'a>> {
        self.skip_space();
        let rest = &self.src[self.pos..];
        let end = find_end(rest);
        let text = rest[..end.unwrap_or(rest.len())].trim_end();
        let line = self.at_line;
        self.at_line += text.bytes().filter(|&b| b == b'\n').count();
        self.pos += text.len();
        if end.is_some() {
            self.mode = Mode::Top;
        }
        if text.is_empty() {
            return None;
        }
        self.line = line;
        Some(Token::Text(text))
    }

    fn keyword(&mut self, word: &'a str) -> Token<'a> {
        match Keyword::from_word(word) {
            Some(k) => {
                self.mode = k.mode_after();
                Token::Keyword(k)
            }
            None => {
                self.mode = Mode::Words;
                Token::UnknownKeyword(word)
            }
        }
    }

    fn classify(&mut self, word: &'a str) -> Token<'a> {
        if self.mode == Mode::Words {
            // Id codes may start with `$` (`$var wire 8 $ count $end`): only `$end` ends it.
            if word == "$end" {
                self.mode = Mode::Top;
                return Token::Keyword(Keyword::End);
            }
            return Token::Word(word);
        }
        if word.starts_with('$') {
            return self.keyword(word);
        }
        let (first, rest) = word.split_at(1);
        match first {
            // `u64::from_str` accepts a leading `+`, so check for digits first.
            "#" if !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()) => {
                rest.parse().map_or(Token::Word(word), Token::Time)
            }
            "0" | "1" | "x" | "X" | "z" | "Z" if !rest.is_empty() => {
                let value = char::from(word.as_bytes()[0]);
                Token::Scalar { value, id: rest }
            }
            "b" | "B" | "r" | "R" => {
                let saved = (self.pos, self.at_line);
                match self.word() {
                    Some(id) if first.eq_ignore_ascii_case("b") => Token::Vector { bits: rest, id },
                    Some(id) => Token::Real { value: rest, id },
                    None => {
                        (self.pos, self.at_line) = saved;
                        Token::Word(word)
                    }
                }
            }
            _ => Token::Word(word),
        }
    }
}

/// Byte offset of the first `$end` that is a whole word (whitespace or an end on each side).
fn find_end(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    s.match_indices("$end").map(|(i, _)| i).find(|&i| {
        let before = i
            .checked_sub(1)
            .is_none_or(|j| bytes[j].is_ascii_whitespace());
        before && bytes.get(i + 4).is_none_or(u8::is_ascii_whitespace)
    })
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        if self.mode == Mode::Text {
            if let Some(text) = self.text() {
                return Some(text);
            }
            if self.mode == Mode::Text {
                return None; // the input ended inside the text
            }
        }
        self.skip_space();
        let line = self.at_line;
        let word = self.word()?;
        self.line = line;
        Some(self.classify(word))
    }
}

impl FusedIterator for Lexer<'_> {}
