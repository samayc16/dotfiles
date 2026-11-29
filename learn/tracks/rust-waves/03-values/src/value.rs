//! Stage 3: four-state values. The README's "Your task" has the rules.

use std::error::Error;
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bit {
    Zero,
    One,
    X,
    Z,
}

impl Bit {
    /// `0 1 x X z Z`
    pub fn from_char(c: char) -> Option<Bit> {
        todo!("Bit::from_char({c:?})")
    }

    /// Lowercase.
    pub fn to_char(self) -> char {
        todo!("Bit::to_char({self:?})")
    }

    /// `Zero` or `One`.
    pub fn is_known(self) -> bool {
        todo!("Bit::is_known({self:?})")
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
        let _ = f;
        todo!("Display for ValueError::{self:?}")
    }
}

impl Error for ValueError {}

impl Value {
    /// What follows `b` in a vector change: `"10x"` -> a 3-bit `Vector`.
    pub fn from_bits(bits: &str) -> Result<Value, ValueError> {
        todo!("Value::from_bits({bits:?})")
    }

    /// What follows `r` in a real change: `"0.5"` -> `Real(0.5)`.
    pub fn from_real(text: &str) -> Result<Value, ValueError> {
        todo!("Value::from_real({text:?})")
    }

    /// Exactly `width` bits, extended on the left; width 1 gives a `Bit`.
    pub fn fit(self, width: u32) -> Result<Value, ValueError> {
        todo!("Value::fit({self:?}, {width})")
    }

    /// Most significant first; a `Bit` is a one-element slice, a `Real` is empty.
    pub fn bits(&self) -> &[Bit] {
        todo!("Value::bits({self:?})")
    }

    pub fn to_u64(&self) -> Option<u64> {
        todo!("Value::to_u64({self:?})")
    }
}

impl FromStr for Value {
    type Err = ValueError;

    fn from_str(s: &str) -> Result<Value, ValueError> {
        todo!("Value::from_str({s:?})")
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("Display for Value::{self:?}")
    }
}
