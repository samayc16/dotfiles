//! Stage 5: one `Table` per command, written as an aligned table, CSV or JSON.

use std::io::{self, Write};
use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Int(u64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Table,
    Csv,
    Json,
}

impl FromStr for Format {
    /// The name that didn't match.
    type Err = String;

    /// `"table"`, `"csv"` or `"json"`.
    fn from_str(s: &str) -> Result<Format, String> {
        todo!("Format::from_str({s:?})")
    }
}

/// RFC 4180: quote a field holding a comma, a quote or a line break, doubling its quotes.
pub fn csv_field(s: &str) -> String {
    todo!("csv_field({s:?})")
}

/// RFC 8259: a JSON string literal, quotes included.
pub fn json_string(s: &str) -> String {
    todo!("json_string({s:?})")
}

pub fn write(table: &Table, format: Format, out: &mut dyn Write) -> io::Result<()> {
    let _ = (table, out);
    todo!("write a {format:?}")
}
