//! Stage 3: the whole dump in memory, one sorted change list per signal.

use std::collections::HashMap;

use crate::error::{ErrorKind, ParseError};
use crate::header::{Header, parse_header};
use crate::lexer::{Keyword, Lexer, Token};
use crate::query::QueryError;
use crate::value::{Bit, Value, ValueError};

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

#[derive(Debug, Clone, PartialEq)]
struct Signal {
    width: u32,
    real: bool,
    changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trace {
    header: Header,
    signals: Vec<Signal>,
    by_path: HashMap<String, SignalId>,
    by_code: HashMap<String, SignalId>,
    end_time: u64,
}

impl Trace {
    pub fn parse(src: &str) -> Result<Trace, ParseError> {
        let mut lexer = Lexer::new(src);
        let header = parse_header(&mut lexer)?;
        let mut builder = Builder::new(header);
        while let Some(token) = lexer.next() {
            builder.feed(token).map_err(|kind| ParseError {
                line: lexer.line(),
                kind,
            })?;
        }
        Ok(builder.finish())
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    pub fn signal(&self, path: &str) -> Option<SignalId> {
        self.by_path.get(path).copied()
    }

    pub fn signal_count(&self) -> usize {
        self.signals.len()
    }

    pub fn width(&self, id: SignalId) -> u32 {
        self.signals[id.index()].width
    }

    pub fn is_real(&self, id: SignalId) -> bool {
        self.signals[id.index()].real
    }

    pub fn changes(&self, id: SignalId) -> &[Change] {
        &self.signals[id.index()].changes
    }

    /// The value of the last change at or before `t`.
    pub fn value_at(&self, id: SignalId, t: u64) -> Option<&Value> {
        let changes = self.changes(id);
        let i = changes.partition_point(|c| c.time <= t);
        i.checked_sub(1).map(|i| &changes[i].value)
    }

    /// The value of the last change strictly before `t`.
    pub fn value_before(&self, id: SignalId, t: u64) -> Option<&Value> {
        let changes = self.changes(id);
        let i = changes.partition_point(|c| c.time < t);
        i.checked_sub(1).map(|i| &changes[i].value)
    }

    pub fn end_time(&self) -> u64 {
        self.end_time
    }

    /// Every var's path and signal, in header order.
    pub fn paths(&self) -> impl Iterator<Item = (&str, SignalId)> {
        self.header
            .vars
            .iter()
            .map(|v| (v.path.as_str(), self.by_code[&v.id]))
    }

    /// An exact path, or a unique `.`-suffix of one (aliases of one signal count as one).
    pub fn resolve(&self, name: &str) -> Result<SignalId, QueryError> {
        if let Some(id) = self.signal(name) {
            return Ok(id);
        }
        let suffix = format!(".{name}");
        let mut hits: Vec<(&str, SignalId)> = self
            .paths()
            .filter(|(path, _)| path.ends_with(&suffix))
            .collect();
        hits.sort_unstable();
        let Some(&(_, first)) = hits.first() else {
            return Err(QueryError::UnknownSignal(name.to_string()));
        };
        if hits.iter().all(|&(_, id)| id == first) {
            Ok(first)
        } else {
            let candidates = hits.iter().map(|(path, _)| path.to_string()).collect();
            Err(QueryError::Ambiguous {
                name: name.to_string(),
                candidates,
            })
        }
    }

    /// For the parallel loader: an id code's signal.
    pub(crate) fn id_of(&self, code: &str) -> Option<SignalId> {
        self.by_code.get(code).copied()
    }

    /// For the parallel loader: every id code and its signal.
    pub(crate) fn codes(&self) -> impl Iterator<Item = (&str, SignalId)> {
        self.by_code.iter().map(|(code, id)| (code.as_str(), *id))
    }

    /// For the parallel loader: the finished change lists, in signal order.
    pub(crate) fn with_changes(mut self, changes: Vec<Vec<Change>>, end_time: u64) -> Trace {
        for (signal, list) in self.signals.iter_mut().zip(changes) {
            signal.changes = list;
        }
        self.end_time = end_time;
        self
    }
}

/// Builds a `Trace` from body tokens, one at a time: shared by every loader.
pub(crate) struct Builder {
    trace: Trace,
    now: u64,
    skipping: bool,
}

impl Builder {
    pub(crate) fn new(header: Header) -> Builder {
        let mut signals: Vec<Signal> = Vec::new();
        let mut by_code: HashMap<String, SignalId> = HashMap::new();
        let mut by_path = HashMap::new();
        for var in &header.vars {
            let id = *by_code.entry(var.id.clone()).or_insert_with(|| {
                let signal = Signal {
                    width: var.width,
                    real: var.kind.is_real(),
                    changes: Vec::new(),
                };
                signals.push(signal);
                SignalId((signals.len() - 1) as u32)
            });
            by_path.insert(var.path.clone(), id);
        }
        let trace = Trace {
            header,
            signals,
            by_path,
            by_code,
            end_time: 0,
        };
        Builder {
            trace,
            now: 0,
            skipping: false,
        }
    }

    pub(crate) fn feed(&mut self, token: Token<'_>) -> Result<(), ErrorKind> {
        if self.skipping {
            self.skipping = token != Token::Keyword(Keyword::End);
            return Ok(());
        }
        match token {
            Token::Time(t) => self.time(t),
            Token::Keyword(
                Keyword::DumpVars
                | Keyword::DumpAll
                | Keyword::DumpOn
                | Keyword::DumpOff
                | Keyword::End
                | Keyword::Comment
                | Keyword::Date
                | Keyword::Version,
            )
            | Token::Text(_) => Ok(()),
            Token::UnknownKeyword(_) => {
                self.skipping = true;
                Ok(())
            }
            Token::Scalar { value, id } => {
                let bit = Bit::from_char(value).ok_or(ValueError::BadChar(value))?;
                self.change(id, Value::Bit(bit), false)
            }
            Token::Vector { bits, id } => self.change(id, Value::from_bits(bits)?, false),
            Token::Real { value, id } => self.change(id, Value::from_real(value)?, true),
            other => Err(ErrorKind::Unexpected {
                found: other.to_string(),
                expected: "a value change or #time",
            }),
        }
    }

    fn time(&mut self, t: u64) -> Result<(), ErrorKind> {
        if t < self.now {
            return Err(ErrorKind::TimeWentBackwards {
                from: self.now,
                to: t,
            });
        }
        self.now = t;
        self.trace.end_time = t;
        Ok(())
    }

    fn change(&mut self, code: &str, value: Value, real: bool) -> Result<(), ErrorKind> {
        let id = self.trace.by_code.get(code).copied();
        let id = id.ok_or_else(|| ErrorKind::UnknownId(code.to_string()))?;
        let signal = &mut self.trace.signals[id.index()];
        if signal.real != real {
            return Err(ErrorKind::TypeMismatch {
                id: code.to_string(),
            });
        }
        push_change(&mut signal.changes, self.now, value.fit(signal.width)?);
        Ok(())
    }

    pub(crate) fn finish(self) -> Trace {
        self.trace
    }
}

/// Appends keeping the invariant: strictly increasing times, neighbours always different.
pub(crate) fn push_change(changes: &mut Vec<Change>, time: u64, value: Value) {
    match changes.last_mut() {
        Some(last) if last.time == time => last.value = value,
        Some(last) if last.value == value => {}
        _ => changes.push(Change { time, value }),
    }
    if let [.., a, b] = changes.as_slice()
        && a.value == b.value
    {
        changes.pop();
    }
}
