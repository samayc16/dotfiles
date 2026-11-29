//! Stage 2: the header as a typed model.

use std::error::Error;
use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use crate::error::{ErrorKind, ParseError};
use crate::lexer::{Keyword, Lexer, Token};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    S,
    Ms,
    Us,
    Ns,
    Ps,
    Fs,
}

const UNITS: [(TimeUnit, &str, u128); 6] = [
    (TimeUnit::S, "s", 1_000_000_000_000_000),
    (TimeUnit::Ms, "ms", 1_000_000_000_000),
    (TimeUnit::Us, "us", 1_000_000_000),
    (TimeUnit::Ns, "ns", 1_000_000),
    (TimeUnit::Ps, "ps", 1_000),
    (TimeUnit::Fs, "fs", 1),
];

impl TimeUnit {
    pub fn as_str(self) -> &'static str {
        UNITS.iter().find(|u| u.0 == self).map_or("s", |u| u.1)
    }

    /// One of this unit, in femtoseconds.
    pub fn femtos(self) -> u128 {
        UNITS.iter().find(|u| u.0 == self).map_or(1, |u| u.2)
    }

    pub(crate) fn from_name(name: &str) -> Option<TimeUnit> {
        UNITS.iter().find(|u| u.1 == name).map(|u| u.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timescale {
    pub magnitude: u32,
    pub unit: TimeUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimescaleError {
    Empty,
    Magnitude(String),
    Unit(String),
}

impl fmt::Display for TimescaleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimescaleError::Empty => f.write_str("no time given"),
            TimescaleError::Magnitude(m) => {
                write!(f, "magnitude must be 1, 10 or 100, found `{m}`")
            }
            TimescaleError::Unit(u) => write!(f, "unknown time unit `{u}`"),
        }
    }
}

impl Error for TimescaleError {}

impl FromStr for Timescale {
    type Err = TimescaleError;

    fn from_str(s: &str) -> Result<Timescale, TimescaleError> {
        let s = s.trim();
        if s.is_empty() {
            return Err(TimescaleError::Empty);
        }
        let split = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
        let (digits, unit) = (&s[..split], s[split..].trim_start());
        let magnitude = match digits {
            "1" => 1,
            "10" => 10,
            "100" => 100,
            _ => return Err(TimescaleError::Magnitude(digits.to_string())),
        };
        let unit =
            TimeUnit::from_name(unit).ok_or_else(|| TimescaleError::Unit(unit.to_string()))?;
        Ok(Timescale { magnitude, unit })
    }
}

impl fmt::Display for Timescale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.magnitude, self.unit.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeKind {
    Module,
    Task,
    Function,
    Begin,
    Fork,
    Other(String),
}

impl ScopeKind {
    pub fn from_word(word: &str) -> ScopeKind {
        match word {
            "module" => ScopeKind::Module,
            "task" => ScopeKind::Task,
            "function" => ScopeKind::Function,
            "begin" => ScopeKind::Begin,
            "fork" => ScopeKind::Fork,
            other => ScopeKind::Other(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarKind {
    Event,
    Integer,
    Parameter,
    Real,
    Realtime,
    Reg,
    Supply0,
    Supply1,
    Time,
    Tri,
    Triand,
    Trior,
    Trireg,
    Tri0,
    Tri1,
    Wand,
    Wire,
    Wor,
    Other(String),
}

const VAR_KINDS: [(VarKind, &str); 18] = [
    (VarKind::Event, "event"),
    (VarKind::Integer, "integer"),
    (VarKind::Parameter, "parameter"),
    (VarKind::Real, "real"),
    (VarKind::Realtime, "realtime"),
    (VarKind::Reg, "reg"),
    (VarKind::Supply0, "supply0"),
    (VarKind::Supply1, "supply1"),
    (VarKind::Time, "time"),
    (VarKind::Tri, "tri"),
    (VarKind::Triand, "triand"),
    (VarKind::Trior, "trior"),
    (VarKind::Trireg, "trireg"),
    (VarKind::Tri0, "tri0"),
    (VarKind::Tri1, "tri1"),
    (VarKind::Wand, "wand"),
    (VarKind::Wire, "wire"),
    (VarKind::Wor, "wor"),
];

impl VarKind {
    pub fn from_word(word: &str) -> VarKind {
        VAR_KINDS
            .iter()
            .find(|(_, w)| *w == word)
            .map_or_else(|| VarKind::Other(word.to_string()), |(k, _)| k.clone())
    }

    /// The word back: `Wire` -> `"wire"`.
    pub fn name(&self) -> &str {
        match self {
            VarKind::Other(word) => word,
            known => VAR_KINDS
                .iter()
                .find(|(k, _)| k == known)
                .map_or("", |(_, w)| w),
        }
    }

    pub fn is_real(&self) -> bool {
        matches!(self, VarKind::Real | VarKind::Realtime)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Var {
    pub kind: VarKind,
    pub width: u32,
    pub id: String,
    pub name: String,
    pub index: Option<String>,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub kind: ScopeKind,
    pub name: String,
    /// Positions in `Header::vars`.
    pub vars: Vec<usize>,
    pub scopes: Vec<Scope>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Header {
    pub date: Option<String>,
    pub version: Option<String>,
    pub timescale: Option<Timescale>,
    pub comments: Vec<String>,
    pub scopes: Vec<Scope>,
    pub vars: Vec<Var>,
}

impl Header {
    pub fn parse(src: &str) -> Result<Header, ParseError> {
        parse_header(&mut Lexer::new(src))
    }
}

fn at(lexer: &Lexer<'_>, kind: ErrorKind) -> ParseError {
    ParseError {
        line: lexer.line(),
        kind,
    }
}

fn missing(lexer: &Lexer<'_>, found: Option<Token<'_>>, expected: &'static str) -> ParseError {
    match found {
        Some(token) => at(
            lexer,
            ErrorKind::Unexpected {
                found: token.to_string(),
                expected,
            },
        ),
        None => at(lexer, ErrorKind::UnexpectedEof { expected }),
    }
}

fn next_word<'a>(lexer: &mut Lexer<'a>, expected: &'static str) -> Result<&'a str, ParseError> {
    match lexer.next() {
        Some(Token::Word(word)) => Ok(word),
        other => Err(missing(lexer, other, expected)),
    }
}

fn expect_end(lexer: &mut Lexer<'_>) -> Result<(), ParseError> {
    match lexer.next() {
        Some(Token::Keyword(Keyword::End)) => Ok(()),
        other => Err(missing(lexer, other, "$end")),
    }
}

/// The words up to `$end`, each with its line.
fn words_to_end<'a>(lexer: &mut Lexer<'a>) -> Result<Vec<(&'a str, usize)>, ParseError> {
    let mut words = Vec::new();
    loop {
        match lexer.next() {
            Some(Token::Word(word)) => words.push((word, lexer.line())),
            Some(Token::Keyword(Keyword::End)) => return Ok(words),
            other => return Err(missing(lexer, other, "$end")),
        }
    }
}

/// The text of a `$date`, `$version` or `$comment`, up to its `$end`.
fn text_to_end(lexer: &mut Lexer<'_>) -> Result<String, ParseError> {
    let mut text = String::new();
    loop {
        match lexer.next() {
            Some(Token::Text(t)) => text.push_str(t),
            Some(Token::Keyword(Keyword::End)) => return Ok(text),
            other => return Err(missing(lexer, other, "$end")),
        }
    }
}

fn parse_var(lexer: &mut Lexer<'_>, open: &[Scope]) -> Result<Var, ParseError> {
    let kind = VarKind::from_word(next_word(lexer, "a var type")?);
    let width = next_word(lexer, "a width")?
        .parse::<NonZeroU32>()
        .map_err(|e| at(lexer, e.into()))?
        .get();
    let id = next_word(lexer, "an id code")?.to_string();
    let name = next_word(lexer, "a reference name")?.to_string();
    let extra = words_to_end(lexer)?;
    let index = match extra.first() {
        None => None,
        Some(&(first, line)) => {
            let joined: String = extra.iter().map(|(w, _)| *w).collect();
            if !(joined.starts_with('[') && joined.ends_with(']')) {
                let kind = ErrorKind::Unexpected {
                    found: first.to_string(),
                    expected: "$end",
                };
                return Err(ParseError { line, kind });
            }
            Some(joined)
        }
    };
    let path = open
        .iter()
        .map(|s| s.name.as_str())
        .chain([name.as_str()])
        .collect::<Vec<_>>()
        .join(".");
    Ok(Var {
        kind,
        width,
        id,
        name,
        index,
        path,
    })
}

/// Reads declarations up to and including `$enddefinitions $end`; the lexer is left on the body.
pub fn parse_header(lexer: &mut Lexer<'_>) -> Result<Header, ParseError> {
    let mut header = Header::default();
    let mut open: Vec<Scope> = Vec::new();
    loop {
        let Some(token) = lexer.next() else {
            return Err(at(
                lexer,
                ErrorKind::UnexpectedEof {
                    expected: "$enddefinitions",
                },
            ));
        };
        match token {
            Token::Keyword(Keyword::Date) => header.date = Some(text_to_end(lexer)?),
            Token::Keyword(Keyword::Version) => header.version = Some(text_to_end(lexer)?),
            Token::Keyword(Keyword::Comment) => header.comments.push(text_to_end(lexer)?),
            Token::Keyword(Keyword::Timescale) => {
                let line = lexer.line();
                let text: String = words_to_end(lexer)?.iter().map(|(w, _)| *w).collect();
                let timescale = text.parse::<Timescale>().map_err(|e| ParseError {
                    line,
                    kind: e.into(),
                })?;
                header.timescale = Some(timescale);
            }
            Token::Keyword(Keyword::Scope) => {
                let kind = ScopeKind::from_word(next_word(lexer, "a scope type")?);
                let name = next_word(lexer, "a scope name")?.to_string();
                expect_end(lexer)?;
                open.push(Scope {
                    kind,
                    name,
                    vars: Vec::new(),
                    scopes: Vec::new(),
                });
            }
            Token::Keyword(Keyword::Upscope) => {
                expect_end(lexer)?;
                let done = open
                    .pop()
                    .ok_or_else(|| at(lexer, ErrorKind::UnbalancedUpscope))?;
                match open.last_mut() {
                    Some(parent) => parent.scopes.push(done),
                    None => header.scopes.push(done),
                }
            }
            Token::Keyword(Keyword::Var) => {
                let var = parse_var(lexer, &open)?;
                if let Some(scope) = open.last_mut() {
                    scope.vars.push(header.vars.len());
                }
                header.vars.push(var);
            }
            Token::Keyword(Keyword::EndDefinitions) => {
                expect_end(lexer)?;
                if let Some(scope) = open.last() {
                    return Err(at(lexer, ErrorKind::UnclosedScope(scope.name.clone())));
                }
                return Ok(header);
            }
            Token::UnknownKeyword(_) => {
                // An extension such as `$attrbegin … $end`: skip it.
                while !matches!(lexer.next(), Some(Token::Keyword(Keyword::End)) | None) {}
            }
            other => {
                let found = other.to_string();
                return Err(at(
                    lexer,
                    ErrorKind::Unexpected {
                        found,
                        expected: "a declaration command",
                    },
                ));
            }
        }
    }
}
