//! Stage 5: one `Table` per command, written as an aligned table, CSV or JSON.

use std::fmt::Write as _;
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
    type Err = String;

    fn from_str(s: &str) -> Result<Format, String> {
        match s {
            "table" => Ok(Format::Table),
            "csv" => Ok(Format::Csv),
            "json" => Ok(Format::Json),
            other => Err(other.to_string()),
        }
    }
}

impl Cell {
    fn text(&self) -> String {
        match self {
            Cell::Int(n) => n.to_string(),
            Cell::Text(s) => s.clone(),
        }
    }
}

fn write_table(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    let columns = table.headers.len();
    let numeric: Vec<bool> = (0..columns)
        .map(|c| {
            !table.rows.is_empty()
                && table
                    .rows
                    .iter()
                    .all(|r| matches!(r.get(c), Some(Cell::Int(_))))
        })
        .collect();
    let mut width: Vec<usize> = table.headers.iter().map(|h| h.chars().count()).collect();
    for row in &table.rows {
        for (c, cell) in row.iter().enumerate().take(columns) {
            width[c] = width[c].max(cell.text().chars().count());
        }
    }
    let line = |cells: Vec<String>| {
        let mut s = String::new();
        for (c, cell) in cells.iter().enumerate() {
            if c > 0 {
                s.push_str("  ");
            }
            let pad = " ".repeat(width[c].saturating_sub(cell.chars().count()));
            if numeric[c] {
                s.push_str(&pad);
                s.push_str(cell);
            } else {
                s.push_str(cell);
                s.push_str(&pad);
            }
        }
        s.trim_end().to_string()
    };
    writeln!(out, "{}", line(table.headers.clone()))?;
    for row in &table.rows {
        writeln!(out, "{}", line(row.iter().map(Cell::text).collect()))?;
    }
    Ok(())
}

/// RFC 4180: quote a field holding a comma, a quote or a line break, doubling its quotes.
pub fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// RFC 8259: a JSON string literal, quotes included.
pub fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn write_csv(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    let headers: Vec<String> = table.headers.iter().map(|h| csv_field(h)).collect();
    writeln!(out, "{}", headers.join(","))?;
    for row in &table.rows {
        let fields: Vec<String> = row.iter().map(|c| csv_field(&c.text())).collect();
        writeln!(out, "{}", fields.join(","))?;
    }
    Ok(())
}

fn write_json(table: &Table, out: &mut dyn Write) -> io::Result<()> {
    if table.rows.is_empty() {
        return writeln!(out, "[]");
    }
    writeln!(out, "[")?;
    for (i, row) in table.rows.iter().enumerate() {
        let fields: Vec<String> = table
            .headers
            .iter()
            .zip(row)
            .map(|(h, cell)| {
                let value = match cell {
                    Cell::Int(n) => n.to_string(),
                    Cell::Text(s) => json_string(s),
                };
                format!("{}:{value}", json_string(h))
            })
            .collect();
        let comma = if i + 1 < table.rows.len() { "," } else { "" };
        writeln!(out, "  {{{}}}{comma}", fields.join(","))?;
    }
    writeln!(out, "]")
}

pub fn write(table: &Table, format: Format, out: &mut dyn Write) -> io::Result<()> {
    match format {
        Format::Table => write_table(table, out),
        Format::Csv => write_csv(table, out),
        Format::Json => write_json(table, out),
    }
}
