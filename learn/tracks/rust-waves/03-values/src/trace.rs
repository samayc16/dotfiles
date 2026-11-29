//! Stage 3: the whole dump in memory, one sorted change list per signal.

use std::collections::HashMap;

use crate::error::ParseError;
use crate::header::Header;
use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SignalId(u32);

impl SignalId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub time: u64,
    pub value: Value,
}

// A suggested layout: change it as you like, only the methods below are checked.
#[derive(Debug, Clone, PartialEq)]
struct Signal {
    width: u32,
    real: bool,
    changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    header: Header,
    /// One per distinct id code, numbered in the order of each code's first `$var`.
    signals: Vec<Signal>,
    by_path: HashMap<String, SignalId>,
    by_code: HashMap<String, SignalId>,
    end_time: u64,
}

impl Trace {
    pub fn parse(src: &str) -> Result<Trace, ParseError> {
        todo!("Trace::parse of {} bytes", src.len())
    }

    pub fn header(&self) -> &Header {
        todo!("Trace::header")
    }

    /// The exact path.
    pub fn signal(&self, path: &str) -> Option<SignalId> {
        todo!("Trace::signal({path:?})")
    }

    /// Distinct id codes.
    pub fn signal_count(&self) -> usize {
        todo!("Trace::signal_count")
    }

    pub fn width(&self, id: SignalId) -> u32 {
        todo!("Trace::width({id:?})")
    }

    pub fn is_real(&self, id: SignalId) -> bool {
        todo!("Trace::is_real({id:?})")
    }

    pub fn changes(&self, id: SignalId) -> &[Change] {
        todo!("Trace::changes({id:?})")
    }

    /// The value of the last change at or before `t`.
    pub fn value_at(&self, id: SignalId, t: u64) -> Option<&Value> {
        todo!("Trace::value_at({id:?}, {t})")
    }

    /// The value of the last change strictly before `t`.
    pub fn value_before(&self, id: SignalId, t: u64) -> Option<&Value> {
        todo!("Trace::value_before({id:?}, {t})")
    }

    /// The last `#time`, 0 if there was none.
    pub fn end_time(&self) -> u64 {
        todo!("Trace::end_time")
    }

    /// Every var's path and signal, in header order.
    pub fn paths(&self) -> impl Iterator<Item = (&str, SignalId)> {
        std::iter::from_fn(|| todo!("Trace::paths"))
    }
}
