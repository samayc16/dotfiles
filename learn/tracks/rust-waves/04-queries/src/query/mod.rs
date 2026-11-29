//! Stage 4: the query language. The README's "Your task" has the grammar and the rules.
//! Split this module into query/parse.rs and query/eval.rs if you like.

use std::error::Error;
use std::fmt;
use std::ops::{BitAnd, BitOr, Not};
use std::str::FromStr;

use crate::header::{TimeUnit, Timescale};
use crate::trace::{SignalId, Trace};
use crate::value::Bit;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agg {
    List,
    Count,
    First,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Rise,
    Fall,
    Change,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub edge: Edge,
    pub signal: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Signal(String),
    Number(u64),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Eq(Box<Expr>, Box<Expr>),
    Ne(Box<Expr>, Box<Expr>),
}

/// `100ns`, or `25000` ticks when there is no unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeLit {
    pub value: u64,
    pub unit: Option<TimeUnit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Window {
    pub start: Option<TimeLit>,
    pub end: Option<TimeLit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub agg: Agg,
    pub event: Event,
    pub cond: Option<Expr>,
    pub window: Window,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Times(Vec<u64>),
    Count(usize),
    Time(Option<u64>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryError {
    Syntax {
        at: usize,
        message: String,
    },
    UnknownSignal(String),
    Ambiguous {
        name: String,
        candidates: Vec<String>,
    },
    RealSignal(String),
    NoTimescale,
    NotWhole(TimeLit),
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for QueryError::{self:?}")
    }
}

impl Error for QueryError {}

impl FromStr for Query {
    type Err = QueryError;

    fn from_str(s: &str) -> Result<Query, QueryError> {
        todo!("parse the query {s:?}")
    }
}

impl FromStr for TimeLit {
    type Err = QueryError;

    fn from_str(s: &str) -> Result<TimeLit, QueryError> {
        todo!("parse the time {s:?}")
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for Query")
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for Expr")
    }
}

impl fmt::Display for TimeLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for TimeLit")
    }
}

impl TimeLit {
    /// This time in ticks of `timescale`; a literal without a unit is already in ticks.
    pub fn ticks(self, timescale: Option<Timescale>) -> Result<u64, QueryError> {
        todo!("TimeLit::ticks({self:?}, {timescale:?})")
    }
}

impl Query {
    /// The times of every event, lazily, in order. Borrows only the trace (`use<'t>`).
    pub fn events<'t>(
        &self,
        trace: &'t Trace,
    ) -> Result<impl DoubleEndedIterator<Item = u64> + use<'t>, QueryError> {
        let _ = trace;
        Ok((0..1).map(|_| -> u64 { todo!("Query::events") }))
    }

    pub fn run(&self, trace: &Trace) -> Result<Answer, QueryError> {
        let _ = trace;
        todo!("Query::run")
    }
}

/// SystemVerilog's logical value of a vector.
pub fn truth(bits: &[Bit]) -> Bit {
    todo!("truth({bits:?})")
}

/// SystemVerilog `==` on two vectors.
pub fn logic_eq(a: &[Bit], b: &[Bit]) -> Bit {
    todo!("logic_eq({a:?}, {b:?})")
}

// These belong with `Bit` and `Trace`. They start here so this stage compiles as it comes;
// keep them here or move them to src/value.rs and src/trace.rs (not both).

impl BitAnd for Bit {
    type Output = Bit;
    fn bitand(self, rhs: Bit) -> Bit {
        todo!("{self:?} & {rhs:?}")
    }
}

impl BitOr for Bit {
    type Output = Bit;
    fn bitor(self, rhs: Bit) -> Bit {
        todo!("{self:?} | {rhs:?}")
    }
}

impl Not for Bit {
    type Output = Bit;
    fn not(self) -> Bit {
        todo!("!{self:?}")
    }
}

impl Trace {
    /// An exact path, or a unique `.`-suffix of one (aliases of one signal count as one).
    pub fn resolve(&self, name: &str) -> Result<SignalId, QueryError> {
        todo!("Trace::resolve({name:?})")
    }
}
