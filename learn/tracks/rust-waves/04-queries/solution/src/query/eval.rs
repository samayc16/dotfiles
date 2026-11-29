//! Running a `Query`: names resolved and the condition compiled to closures once, then a lazy
//! iterator over the event times.

use super::{Agg, Answer, Edge, Expr, Query, QueryError};
use crate::trace::{SignalId, Trace};
use crate::value::{Bit, Value};

/// SystemVerilog's logical value of a vector: any 1 is true, all 0 is false, else unknown.
pub fn truth(bits: &[Bit]) -> Bit {
    if bits.contains(&Bit::One) {
        Bit::One
    } else if bits.iter().all(|&b| b == Bit::Zero) {
        Bit::Zero
    } else {
        Bit::X
    }
}

/// SystemVerilog `==` (IEEE 1800 §11.4.5): a definite mismatch is 0; otherwise any x or z
/// makes it x. The shorter operand is zero-extended on the left.
pub fn logic_eq(a: &[Bit], b: &[Bit]) -> Bit {
    let n = a.len().max(b.len());
    let at = |v: &[Bit], i: usize| {
        if i < v.len() {
            v[v.len() - 1 - i]
        } else {
            Bit::Zero
        }
    };
    let mut unknown = false;
    for i in 0..n {
        let (x, y) = (at(a, i), at(b, i));
        if x.is_known() && y.is_known() {
            if x != y {
                return Bit::Zero;
            }
        } else {
            unknown = true;
        }
    }
    if unknown { Bit::X } else { Bit::One }
}

fn bits_signal(trace: &Trace, name: &str) -> Result<SignalId, QueryError> {
    let id = trace.resolve(name)?;
    if trace.is_real(id) {
        Err(QueryError::RealSignal(name.to_string()))
    } else {
        Ok(id)
    }
}

type Cond<'t> = Box<dyn Fn(u64) -> Bit + 't>;
type Operand<'t> = Box<dyn Fn(u64) -> Vec<Bit> + 't>;

/// Compiles a condition once; the closure reads each signal's value just before `t`.
fn compile<'t>(e: &Expr, trace: &'t Trace) -> Result<Cond<'t>, QueryError> {
    Ok(match e {
        Expr::Signal(name) => {
            let id = bits_signal(trace, name)?;
            Box::new(move |t| {
                trace
                    .value_before(id, t)
                    .map_or(Bit::X, |v| truth(v.bits()))
            })
        }
        &Expr::Number(n) => {
            let b = if n == 0 { Bit::Zero } else { Bit::One };
            Box::new(move |_| b)
        }
        Expr::Not(a) => {
            let a = compile(a, trace)?;
            Box::new(move |t| !a(t))
        }
        Expr::And(a, b) => {
            let (a, b) = (compile(a, trace)?, compile(b, trace)?);
            Box::new(move |t| a(t) & b(t))
        }
        Expr::Or(a, b) => {
            let (a, b) = (compile(a, trace)?, compile(b, trace)?);
            Box::new(move |t| a(t) | b(t))
        }
        Expr::Eq(a, b) => {
            let (a, b) = (operand(a, trace)?, operand(b, trace)?);
            Box::new(move |t| logic_eq(&a(t), &b(t)))
        }
        Expr::Ne(a, b) => {
            let (a, b) = (operand(a, trace)?, operand(b, trace)?);
            Box::new(move |t| !logic_eq(&a(t), &b(t)))
        }
    })
}

/// An operand of `==`: a signal's bits, a number's 64 bits, or a condition's one bit.
fn operand<'t>(e: &Expr, trace: &'t Trace) -> Result<Operand<'t>, QueryError> {
    Ok(match e {
        Expr::Signal(name) => {
            let id = bits_signal(trace, name)?;
            let width = trace.width(id) as usize;
            Box::new(move |t| {
                trace
                    .value_before(id, t)
                    .map_or_else(|| vec![Bit::X; width], |v| v.bits().to_vec())
            })
        }
        &Expr::Number(n) => {
            let bits: Vec<Bit> = (0..64)
                .rev()
                .map(|i| if n >> i & 1 == 1 { Bit::One } else { Bit::Zero })
                .collect();
            Box::new(move |_| bits.clone())
        }
        other => {
            let cond = compile(other, trace)?;
            Box::new(move |t| vec![cond(t)])
        }
    })
}

/// Whether a change from `before` (x if there is none) to `now` is an `edge`.
fn fires(edge: Edge, before: Option<&Value>, now: &Value) -> bool {
    let lsb = |v: Option<&Value>| v.and_then(|v| v.bits().last().copied()).unwrap_or(Bit::X);
    let (b, n) = (lsb(before), lsb(Some(now)));
    let unknown = |x: Bit| !x.is_known();
    match edge {
        Edge::Rise => (b == Bit::Zero && n != Bit::Zero) || (unknown(b) && n == Bit::One),
        Edge::Fall => (b == Bit::One && n != Bit::One) || (unknown(b) && n == Bit::Zero),
        Edge::Change => match before {
            Some(before) => before != now,
            None => !now.bits().iter().all(|&x| x == Bit::X),
        },
    }
}

impl Query {
    /// The times of every event, lazily, in order. Borrows only the trace (`use<'t>`).
    pub fn events<'t>(
        &self,
        trace: &'t Trace,
    ) -> Result<impl DoubleEndedIterator<Item = u64> + use<'t>, QueryError> {
        let id = bits_signal(trace, &self.event.signal)?;
        let cond = self.cond.as_ref().map(|c| compile(c, trace)).transpose()?;
        let timescale = trace.header().timescale;
        let start = self
            .window
            .start
            .map(|t| t.ticks(timescale))
            .transpose()?
            .unwrap_or(0);
        let end = self.window.end.map(|t| t.ticks(timescale)).transpose()?;
        let changes = trace.changes(id);
        // Binary search for the window; the change just before `lo` is read as a "before".
        let lo = changes.partition_point(|c| c.time < start);
        let hi = end
            .map_or(changes.len(), |e| changes.partition_point(|c| c.time < e))
            .max(lo);
        let edge = self.event.edge;
        Ok((lo..hi)
            .filter(move |&i| {
                fires(
                    edge,
                    i.checked_sub(1).map(|j| &changes[j].value),
                    &changes[i].value,
                )
            })
            .map(move |i| changes[i].time)
            .filter(move |&t| cond.as_ref().is_none_or(|c| c(t) == Bit::One)))
    }

    pub fn run(&self, trace: &Trace) -> Result<Answer, QueryError> {
        let mut events = self.events(trace)?;
        Ok(match self.agg {
            Agg::List => Answer::Times(events.collect()),
            Agg::Count => Answer::Count(events.count()),
            Agg::First => Answer::Time(events.next()),
            Agg::Last => Answer::Time(events.next_back()),
        })
    }
}
