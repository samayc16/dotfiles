//! Stage 6: loading big dumps on several threads, with the same result as `Trace::parse`.
//!
//! The calling thread reads blocks (it must: `StdinLock` isn't `Send`), scoped workers parse
//! them into per-signal change lists, and a merger thread puts them back in order.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, BufRead, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::thread;

use crate::error::{ErrorKind, ParseError};
use crate::lexer::{Keyword, Lexer, Mode, Token};
use crate::load::{LoadError, read_header};
use crate::trace::{Builder, Change, Trace, push_change};
use crate::value::{Bit, Value, ValueError};

#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// 0: one per core.
    pub threads: usize,
    /// About this many bytes per block.
    pub block_size: usize,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            threads: 0,
            block_size: 4 << 20,
        }
    }
}

/// The bijective base-94 number of an id code: `!` is 0, `~` is 93, `!!` is 94, `"!` is 95.
pub fn decode_id(code: &[u8]) -> Option<u64> {
    if code.is_empty() {
        return None;
    }
    let mut n = 0u64;
    for &b in code.iter().rev() {
        if !(b'!'..=b'~').contains(&b) {
            return None;
        }
        n = n.checked_mul(94)?.checked_add(u64::from(b - b'!') + 1)?;
    }
    Some(n - 1)
}

/// Counts the bytes read through it.
pub struct CountingReader<R> {
    inner: R,
    count: u64,
}

impl<R: BufRead> CountingReader<R> {
    pub fn new(inner: R) -> Self {
        CountingReader { inner, count: 0 }
    }

    pub fn count(&self) -> u64 {
        self.count
    }
}

impl<R: BufRead> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.count += n as u64;
        Ok(n)
    }
}

impl<R: BufRead> BufRead for CountingReader<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.inner.fill_buf()
    }

    fn consume(&mut self, n: usize) {
        self.count += n as u64;
        self.inner.consume(n);
    }
}

/// Id code -> signal index: a dense table when the codes decode to small numbers, as every
/// simulator's do; a hash map otherwise.
enum IdTable {
    Dense(Vec<u32>),
    Sparse(HashMap<String, u32>),
}

impl IdTable {
    fn new(codes: &[(String, usize)]) -> IdTable {
        let decoded: Option<Vec<u64>> =
            codes.iter().map(|(c, _)| decode_id(c.as_bytes())).collect();
        if let Some(numbers) = decoded {
            let max = numbers.iter().copied().max().unwrap_or(0);
            if max < 16 * codes.len() as u64 + 1024 {
                let mut table = vec![u32::MAX; max as usize + 1];
                for (n, (_, index)) in numbers.iter().zip(codes) {
                    table[*n as usize] = *index as u32;
                }
                return IdTable::Dense(table);
            }
        }
        IdTable::Sparse(codes.iter().map(|(c, i)| (c.clone(), *i as u32)).collect())
    }

    fn get(&self, code: &str) -> Option<usize> {
        let index = match self {
            IdTable::Dense(table) => *table.get(decode_id(code.as_bytes())? as usize)?,
            IdTable::Sparse(map) => *map.get(code)?,
        };
        (index != u32::MAX).then_some(index as usize)
    }
}

/// What every worker needs to know about the signals.
struct Shape {
    widths: Vec<u32>,
    reals: Vec<bool>,
    ids: IdTable,
}

/// One block's result.
struct Partial {
    changes: Vec<Vec<Change>>,
    first_time: Option<(u64, usize)>, // (time, line within the block)
    last_time: Option<u64>,
    end_mode: Mode,
    newlines: usize,
    error: Option<(usize, ErrorKind)>, // (line within the block, what)
}

/// Parses one block, starting in `mode` at time `now`, into per-signal change lists.
fn parse_block(shape: &Shape, text: &str, mode: Mode, mut now: u64) -> Partial {
    let mut changes = vec![Vec::new(); shape.widths.len()];
    let mut first_time = None;
    let mut last_time = None;
    let mut error = None;
    let mut skipping = false;
    let mut lexer = Lexer::resume(text, mode, 1);
    while let Some(token) = lexer.next() {
        if skipping {
            skipping = token != Token::Keyword(Keyword::End);
            continue;
        }
        let change = match token {
            Token::Time(t) if t < now => Err(ErrorKind::TimeWentBackwards { from: now, to: t }),
            Token::Time(t) => {
                first_time.get_or_insert((t, lexer.line()));
                (now, last_time) = (t, Some(t));
                Ok(None)
            }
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
            | Token::Text(_) => Ok(None),
            Token::UnknownKeyword(_) => {
                skipping = true;
                Ok(None)
            }
            Token::Scalar { value, id } => match Bit::from_char(value) {
                Some(bit) => Ok(Some((id, Value::Bit(bit), false))),
                None => Err(ValueError::BadChar(value).into()),
            },
            Token::Vector { bits, id } => Value::from_bits(bits)
                .map(|v| Some((id, v, false)))
                .map_err(Into::into),
            Token::Real { value, id } => Value::from_real(value)
                .map(|v| Some((id, v, true)))
                .map_err(Into::into),
            other => Err(ErrorKind::Unexpected {
                found: other.to_string(),
                expected: "a value change or #time",
            }),
        };
        let applied = change.and_then(|change| {
            let Some((code, value, real)) = change else {
                return Ok(());
            };
            let i = shape
                .ids
                .get(code)
                .ok_or_else(|| ErrorKind::UnknownId(code.to_string()))?;
            if shape.reals[i] != real {
                return Err(ErrorKind::TypeMismatch {
                    id: code.to_string(),
                });
            }
            push_change(&mut changes[i], now, value.fit(shape.widths[i])?);
            Ok(())
        });
        if let Err(kind) = applied {
            error = Some((lexer.line(), kind));
            break;
        }
    }
    let newlines = text.bytes().filter(|&b| b == b'\n').count();
    Partial {
        changes,
        first_time,
        last_time,
        end_mode: lexer.mode(),
        newlines,
        error,
    }
}

/// Reads about `size` bytes, then whole lines up to (not including) one that starts with `#`.
fn next_block(reader: &mut impl BufRead, size: usize, carry: &mut Vec<u8>) -> io::Result<Vec<u8>> {
    let mut block = std::mem::take(carry);
    reader.by_ref().take(size as u64).read_to_end(&mut block)?;
    reader.read_until(b'\n', &mut block)?;
    loop {
        let start = block.len();
        if reader.read_until(b'\n', &mut block)? == 0 {
            return Ok(block);
        }
        if block[start] == b'#' {
            carry.extend_from_slice(&block[start..]);
            block.truncate(start);
            return Ok(block);
        }
    }
}

fn as_text(block: &[u8]) -> Result<&str, LoadError> {
    std::str::from_utf8(block)
        .map_err(|e| LoadError::Io(io::Error::new(io::ErrorKind::InvalidData, e)))
}

/// Puts blocks back together in order, as `Trace::parse` would have seen them.
struct Merge<'s> {
    shape: &'s Shape,
    changes: Vec<Vec<Change>>,
    now: u64,
    end_time: u64,
    mode: Mode,
    line: usize, // file line of the next block's first line
}

impl Merge<'_> {
    fn error(&self, line_in_block: usize, kind: ErrorKind) -> LoadError {
        LoadError::Parse(ParseError {
            line: self.line + line_in_block - 1,
            kind,
        })
    }

    fn take(&mut self, text: &str, mut part: Partial) -> Result<(), LoadError> {
        if self.mode != Mode::Top {
            // The previous block ended inside a comment, so this block was parsed from the
            // wrong state: redo it, in order, from the right one.
            part = parse_block(self.shape, text, self.mode, self.now);
        } else if let Some((t, line)) = part.first_time
            && t < self.now
        {
            return Err(self.error(
                line,
                ErrorKind::TimeWentBackwards {
                    from: self.now,
                    to: t,
                },
            ));
        }
        for (all, block) in self
            .changes
            .iter_mut()
            .zip(std::mem::take(&mut part.changes))
        {
            let mut block = block.into_iter();
            if let Some(first) = block.next() {
                push_change(all, first.time, first.value); // the invariant, across the seam
            }
            all.extend(block);
        }
        if let Some((line, kind)) = part.error {
            return Err(self.error(line, kind));
        }
        if let Some(t) = part.last_time {
            (self.now, self.end_time) = (t, t);
        }
        self.mode = part.end_mode;
        self.line += part.newlines;
        Ok(())
    }
}

/// Exactly `Trace::parse`'s result (or first error) for any thread count and block size.
pub fn load(mut reader: impl BufRead, opts: &Options) -> Result<Trace, LoadError> {
    let (header, header_lines, rest) = read_header(&mut reader)?;
    let empty = Builder::new(header).finish();
    let mut codes: Vec<(String, usize)> = empty
        .codes()
        .map(|(c, id)| (c.to_string(), id.index()))
        .collect();
    codes.sort_unstable_by_key(|(_, i)| *i);
    let ids: Vec<_> = (0..empty.signal_count())
        .map(|i| empty.id_of(&codes[i].0))
        .collect();
    let shape = Shape {
        widths: ids
            .iter()
            .map(|id| id.map_or(1, |id| empty.width(id)))
            .collect(),
        reals: ids
            .iter()
            .map(|id| id.is_some_and(|id| empty.is_real(id)))
            .collect(),
        ids: IdTable::new(&codes),
    };
    let threads = match opts.threads {
        0 => thread::available_parallelism().map_or(1, |n| n.get()),
        n => n,
    };
    let mut merge = Merge {
        shape: &shape,
        changes: vec![Vec::new(); shape.widths.len()],
        now: 0,
        end_time: 0,
        mode: Mode::Top,
        line: header_lines,
    };
    let mut carry = rest.into_bytes();
    let block_size = opts.block_size.max(1);
    if threads == 1 {
        loop {
            let block = next_block(&mut reader, block_size, &mut carry)?;
            if block.is_empty() {
                break;
            }
            let text = as_text(&block)?;
            let part = parse_block(&shape, text, Mode::Top, merge.now);
            merge.take(text, part)?;
        }
    } else {
        merge = parallel(&mut reader, &shape, merge, threads, block_size, carry)?;
    }
    let (changes, end_time) = (merge.changes, merge.end_time);
    Ok(empty.with_changes(changes, end_time))
}

fn parallel<'s>(
    reader: &mut impl BufRead,
    shape: &'s Shape,
    mut merge: Merge<'s>,
    threads: usize,
    block_size: usize,
    mut carry: Vec<u8>,
) -> Result<Merge<'s>, LoadError> {
    // Bounded: the reader blocks when workers fall behind, so memory stays at a few blocks.
    let (work_tx, work_rx) = mpsc::sync_channel::<(usize, Vec<u8>)>(2 * threads);
    let work_rx = Mutex::new(work_rx);
    let (done_tx, done_rx) = mpsc::channel::<(usize, Vec<u8>, Partial)>();
    let stop = AtomicBool::new(false);
    thread::scope(|s| {
        for _ in 0..threads {
            let (work_rx, done_tx) = (&work_rx, done_tx.clone());
            s.spawn(move || {
                loop {
                    // Not `while let`: its lock guard would live through the whole body.
                    let job = work_rx
                        .lock()
                        .map_err(|_| ())
                        .and_then(|rx| rx.recv().map_err(|_| ()));
                    let Ok((seq, block)) = job else { break };
                    let part = match std::str::from_utf8(&block) {
                        Ok(text) => parse_block(shape, text, Mode::Top, 0),
                        Err(_) => parse_block(shape, "", Mode::Top, 0), // the reader reports it
                    };
                    if done_tx.send((seq, block, part)).is_err() {
                        break;
                    }
                }
            });
        }
        drop(done_tx); // only the workers hold senders now: the merger ends when they do
        let stop = &stop;
        let merger = s.spawn(move || {
            let mut next = 0;
            let mut early = BTreeMap::new();
            let mut outcome = Ok(());
            for (seq, block, part) in done_rx {
                early.insert(seq, (block, part));
                // A reorder buffer: hand blocks on in order, as soon as the next one is here.
                while let Some((block, part)) = early.remove(&next) {
                    next += 1;
                    if outcome.is_ok() {
                        let text = std::str::from_utf8(&block).unwrap_or_default();
                        outcome = merge.take(text, part);
                        if outcome.is_err() {
                            stop.store(true, Ordering::Relaxed);
                        }
                    }
                }
            }
            outcome.map(|()| merge)
        });
        let mut read = || -> Result<(), LoadError> {
            for seq in 0.. {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let block = next_block(reader, block_size, &mut carry)?;
                if block.is_empty() {
                    break;
                }
                as_text(&block)?;
                if work_tx.send((seq, block)).is_err() {
                    break;
                }
            }
            Ok(())
        };
        let read = read();
        drop(work_tx); // close the queue: each worker's recv() fails and it returns
        let merged = merger
            .join()
            .unwrap_or_else(|_| Err(LoadError::Io(io::Error::other("merger panicked"))));
        read?;
        merged
    })
}
