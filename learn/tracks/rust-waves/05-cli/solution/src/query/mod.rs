//! Stage 4: the query language. `parse` turns text into a `Query`; `eval` runs it.

mod eval;
mod parse;

use std::error::Error;
use std::fmt;

use crate::header::{TimeUnit, Timescale};

pub use eval::{logic_eq, truth};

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
        match self {
            QueryError::Syntax { at, message } => {
                write!(f, "query syntax error at column {}: {message}", at + 1)
            }
            QueryError::UnknownSignal(name) => write!(f, "no signal matches `{name}`"),
            QueryError::Ambiguous { name, candidates } => {
                write!(f, "`{name}` matches {}", candidates.join(", "))
            }
            QueryError::RealSignal(name) => write!(f, "`{name}` is a real; queries work on bits"),
            QueryError::NoTimescale => {
                f.write_str("this dump has no $timescale: give times in ticks, without a unit")
            }
            QueryError::NotWhole(t) => write!(f, "`{t}` is not a whole number of ticks"),
        }
    }
}

impl Error for QueryError {}

impl TimeLit {
    /// This time in ticks of `timescale`; a literal without a unit is already in ticks.
    pub fn ticks(self, timescale: Option<Timescale>) -> Result<u64, QueryError> {
        let Some(unit) = self.unit else {
            return Ok(self.value);
        };
        let ts = timescale.ok_or(QueryError::NoTimescale)?;
        let tick = u128::from(ts.magnitude) * ts.unit.femtos();
        let femtos = u128::from(self.value) * unit.femtos();
        if femtos % tick != 0 {
            return Err(QueryError::NotWhole(self));
        }
        u64::try_from(femtos / tick).map_err(|_| QueryError::NotWhole(self))
    }
}

// ── canonical printing ───────────────────────────────────────────────────────

fn precedence(e: &Expr) -> u8 {
    match e {
        Expr::Or(..) => 1,
        Expr::And(..) => 2,
        Expr::Not(_) => 3,
        Expr::Eq(..) | Expr::Ne(..) => 4,
        Expr::Signal(_) | Expr::Number(_) => 5,
    }
}

/// Prints `e`, in parentheses if it binds less tightly than its position needs.
fn child(f: &mut fmt::Formatter<'_>, e: &Expr, min: u8) -> fmt::Result {
    if precedence(e) < min {
        write!(f, "({e})")
    } else {
        write!(f, "{e}")
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Signal(name) => f.write_str(name),
            Expr::Number(n) => write!(f, "{n}"),
            Expr::Not(e) => {
                f.write_str("!")?;
                child(f, e, 3)
            }
            // Left-associative: a right child of the same level keeps its parentheses.
            Expr::And(a, b) => {
                child(f, a, 2)?;
                f.write_str(" & ")?;
                child(f, b, 3)
            }
            Expr::Or(a, b) => {
                child(f, a, 1)?;
                f.write_str(" | ")?;
                child(f, b, 2)
            }
            Expr::Eq(a, b) | Expr::Ne(a, b) => {
                child(f, a, 5)?;
                f.write_str(if matches!(self, Expr::Eq(..)) {
                    " == "
                } else {
                    " != "
                })?;
                child(f, b, 5)
            }
        }
    }
}

impl fmt::Display for TimeLit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}",
            self.value,
            self.unit.map_or("", TimeUnit::as_str)
        )
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.agg {
            Agg::List => {}
            Agg::Count => f.write_str("count ")?,
            Agg::First => f.write_str("first ")?,
            Agg::Last => f.write_str("last ")?,
        }
        let edge = match self.event.edge {
            Edge::Rise => "rise",
            Edge::Fall => "fall",
            Edge::Change => "change",
        };
        write!(f, "{edge}({})", self.event.signal)?;
        if let Some(cond) = &self.cond {
            write!(f, " where {cond}")?;
        }
        let Window { start, end } = self.window;
        if start.is_some() || end.is_some() {
            f.write_str(" in ")?;
            if let Some(s) = start {
                write!(f, "{s}")?;
            }
            f.write_str("..")?;
            if let Some(e) = end {
                write!(f, "{e}")?;
            }
        }
        Ok(())
    }
}
