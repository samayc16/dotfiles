//! Stage 6: loading big dumps on several threads, with the same result as `Trace::parse`.

use std::io::{self, BufRead, Read};

use crate::load::LoadError;
use crate::trace::Trace;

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

/// Exactly `Trace::parse`'s result (or its first error), for any reader, thread count and
/// block size.
pub fn load(reader: impl BufRead, opts: &Options) -> Result<Trace, LoadError> {
    let _ = reader;
    todo!("fast::load with {opts:?}")
}

/// The bijective base-94 number of an id code: `!` is 0, `~` is 93, `!!` is 94, `"!` is 95.
/// `None` for an empty code, a byte outside `!` to `~`, and on overflow.
pub fn decode_id(code: &[u8]) -> Option<u64> {
    todo!("decode_id({code:?})")
}

/// Counts the bytes read through it. Pass it as `&mut counter`: `&mut R` is a `BufRead` too.
pub struct CountingReader<R> {
    inner: R,
    count: u64,
}

impl<R: BufRead> CountingReader<R> {
    pub fn new(inner: R) -> Self {
        CountingReader { inner, count: 0 }
    }

    pub fn count(&self) -> u64 {
        todo!("CountingReader::count")
    }
}

impl<R: BufRead> Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let _ = (&mut self.inner, self.count);
        todo!("CountingReader::read into {} bytes", buf.len())
    }
}

impl<R: BufRead> BufRead for CountingReader<R> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        todo!("CountingReader::fill_buf")
    }

    fn consume(&mut self, n: usize) {
        todo!("CountingReader::consume({n})")
    }
}
