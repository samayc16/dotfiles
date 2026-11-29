//! Stage 2: the header as a typed model. The README's "Your task" has the rules.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::error::ParseError;
use crate::lexer::Lexer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeUnit {
    S,
    Ms,
    Us,
    Ns,
    Ps,
    Fs,
}

impl TimeUnit {
    /// `Ns` -> `"ns"`.
    pub fn as_str(self) -> &'static str {
        todo!("TimeUnit::as_str({self:?})")
    }

    /// One of this unit, in femtoseconds: `Ns` -> 1_000_000.
    pub fn femtos(self) -> u128 {
        todo!("TimeUnit::femtos({self:?})")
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
        let _ = f;
        todo!("Display for TimescaleError::{self:?}")
    }
}

impl Error for TimescaleError {}

impl FromStr for Timescale {
    type Err = TimescaleError;

    fn from_str(s: &str) -> Result<Timescale, TimescaleError> {
        todo!("Timescale::from_str({s:?})")
    }
}

impl fmt::Display for Timescale {
    /// `10ns`
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for Timescale")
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
        todo!("ScopeKind::from_word({word:?})")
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

impl VarKind {
    pub fn from_word(word: &str) -> VarKind {
        todo!("VarKind::from_word({word:?})")
    }

    /// The word back: `Wire` -> `"wire"`.
    pub fn name(&self) -> &str {
        todo!("VarKind::name({self:?})")
    }

    /// `Real` and `Realtime`.
    pub fn is_real(&self) -> bool {
        todo!("VarKind::is_real({self:?})")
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
    /// `parse_header(&mut Lexer::new(src))`
    pub fn parse(src: &str) -> Result<Header, ParseError> {
        parse_header(&mut Lexer::new(src))
    }
}

/// Reads declarations up to and including `$enddefinitions $end`, leaving the lexer on the body.
pub fn parse_header(lexer: &mut Lexer<'_>) -> Result<Header, ParseError> {
    let _ = lexer;
    todo!("parse_header")
}
