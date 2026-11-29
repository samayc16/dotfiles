//! Query text -> `Query`: a small lexer, then recursive descent, one function per level.

use std::str::FromStr;

use super::{Agg, Edge, Event, Expr, Query, QueryError, TimeLit, Window};
use crate::header::TimeUnit;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Tok<'a> {
    Name(&'a str),
    Num(&'a str),
    Op(&'static str),
    End,
}

/// Longest first, so `==` isn't read as two `=`s and `&&` becomes `&`.
const OPS: [(&str, &str); 10] = [
    ("==", "=="),
    ("!=", "!="),
    ("&&", "&"),
    ("||", "|"),
    ("..", ".."),
    ("(", "("),
    (")", ")"),
    ("!", "!"),
    ("&", "&"),
    ("|", "|"),
];

fn lex(src: &str) -> Result<Vec<(usize, Tok<'_>)>, QueryError> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let start = i;
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || b"_$.".contains(&bytes[i]))
            {
                if bytes[i] == b'.' && bytes.get(i + 1) == Some(&b'.') {
                    break; // `name..` is a name and then the window operator
                }
                i += 1;
            }
            out.push((start, Tok::Name(&src[start..i])));
        } else if b.is_ascii_digit() {
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push((start, Tok::Num(&src[start..i])));
        } else if let Some((text, op)) = OPS.iter().find(|(text, _)| src[i..].starts_with(text)) {
            i += text.len();
            out.push((start, Tok::Op(op)));
        } else {
            let c = src[i..].chars().next().unwrap_or('?');
            return Err(QueryError::Syntax {
                at: i,
                message: format!("unexpected `{c}`"),
            });
        }
    }
    out.push((src.len(), Tok::End));
    Ok(out)
}

struct Parser<'a> {
    toks: Vec<(usize, Tok<'a>)>,
    i: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Tok<'a> {
        self.toks[self.i].1
    }

    fn bump(&mut self) {
        if self.peek() != Tok::End {
            self.i += 1;
        }
    }

    fn fail<T>(&self, message: impl Into<String>) -> Result<T, QueryError> {
        Err(QueryError::Syntax {
            at: self.toks[self.i].0,
            message: message.into(),
        })
    }

    fn found(&self) -> String {
        match self.peek() {
            Tok::Name(s) | Tok::Num(s) => format!("`{s}`"),
            Tok::Op(op) => format!("`{op}`"),
            Tok::End => "the end".to_string(),
        }
    }

    fn eat(&mut self, op: &str) -> bool {
        let hit = matches!(self.peek(), Tok::Op(o) if o == op);
        if hit {
            self.bump();
        }
        hit
    }

    fn expect(&mut self, op: &str) -> Result<(), QueryError> {
        if self.eat(op) {
            Ok(())
        } else {
            self.fail(format!("expected `{op}`, found {}", self.found()))
        }
    }

    fn query(&mut self) -> Result<Query, QueryError> {
        let agg = match self.peek() {
            Tok::Name("count") => Some(Agg::Count),
            Tok::Name("first") => Some(Agg::First),
            Tok::Name("last") => Some(Agg::Last),
            Tok::Name("list") => Some(Agg::List),
            _ => None,
        };
        if agg.is_some() {
            self.bump();
        }
        let event = self.event()?;
        let mut cond = None;
        if self.peek() == Tok::Name("where") {
            self.bump();
            cond = Some(self.or()?);
        }
        let mut window = Window::default();
        if self.peek() == Tok::Name("in") {
            self.bump();
            window = self.window()?;
        }
        if self.peek() != Tok::End {
            return self.fail(format!("unexpected {}", self.found()));
        }
        Ok(Query {
            agg: agg.unwrap_or(Agg::List),
            event,
            cond,
            window,
        })
    }

    fn event(&mut self) -> Result<Event, QueryError> {
        let edge = match self.peek() {
            Tok::Name("rise") => Edge::Rise,
            Tok::Name("fall") => Edge::Fall,
            Tok::Name("change") => Edge::Change,
            _ => {
                return self.fail(format!(
                    "expected rise, fall or change, found {}",
                    self.found()
                ));
            }
        };
        self.bump();
        self.expect("(")?;
        let Tok::Name(signal) = self.peek() else {
            return self.fail(format!("expected a signal name, found {}", self.found()));
        };
        self.bump();
        self.expect(")")?;
        Ok(Event {
            edge,
            signal: signal.to_string(),
        })
    }

    fn or(&mut self) -> Result<Expr, QueryError> {
        let mut left = self.and()?;
        while self.eat("|") {
            left = Expr::Or(Box::new(left), Box::new(self.and()?));
        }
        Ok(left)
    }

    fn and(&mut self) -> Result<Expr, QueryError> {
        let mut left = self.not()?;
        while self.eat("&") {
            left = Expr::And(Box::new(left), Box::new(self.not()?));
        }
        Ok(left)
    }

    fn not(&mut self) -> Result<Expr, QueryError> {
        if self.eat("!") {
            return Ok(Expr::Not(Box::new(self.not()?)));
        }
        self.cmp()
    }

    fn cmp(&mut self) -> Result<Expr, QueryError> {
        let left = self.atom()?;
        if self.eat("==") {
            return Ok(Expr::Eq(Box::new(left), Box::new(self.atom()?)));
        }
        if self.eat("!=") {
            return Ok(Expr::Ne(Box::new(left), Box::new(self.atom()?)));
        }
        Ok(left)
    }

    fn atom(&mut self) -> Result<Expr, QueryError> {
        match self.peek() {
            Tok::Op("(") => {
                self.bump();
                let inner = self.or()?;
                self.expect(")")?;
                Ok(inner)
            }
            Tok::Name(name) if name != "where" && name != "in" => {
                self.bump();
                Ok(Expr::Signal(name.to_string()))
            }
            Tok::Num(text) => {
                let Some(n) = parse_int(text) else {
                    return self.fail(format!("`{text}` is not a number"));
                };
                self.bump();
                Ok(Expr::Number(n))
            }
            _ => self.fail(format!(
                "expected a signal, a number or `(`, found {}",
                self.found()
            )),
        }
    }

    fn window(&mut self) -> Result<Window, QueryError> {
        let start = self.time()?;
        self.expect("..")?;
        let end = self.time()?;
        Ok(Window { start, end })
    }

    fn time(&mut self) -> Result<Option<TimeLit>, QueryError> {
        let Tok::Num(text) = self.peek() else {
            return Ok(None);
        };
        let split = text
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len());
        let value = text[..split].parse().ok();
        let unit = match &text[split..] {
            "" => Some(None),
            name => TimeUnit::from_name(name).map(Some),
        };
        match (value, unit) {
            (Some(value), Some(unit)) => {
                self.bump();
                Ok(Some(TimeLit { value, unit }))
            }
            _ => self.fail(format!(
                "`{text}` is not a time: a number and one of s ms us ns ps fs"
            )),
        }
    }
}

fn parse_int(text: &str) -> Option<u64> {
    let digits = text.replace('_', "");
    if let Some(hex) = digits.strip_prefix("0x") {
        u64::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = digits.strip_prefix("0b") {
        u64::from_str_radix(bin, 2).ok()
    } else if digits.bytes().all(|b| b.is_ascii_digit()) {
        digits.parse().ok()
    } else {
        None
    }
}

impl FromStr for Query {
    type Err = QueryError;

    fn from_str(s: &str) -> Result<Query, QueryError> {
        Parser {
            toks: lex(s)?,
            i: 0,
        }
        .query()
    }
}

impl FromStr for TimeLit {
    type Err = QueryError;

    fn from_str(s: &str) -> Result<TimeLit, QueryError> {
        let mut parser = Parser {
            toks: lex(s)?,
            i: 0,
        };
        let Some(time) = parser.time()? else {
            return parser.fail(format!("expected a time, found {}", parser.found()));
        };
        if parser.peek() != Tok::End {
            return parser.fail(format!("unexpected {}", parser.found()));
        }
        Ok(time)
    }
}
