//! Stage 3: four-state values (operators from stage 4).

use std::error::Error;
use std::fmt;
use std::ops::{BitAnd, BitOr, Not};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bit {
    Zero,
    One,
    X,
    Z,
}

impl Bit {
    pub fn from_char(c: char) -> Option<Bit> {
        match c {
            '0' => Some(Bit::Zero),
            '1' => Some(Bit::One),
            'x' | 'X' => Some(Bit::X),
            'z' | 'Z' => Some(Bit::Z),
            _ => None,
        }
    }

    pub fn to_char(self) -> char {
        match self {
            Bit::Zero => '0',
            Bit::One => '1',
            Bit::X => 'x',
            Bit::Z => 'z',
        }
    }

    pub fn is_known(self) -> bool {
        matches!(self, Bit::Zero | Bit::One)
    }
}

// Four-state logic as in SystemVerilog: a decided operand wins, z behaves as x, never z out.
impl BitAnd for Bit {
    type Output = Bit;
    fn bitand(self, rhs: Bit) -> Bit {
        match (self, rhs) {
            (Bit::Zero, _) | (_, Bit::Zero) => Bit::Zero,
            (Bit::One, Bit::One) => Bit::One,
            _ => Bit::X,
        }
    }
}

impl BitOr for Bit {
    type Output = Bit;
    fn bitor(self, rhs: Bit) -> Bit {
        match (self, rhs) {
            (Bit::One, _) | (_, Bit::One) => Bit::One,
            (Bit::Zero, Bit::Zero) => Bit::Zero,
            _ => Bit::X,
        }
    }
}

impl Not for Bit {
    type Output = Bit;
    fn not(self) -> Bit {
        match self {
            Bit::Zero => Bit::One,
            Bit::One => Bit::Zero,
            Bit::X | Bit::Z => Bit::X,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bit(Bit),
    /// Most significant bit first.
    Vector(Vec<Bit>),
    Real(f64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    Empty,
    BadChar(char),
    BadReal(String),
    TooWide { bits: usize, width: u32 },
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueError::Empty => f.write_str("empty value"),
            ValueError::BadChar(c) => write!(f, "`{c}` is not 0, 1, x or z"),
            ValueError::BadReal(s) => write!(f, "`{s}` is not a real number"),
            ValueError::TooWide { bits, width } => write!(f, "{bits} bits don't fit in {width}"),
        }
    }
}

impl Error for ValueError {}

impl Value {
    /// What follows `b` in a vector change: `"10x"` -> a 3-bit `Vector`.
    pub fn from_bits(bits: &str) -> Result<Value, ValueError> {
        if bits.is_empty() {
            return Err(ValueError::Empty);
        }
        // `bytes()` has an exact length, so `collect` allocates once; `chars()` would grow.
        let bad = || {
            let c = bits
                .chars()
                .find(|&c| Bit::from_char(c).is_none())
                .unwrap_or('?');
            ValueError::BadChar(c)
        };
        bits.bytes()
            .map(|b| Bit::from_char(char::from(b)).ok_or_else(bad))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Vector)
    }

    /// What follows `r` in a real change: `"0.5"` -> `Real(0.5)`.
    pub fn from_real(text: &str) -> Result<Value, ValueError> {
        text.parse()
            .map(Value::Real)
            .map_err(|_| ValueError::BadReal(text.to_string()))
    }

    /// Normalizes to `width` bits, extending on the left by IEEE 1364's rule: with x after an
    /// x, z after a z, 0 otherwise. Width 1 gives a `Value::Bit`.
    pub fn fit(self, width: u32) -> Result<Value, ValueError> {
        let w = width as usize;
        let bits = match self {
            Value::Real(_) => return Ok(self),
            Value::Bit(b) if w == 1 => return Ok(Value::Bit(b)),
            Value::Bit(b) => vec![b],
            Value::Vector(bits) => bits,
        };
        if bits.len() > w || bits.is_empty() {
            return Err(ValueError::TooWide {
                bits: bits.len(),
                width,
            });
        }
        if w == 1 {
            return Ok(Value::Bit(bits[0]));
        }
        if bits.len() == w {
            return Ok(Value::Vector(bits));
        }
        let fill = match bits[0] {
            Bit::X => Bit::X,
            Bit::Z => Bit::Z,
            Bit::Zero | Bit::One => Bit::Zero,
        };
        let mut out = Vec::with_capacity(w);
        out.resize(w - bits.len(), fill);
        out.extend(bits);
        Ok(Value::Vector(out))
    }

    /// Most significant first; a `Bit` is a one-element slice and a `Real` is empty.
    pub fn bits(&self) -> &[Bit] {
        match self {
            Value::Bit(b) => std::slice::from_ref(b),
            Value::Vector(bits) => bits,
            Value::Real(_) => &[],
        }
    }

    pub fn to_u64(&self) -> Option<u64> {
        if matches!(self, Value::Real(_)) {
            return None;
        }
        self.bits().iter().try_fold(0u64, |acc, &b| {
            let bit = match b {
                Bit::Zero => 0,
                Bit::One => 1,
                Bit::X | Bit::Z => return None,
            };
            if acc >> 63 != 0 {
                return None;
            }
            Some(acc << 1 | bit)
        })
    }
}

impl FromStr for Value {
    type Err = ValueError;

    fn from_str(s: &str) -> Result<Value, ValueError> {
        let mut chars = s.chars();
        match chars.next() {
            None => Err(ValueError::Empty),
            Some('b' | 'B') => Value::from_bits(chars.as_str()),
            Some('r' | 'R') => Value::from_real(chars.as_str()),
            Some(c) => {
                let bit = Bit::from_char(c).ok_or(ValueError::BadChar(c))?;
                match chars.next() {
                    Some(extra) => Err(ValueError::BadChar(extra)),
                    None => Ok(Value::Bit(bit)),
                }
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Bit(b) => write!(f, "{}", b.to_char()),
            Value::Real(r) => write!(f, "{r}"),
            Value::Vector(bits) if bits.iter().all(|b| b.is_known()) => {
                write!(f, "{}'h", bits.len())?;
                let pad = (4 - bits.len() % 4) % 4;
                let digits: Vec<u32> = std::iter::repeat_n(0, pad)
                    .chain(bits.iter().map(|&b| u32::from(b == Bit::One)))
                    .collect();
                for nibble in digits.chunks(4) {
                    let n = nibble.iter().fold(0, |acc, &b| acc * 2 + b);
                    write!(f, "{}", char::from_digit(n, 16).unwrap_or('?'))?;
                }
                Ok(())
            }
            Value::Vector(bits) => {
                write!(f, "{}'b", bits.len())?;
                bits.iter().try_for_each(|b| write!(f, "{}", b.to_char()))
            }
        }
    }
}
