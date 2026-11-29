//! Stage 6 checks: the parallel loader. Read-only: `learn check` refreshes this file.

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::OsString;
use std::io::{self, BufReader, Cursor, Read, Write};
use std::process::{Command as Process, ExitCode, Stdio};
use std::rc::Rc;

use waves::cli;
use waves::fast::{self, CountingReader, Options};
use waves::load::LoadError;
use waves::trace::Trace;

/// Counts allocations per thread, so checks running in parallel don't disturb each other.
struct Counting;

thread_local! {
    // `const` and no destructor: safe to touch from inside the allocator.
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static COUNTING: Counting = Counting;

fn allocations_during<T>(f: impl FnOnce() -> T) -> (T, usize) {
    let before = ALLOCATIONS.with(Cell::get);
    let result = f();
    (result, ALLOCATIONS.with(Cell::get) - before)
}

fn fast_load(src: &str, threads: usize, block_size: usize) -> Result<Trace, LoadError> {
    fast::load(
        BufReader::new(Cursor::new(src.as_bytes().to_vec())),
        &Options {
            threads,
            block_size,
        },
    )
}

const THREADS: [usize; 4] = [1, 2, 3, 8];
const BLOCKS: [usize; 5] = [1, 7, 64, 4096, 4 << 20];

#[test]
fn decode_id() {
    assert_eq!(fast::decode_id(b"!"), Some(0));
    assert_eq!(fast::decode_id(b"~"), Some(93));
    assert_eq!(fast::decode_id(b"!!"), Some(94));
    assert_eq!(fast::decode_id(b"\"!"), Some(95));
    assert_eq!(fast::decode_id(b"!\""), Some(94 + 94));
    assert_eq!(
        fast::decode_id(b"~~~~~~~~~"),
        Some((1..=9).map(|k| 94u64.pow(k)).sum::<u64>() - 1),
        "nine characters"
    );
    assert_eq!(fast::decode_id(b""), None);
    assert_eq!(fast::decode_id(b" "), None);
    assert_eq!(fast::decode_id("é".as_bytes()), None);
    assert_eq!(
        fast::decode_id(b"~~~~~~~~~~"),
        None,
        "ten characters overflow a u64"
    );
    assert_eq!(Options::default().threads, 0);
    assert_eq!(Options::default().block_size, 4 << 20);
}

const HEAD: &str = "$timescale 1ns $end\n$scope module t $end\n$var wire 1 ! a $end\n\
                    $var wire 4 $ v $end\n$upscope $end\n$enddefinitions $end\n";

const GLITCHES: [&str; 5] = [
    "#0\n$dumpvars\n0!\nbx $\n$end\n#5\n1!\n$comment\nnote\n#7 inside\n$end\n#10\n0!\nb1 $\n#10\n1!\n#12\n1!\n",
    "#0\n1!\n#3\n0!\n1!\n#4\nb10 $\n#4\nb0010 $\n",
    "#0 1! #1 0! #2 1!\n",
    "#0\n$dumpoff\nx!\nbx $\n$end\n#9\n$dumpon\n1!\nb1 $\n$end\n",
    "1!\n#4\n0!\n#4\n1!\n#4\n0!\n",
];

#[test]
fn same_as_parse() {
    let mut inputs = vec![
        common::fixture(common::ICARUS),
        common::fixture(common::VERILATOR),
    ];
    inputs.extend((1..=3).map(|seed| common::generated(seed, 300)));
    inputs.extend(GLITCHES.iter().map(|body| format!("{HEAD}{body}")));
    inputs.push("$scope module t $end $var wire 1 ! a $end $upscope $end $enddefinitions $end #0 1! #5 0!\n".into());
    for (n, src) in inputs.iter().enumerate() {
        let expected = Trace::parse(src).unwrap_or_else(|e| panic!("input {n}: {e}"));
        for threads in THREADS {
            for block_size in BLOCKS {
                let got = fast_load(src, threads, block_size).unwrap_or_else(|e| {
                    panic!("input {n}, threads {threads}, block size {block_size}: {e}")
                });
                assert!(
                    got == expected,
                    "input {n}: threads {threads}, block size {block_size} differ from parse"
                );
            }
        }
    }
}

#[test]
fn comment_across_blocks() {
    let body = "#0\n0!\n$comment\nstep 1\n#5 is inside\n#6 too\n$end\n#10\n1!\n$comment\n#20\n$end\n#30\n0!\n";
    let src = format!("{HEAD}{body}");
    let expected = Trace::parse(&src).expect("parses");
    for threads in THREADS {
        for block_size in [1, 2, 3, 5] {
            let got = fast_load(&src, threads, block_size).expect("loads");
            assert!(
                got == expected,
                "threads {threads}, block size {block_size}"
            );
        }
    }
    let unterminated = format!("{HEAD}#0\n1!\n$comment\n#4\n0!\n#5\n");
    let expected = Trace::parse(&unterminated).expect("parses");
    assert!(
        fast_load(&unterminated, 4, 1).expect("loads") == expected,
        "a comment left open at the end"
    );
}

const BAD_BODIES: [&str; 8] = [
    "#0\n1!\n#5\n0!\n#3\n1!\n",
    "#0\n1!\n#5\n2!\n",
    "#0\n1!\n#5\n1?\n",
    "#0\nb10101 $\n",
    "#0\nr1.5 !\n",
    "#0\n1!\n#7\n$scope module x $end\n",
    "#0\nb012 $\n",
    "#0\n$dumpvars\n1!\nb1",
];

#[test]
fn same_errors() {
    let mut inputs: Vec<String> = BAD_BODIES
        .iter()
        .map(|body| format!("{HEAD}{body}"))
        .collect();
    let mut late = common::generated(4, 200);
    late.push_str("#5000\n1!\n#4000\n0!\n#6000\n2!\n");
    inputs.push(late);
    for src in &inputs {
        let expected = Trace::parse(src).expect_err("a bad dump");
        for threads in THREADS {
            for block_size in BLOCKS {
                match fast_load(src, threads, block_size) {
                    Err(LoadError::Parse(got)) => {
                        assert_eq!(got, expected, "threads {threads}, block size {block_size}")
                    }
                    other => panic!(
                        "threads {threads}, block size {block_size}: expected {expected}, got {other:?}"
                    ),
                }
            }
        }
    }
}

/// A reader that is not `Send`: it holds an `Rc`, as `StdinLock` holds a lock.
struct NotSend {
    inner: Cursor<Vec<u8>>,
    _not_send: Rc<()>,
}

impl Read for NotSend {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

#[test]
fn non_send_reader() {
    let src = common::fixture(common::ICARUS);
    let reader = BufReader::new(NotSend {
        inner: Cursor::new(src.clone().into_bytes()),
        _not_send: Rc::new(()),
    });
    let got = fast::load(
        reader,
        &Options {
            threads: 4,
            block_size: 64,
        },
    )
    .expect("loads");
    assert!(got == Trace::parse(&src).unwrap());
}

/// A header, then an endless body with one bad line; counts what was read.
struct Endless {
    pending: Vec<u8>,
    step: u64,
    read: Rc<Cell<u64>>,
}

impl Read for Endless {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.pending.len() < buf.len() {
            self.step += 1;
            let line = if self.step == 10 {
                "#1 2!\n".to_string()
            } else {
                format!("#{}\n{}!\n", self.step * 10, self.step % 2)
            };
            self.pending.extend_from_slice(line.as_bytes());
        }
        let n = buf.len();
        buf.copy_from_slice(&self.pending[..n]);
        self.pending.drain(..n);
        self.read.set(self.read.get() + n as u64);
        Ok(n)
    }
}

#[test]
fn stops_after_error() {
    let read = Rc::new(Cell::new(0));
    let header =
        b"$scope module t $end\n$var wire 1 ! a $end\n$upscope $end\n$enddefinitions $end\n"
            .to_vec();
    let endless = Endless {
        pending: header,
        step: 0,
        read: Rc::clone(&read),
    };
    let result = fast::load(
        BufReader::new(endless),
        &Options {
            threads: 4,
            block_size: 64 << 10,
        },
    );
    assert!(
        matches!(result, Err(LoadError::Parse(_))),
        "an error, not {:?}",
        result.map(|_| ())
    );
    assert!(
        read.get() < 4 << 20,
        "read {} bytes after an error on line 10",
        read.get()
    );
}

fn scalar_dump(signals: usize, steps: usize) -> String {
    let mut src = String::from("$timescale 1ns $end\n$scope module t $end\n");
    for i in 0..signals {
        src += &format!("$var wire 1 {} s{i} $end\n", char::from(b'!' + i as u8));
    }
    src += "$upscope $end\n$enddefinitions $end\n";
    let mut rng = common::Rng::new(11);
    for step in 0..steps {
        src += &format!("#{step}\n");
        for i in 0..signals {
            if rng.below(2) == 0 {
                src += &format!("{}{}\n", rng.below(2), char::from(b'!' + i as u8));
            }
        }
    }
    src
}

#[test]
fn allocations() {
    let src = scalar_dump(8, 50_000);
    let changes = src
        .lines()
        .filter(|l| l.len() == 2 && !l.starts_with('#'))
        .count();
    assert!(
        changes > 150_000,
        "the test dump has {changes} scalar changes"
    );
    let reader = BufReader::new(Cursor::new(src.as_bytes()));
    let (trace, count) = allocations_during(|| {
        fast::load(
            reader,
            &Options {
                threads: 1,
                block_size: 1 << 20,
            },
        )
    });
    trace.expect("loads");
    assert!(
        count < 2000,
        "{count} allocations for {changes} scalar changes: the budget is 2000"
    );

    let mut vectors = String::from(
        "$scope module t $end\n$var wire 8 ! a $end\n$var wire 8 \" b $end\n$upscope $end\n$enddefinitions $end\n",
    );
    for step in 0..20_000u32 {
        vectors += &format!(
            "#{step}\nb{:08b} !\nb{:b} \"\n",
            step % 251,
            (step * 7) % 253
        );
    }
    let reader = BufReader::new(Cursor::new(vectors.as_bytes()));
    let (trace, count) = allocations_during(|| {
        fast::load(
            reader,
            &Options {
                threads: 1,
                block_size: 1 << 20,
            },
        )
    });
    trace.expect("loads");
    assert!(
        count <= 2 * 40_000 + 2000,
        "{count} allocations for 40000 vector changes: the budget is 82000"
    );
}

fn waves(args: &[&str]) -> (ExitCode, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = cli::run(args.iter().map(OsString::from), &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// The `field value` rows of a `stats` table, without the timings.
fn stats_rows(table: &str) -> Vec<(String, String)> {
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            line.split_once(' ')
                .map(|(k, v)| (k.to_string(), v.trim().to_string()))
        })
        .collect()
}

#[test]
fn cli_threads() {
    const ICARUS: &str = "tests/data/icarus_counter.vcd";
    let size = std::fs::metadata(ICARUS)
        .expect("the fixture")
        .len()
        .to_string();
    let (code, out, err) = waves(&["-j", "4", "stats", ICARUS]);
    assert_eq!((code, err.as_str()), (ExitCode::SUCCESS, ""));
    let rows = stats_rows(&out);
    let names: Vec<&str> = rows.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        names,
        [
            "bytes", "signals", "changes", "threads", "load_ms", "mb_per_s"
        ]
    );
    assert_eq!(
        &rows[..4],
        &[
            ("bytes".into(), size.clone()),
            ("signals".into(), "10".into()),
            ("changes".into(), "75".into()),
            ("threads".into(), "4".into())
        ]
    );
    assert!(
        rows[4].1.parse::<u64>().is_ok() && rows[5].1.parse::<u64>().is_ok(),
        "{rows:?}"
    );
    let (code, out, _) = waves(&["--threads=2", "query", ICARUS, "count rise(clk)"]);
    assert_eq!((code, out.as_str()), (ExitCode::SUCCESS, "count\n   11\n"));
    let (code, _, err) = waves(&["-j", "x", "info", ICARUS]);
    assert_eq!(
        (code, err.lines().next()),
        (ExitCode::from(2), Some("waves: bad value `x` for `-j`"))
    );
    let (_, out, _) = waves(&["stats", ICARUS]);
    let threads = &stats_rows(&out)[3].1;
    let cores = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .to_string();
    assert_eq!(threads, &cores, "-j 0, the default, means one per core");

    let mut child = Process::new(env!("CARGO_BIN_EXE_waves"))
        .args(["stats", "-", "-f", "csv"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run the waves binary");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(common::fixture(common::ICARUS).as_bytes())
        .expect("write");
    let out = child.wait_with_output().expect("waves finishes");
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.lines().nth(1),
        Some(format!("bytes,{size}").as_str()),
        "bytes counted from stdin"
    );
    let mut counting = CountingReader::new(Cursor::new(b"abc\ndef".to_vec()));
    let mut line = String::new();
    io::BufRead::read_line(&mut counting, &mut line).expect("read");
    assert_eq!(counting.count(), 4);
}
