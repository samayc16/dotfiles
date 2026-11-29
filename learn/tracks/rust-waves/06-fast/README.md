# Stage 6 · Gigabyte dumps, fast

At the end of this stage `waves` loads a 1.6 GB dump in about 4 seconds on 8 threads, against 17.5 seconds on one. It gives exactly the same answers as `Trace::parse`, uses a fixed amount of buffer memory, and proves its allocation budget in a test.

## Where this shows up for real

A long test on a big design dumps gigabytes, and the first question about a failure is usually "what happened just before the end?". A tool that needs a minute to load the dump breaks your flow, so this is what waveform tools work hardest on. wellen, the library behind the Surfer viewer, parses VCD bodies on several threads for exactly this reason.

The costs are rarely where you guess. While this stage was written, the first profile of the loader on a 1.6 GB dump showed almost 90% of the time in one function, `parse_bits`. The cause was `ok_or(expensive())`, which builds its argument on *every* call; it was meant to be `ok_or_else(|| expensive())`. One closure took the load from 59.5 s to 17.5 s. No amount of threading would have found that.

So the order here is: measure, cut the allocations and hashing the measurement points at, then spread the remaining work over cores. Threads need the same answer as one thread, line numbers included, whatever the block boundaries. And they must not read a 10 GB file to the end after an error on line 10.

## What you'll learn

- **Measuring**: `std::time::Instant`, release builds with line tables, and reading a profile (`sample` or `xctrace` on macOS, `perf` on Linux).
- **Allocations**: a counting `#[global_allocator]`, `lines()` vs a reused buffer, `Vec::clear` keeping its capacity, and `chars()` vs `bytes()` in `collect`.
- **Hashing costs**: std's `HashMap` uses SipHash 1-3, built to resist attacks rather than for speed. A VCD id code can be decoded straight into an index instead.
- **`std::thread::scope` with channels**: a bounded `sync_channel` work queue shared through a `&Mutex<Receiver>`, a results channel, and a reorder buffer.
- **The `while let` lock trap**: a guard in a `while let` scrutinee lives for the whole body.
- **`Arc` vs scoped borrows**: when you need shared ownership, and when a scope makes it unnecessary.
- **Speculate, then repair**: parse blocks independently, and redo one in order in the rare case its guess about the starting state was wrong.

## Concepts, worked through

### Measure first

A debug build is no basis for performance work: stage 3's example ran 5–10 times slower in debug, unevenly. The provided `Cargo.toml` has this, so release builds keep line tables and a profiler can name functions and lines:

```toml
[profile.release]
debug = "line-tables-only"
```

Time a phase with `Instant::now()` and `.elapsed()`, and report MB/s: bytes per second is comparable across dumps, while seconds alone are not.

On macOS, `sample` comes with the system and prints a text call tree of a running process:

```sh
target/release/waves stats -j 1 target/big.vcd &
sleep 10; sample $! 5 -file target/sample.txt
```

Read the "Sort by top of stack" part of `target/sample.txt`: the functions where the time actually went. `xctrace` records the same for Instruments' graphical view:

```sh
xctrace record --template 'Time Profiler' \
  --output target/waves.trace --launch -- \
  target/release/waves stats -j 1 target/big.vcd
open target/waves.trace
```

On Linux, use `perf record -g` with the same command, then `perf report`.

### Counting allocations

A `#[global_allocator]` that forwards to `System` and counts every call measures allocations exactly, with no tools. The three readers below find the same lines:

```rust
use std::alloc::{GlobalAlloc, Layout, System};
use std::io::{BufRead, BufReader, Cursor};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// Forwards to the system allocator and counts calls.
struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn measure(
    name: &str,
    data: &[u8],
    count: impl Fn(&mut dyn BufRead) -> usize,
) {
    let mut reader = BufReader::with_capacity(
        1 << 16,
        Cursor::new(data),
    );
    let (before, start) =
        (ALLOCS.load(Relaxed), Instant::now());
    let n = count(&mut reader);
    let (allocs, took) =
        (ALLOCS.load(Relaxed) - before, start.elapsed());
    let mb_s = data.len() as f64 / took.as_secs_f64() / 1e6;
    println!(
        "{name:<18} {allocs:>8} allocations \
         {mb_s:>4.0} MB/s ({n} hits)"
    );
}

fn main() {
    let data: Vec<u8> = (0..2_000_000u32)
        .flat_map(|i| format!("#{i}\n1!\n").into_bytes())
        .collect();

    measure("lines()", &data, |r| {
        r.lines()
            .filter(|l| l.as_ref().unwrap() == "1!")
            .count()
    });
    measure("read_line, reused", &data, |r| {
        let (mut line, mut n) = (String::new(), 0);
        while r.read_line(&mut line).unwrap() > 0 {
            n += usize::from(line.trim_end() == "1!");
            // Keeps the capacity: the next line reuses
            // the same heap block.
            line.clear();
        }
        n
    });
    measure("read_until, bytes", &data, |r| {
        let (mut line, mut n) = (Vec::new(), 0);
        while r.read_until(b'\n', &mut line).unwrap() > 0 {
            n +=
                usize::from(line.trim_ascii_end() == b"1!");
            line.clear();
        }
        n
    });
}
```

Its output, from a release build:

```text
lines()              4000122 allocations  102 MB/s
                     (2000000 hits)
read_line, reused          2 allocations  207 MB/s
                     (2000000 hits)
read_until, bytes          2 allocations  346 MB/s
                     (2000000 hits)
```

(Each line is one line of output, wrapped here.) `lines()` hands you a fresh `String` per line: one allocation each, 4 million here. `read_line` into one buffer that you `clear()` keeps its capacity, so the heap block is reused. `read_until` on bytes also skips the UTF-8 check.

Two more allocation traps came up while building this stage:

- **`collect` from `chars()`**: `s.chars().map(…).collect::<Vec<_>>()` can't know the length in advance (a `char` is 1–4 bytes), so the `Vec` grows and reallocates. For ASCII input, `s.bytes()` has an exact size and allocates once.
- **A temporary `Vec` for a scalar**: a `fit` that starts with `vec![bit]` allocates once per scalar change, even when the result is a plain `Value::Bit`. Return early for width 1.

### Hashing vs decoding

Every value change looks its id code up. std's `HashMap` uses SipHash 1-3: the std docs note that it is competitive for medium keys but that "other hashing algorithms will outperform it for small keys". VCD writers number their ids, though, so the id *is* an index, waiting to be decoded:

```rust
use std::collections::HashMap;
use std::time::Instant;

/// Short names: 0 -> "a", 25 -> "z", 26 -> "aa", ...
/// (bijective base 26).
fn name(mut n: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'a' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    String::from_utf8(s).unwrap()
}

/// The inverse of `name`: the name *is* the index,
/// so no table lookup is needed.
fn index(s: &[u8]) -> Option<usize> {
    s.iter()
        .rev()
        .try_fold(0usize, |acc, &b| {
            let digit =
                b.checked_sub(b'a').filter(|&d| d < 26)?
                    as usize;
            acc.checked_mul(26)?.checked_add(digit + 1)
        })
        .map(|n| n - 1)
}

fn main() {
    let n = 50_000;
    let names: Vec<String> = (0..n).map(name).collect();
    let map: HashMap<String, usize> =
        names.iter().cloned().zip(0..).collect();
    assert!(
        (0..n)
            .all(|i| index(names[i].as_bytes()) == Some(i))
    );

    // Look up in scattered order, as changes would.
    let probes: Vec<&str> = (0..2_000_000)
        .map(|i| names[(i * 7919) % n].as_str())
        .collect();
    let start = Instant::now();
    let a: usize = probes.iter().map(|p| map[*p]).sum();
    let hashed = start.elapsed();
    let start = Instant::now();
    let b: usize = probes
        .iter()
        .map(|p| index(p.as_bytes()).unwrap())
        .sum();
    let decoded = start.elapsed();
    assert_eq!(a, b);
    println!(
        "HashMap: {hashed:?}  decode: {decoded:?} \
         ({} lookups)",
        probes.len()
    );
}
```

```text
HashMap: 57.778875ms  decode: 13.917625ms
  (2000000 lookups)
```

About 4× in every run (one line of output, wrapped here). VCD id codes use the same scheme with 94 characters, `!` (0x21) to `~` (0x7e), lowest digit first: `!` is 0, `~` is 93, `!!` is 94. Icarus and Verilator number their ids densely, so a `Vec` indexed by the decoded number replaces the map. Keep the `HashMap` as a fallback for writers whose codes decode to huge numbers.

### A pipeline on scoped threads

The structure `waves` needs: one reader, several parsers, and results put back in order. Here it is on something simpler, the line lengths of a text:

```rust
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Cursor, Read};
use std::sync::{Mutex, mpsc};
use std::thread;

/// Line lengths of `input`, computed on `threads`
/// workers, returned in input order.
fn line_lengths(
    mut input: impl BufRead,
    threads: usize,
    block_size: u64,
) -> Vec<usize> {
    let (work_tx, work_rx) =
        mpsc::sync_channel::<(usize, Vec<u8>)>(2 * threads);
    // One queue, shared by every worker:
    let work_rx = Mutex::new(work_rx);
    let (done_tx, done_rx) =
        mpsc::channel::<(usize, Vec<usize>)>();

    thread::scope(|s| {
        for _ in 0..threads {
            let (work_rx, done_tx) =
                (&work_rx, done_tx.clone());
            s.spawn(move || {
                loop {
                    // Not `while let`: its lock guard would
                    // live through the body, so one worker
                    // at a time.
                    let job =
                        work_rx.lock().unwrap().recv();
                    let Ok((seq, block)) = job else {
                        break;
                    }; // queue closed and empty
                    let lens = block
                        .split_inclusive(|&b| b == b'\n')
                        .map(|l| l.len() - 1)
                        .collect();
                    done_tx.send((seq, lens)).unwrap();
                }
            });
        }
        // Only workers hold senders now: the merger
        // ends when they do.
        drop(done_tx);

        let merger = s.spawn(move || {
            let (mut next, mut early, mut all) =
                (0, BTreeMap::new(), Vec::new());
            for (seq, lens) in done_rx {
                early.insert(seq, lens);
                // A reorder buffer: pass results on in
                // order, as soon as they can go.
                while let Some(lens) = early.remove(&next) {
                    all.extend(lens);
                    next += 1;
                }
            }
            all
        });

        for seq in 0.. {
            let mut block = Vec::new();
            input
                .by_ref()
                .take(block_size)
                .read_to_end(&mut block)
                .unwrap();
            if block.is_empty() {
                break;
            }
            // Never split a line:
            input.read_until(b'\n', &mut block).unwrap();
            // Blocks while the queue is full:
            work_tx.send((seq, block)).unwrap();
        }
        // Close the queue: each worker's recv() fails.
        drop(work_tx);
        merger.join().unwrap()
    })
}

fn main() {
    let text: String = (0..300_000)
        .map(|i| format!("{}\n", "x".repeat(i % 97)))
        .collect();
    let expected: Vec<usize> =
        text.lines().map(str::len).collect();
    for threads in [1, 2, 8] {
        for block_size in [10, 4096, 1 << 20] {
            let got = line_lengths(
                BufReader::new(Cursor::new(&text)),
                threads,
                block_size,
            );
            assert_eq!(
                got, expected,
                "threads {threads}, block size {block_size}"
            );
        }
    }
    println!(
        "{} lines, same result for every thread \
         count and block size",
        expected.len()
    );
}
```

```text
300000 lines, same result for every thread count
  and block size
```

Five things make it work:

- **`thread::scope`**: threads spawned inside may borrow from outside (`&work_rx`, the input), because the scope joins them all before it returns. No `Arc`, no `'static`.
- **A bounded queue**: `sync_channel(2 * threads)` blocks the reader when the workers fall behind, so memory stays at a few blocks, however big the file.
- **A shared receiver**: a `Receiver` has one owner; `Mutex<Receiver>` lets every worker take the next job.
- **Closing channels to stop**: dropping the last `Sender` makes `recv()` fail, which ends the workers and then the merger. That is why the code drops `done_tx` and `work_tx` explicitly.
- **A reorder buffer**: results arrive out of order, so a `BTreeMap` keyed by sequence number holds the early ones, and the merger takes them in order as soon as the next one is there. It is the same idea as an in-order scoreboard.

The reader stays on the calling thread. That matters for `waves`: `io::stdin().lock()` is not `Send`, so it can't move to another thread.

### The lock in a `while let`

Why the worker above is a `loop` with a `let`, and not the shorter `while let Ok(job) = rx.lock().unwrap().recv()`:

```rust
use std::sync::{Mutex, mpsc};

fn main() {
    let (tx, rx) = mpsc::channel();
    tx.send(1).unwrap();
    drop(tx);
    let rx = Mutex::new(rx);
    while let Ok(job) = rx.lock().unwrap().recv() {
        println!(
            "while let: job {job}, lock held? {}",
            rx.try_lock().is_err()
        );
    }
    let (tx, rx2) = mpsc::channel();
    tx.send(2).unwrap();
    drop(tx);
    let rx2 = Mutex::new(rx2);
    loop {
        let job = rx2.lock().unwrap().recv();
        let Ok(job) = job else { break };
        println!(
            "let-else: job {job}, lock held? {}",
            rx2.try_lock().is_err()
        );
    }
}
```

```text
while let: job 1, lock held? true
let-else: job 2, lock held? false
```

Temporaries in a `while let` scrutinee live until the end of the loop body, edition 2024 included, so the `MutexGuard` stays locked while the job runs, and the workers take turns. It compiles, passes every correctness check, and is no faster on 8 threads than on 1. The Book's Listing 21-21 makes the same point. A plain `let` drops the guard at its `;`.

### When you need `Arc`

`thread::spawn` requires `'static`: a spawned thread may outlive the function, so it can't borrow from it. Data shared with such threads needs shared ownership, which is `Arc`. Cloning an `Arc` bumps an atomic counter and copies no data:

```rust
use std::sync::Arc;
use std::thread;

fn main() {
    let block: Arc<[u8]> =
        Arc::from(&b"#10\n1!\n#20\n0!\n"[..]);
    let handles: Vec<_> = (0..3)
        .map(|_| {
            // One more owner: a counter bump, no copy.
            let block = Arc::clone(&block);
            thread::spawn(move || {
                block
                    .iter()
                    .filter(|&&b| b == b'\n')
                    .count()
            })
        })
        .collect();
    let counts: Vec<usize> = handles
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    println!(
        "{counts:?}; owners after join: {}",
        Arc::strong_count(&block)
    );
}
```

```text
[4, 4, 4]; owners after join: 1
```

The `waves` loader doesn't need `Arc`: everything lives in one `thread::scope`. Two places in a design like it would. A pool of long-lived worker threads shared by many loads needs `Arc` for the shared tables. And a block that both a worker and the merger hold (`Arc<[u8]>`) frees its memory when the last owner drops it.

### Speculate, then repair

Each worker starts its block in `Mode::Top`, at a line that begins with `#`. That guess is almost always right. It is wrong when a block boundary falls inside a multi-line body comment, and a comment line can start with `#` too:

```text
$comment
step 50000
#250000000 is inside a comment
$end
```

A worker that started on the third line would see a time, then garbage. The fix is to detect, not to prevent. A worker reports the mode its lexer ended in (`lexer.mode()`). If block k ended anywhere but `Top`, the merger throws away block k+1's result and re-parses that block in order, starting from the mode block k ended in.

A processor's branch predictor makes the same bet: guess, run ahead, and redo the work when the guess was wrong. The generator writes such comments, so the checks exercise this path with tiny blocks.

## Your task

- **`src/fast.rs`**: new, the parallel loader. The starter has the types below and `todo!()` bodies. Uncomment `pub mod fast;` in `src/lib.rs`.
- **`src/cli.rs`**: add the `-j`/`--threads` option and the `stats` command, and load through `fast::load`. Every stage 5 check now runs through the new loader too.
- **`examples/gen_vcd.rs`**: provided and read-only; it writes a synthetic dump.

```rust
// src/fast.rs
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// 0: one per core (available_parallelism).
    pub threads: usize,
    /// About this many bytes per block.
    pub block_size: usize,
}

/// threads: 0, block_size: 4 MiB.
impl Default for Options { /* … */ }

/// Exactly Trace::parse's result (or error), for
/// any reader, thread count and block size.
pub fn load(reader: impl BufRead, opts: &Options)
    -> Result<Trace, LoadError>;

/// The bijective base-94 number of an id code.
/// "!" is 0, "~" is 93, "!!" is 94, "\"!" is 95.
/// None for "", any byte outside ! to ~, and on
/// overflow.
pub fn decode_id(code: &[u8]) -> Option<u64>;

/// Counts the bytes read through it. Pass it as
/// `&mut counter`: `&mut R` is a BufRead too.
pub struct CountingReader<R> { /* private */ }

impl<R: BufRead> CountingReader<R> {
    pub fn new(inner: R) -> Self;
    pub fn count(&self) -> u64;
}
// impl Read and BufRead for CountingReader<R>
```

```rust
// src/cli.rs: additions
pub enum Command {
    // …the stage 5 commands, and:
    Stats,
}

pub struct Args {
    // …the stage 5 fields, and:
    /// -j N, --threads N, --threads=N; default 0.
    pub threads: usize,
}
```

`USAGE` gains two lines:

```text
  stats FILE              load time and throughput
  -j, --threads N         loader threads
                          (0, the default: all cores)
```

The rules the checks hold you to:

1. **Same answers**: `fast::load` returns a `Trace` equal (`==`) to `Trace::parse`'s for every input, thread count and block size. On bad input it returns the same `ParseError`: the same kind, on the same line, the first in file order.
2. **Any reader**: `load` takes any `BufRead`, including ones that aren't `Send`. The reader stays on the calling thread.
3. **One thread is no threads**: with `threads: 1`, nothing is spawned; everything runs on the calling thread.
4. **Bounded and stoppable**: at most a few blocks per thread are in memory at once. After an error, reading stops soon, without waiting for the end of the input.
5. **Allocation budget**, with `threads: 1` and 1 MiB blocks: loading a scalar-only dump of about 200 000 changes makes fewer than 2 000 allocations (including reallocations), and each vector change costs at most 2.
6. **The CLI**: `-j` takes a number (else `BadValue`, exit 2). `stats` prints a `field`/`value` table with the rows `bytes` (as read, so it equals the file size), `signals`, `changes`, `threads` (the real count, so 0 becomes the core count), `load_ms` and `mb_per_s`. Every other command loads through `fast::load` with `threads`.

A suggested design (only the rules above are checked):

- **Header**: `read_header` from stage 5, then a dense id table from `decode_id`, falling back to a `HashMap` when the codes decode to numbers far above their count.
- **Blocks**: read about `block_size` bytes, then whole lines until one starts with `#`; that line begins the next block. The text after `$enddefinitions $end` begins block 0.
- **Workers**: each block parses into its own per-signal change lists, starting in `Top` at its first `#time`. It reports its first error (with a block-relative line), its first and last time, its newline count, and its end mode.
- **The merge**: take blocks in order, append each signal's list with the stage 3 invariant applied at the seam, check that time doesn't go backwards across the seam, and turn block lines into file lines with a running sum of newline counts. Re-parse after a wrong mode guess.
- **Stopping**: the merger sets an `AtomicBool` on error, and the reader checks it between blocks.

An example, from one Apple-silicon laptop with 10 cores. Generate the dump first (5 s, 1.63 GB):

```sh
cargo run --release --example gen_vcd -- \
  --signals 64 --steps 4000000 > target/big.vcd
```

Load times for its 58 093 225 changes:

| threads | load |
|---|---|
| 1 | 17.5 s (93 MB/s) |
| 2 | 10.3 s |
| 4 | 6.6 s |
| 8 | 4.0 s (408 MB/s) |

The trace took 3.7–4.1 GB of memory: `Vec<Bit>` costs a byte per bit, plus 32 bytes per change. Stretch goal 2 shrinks that.

On a 203 MB dump from the same generator, `stats` reported 118 MB/s on one thread and 617 MB/s on eight:

```text
$ waves stats -j 8 target/mid.vcd
field         value
bytes     203372475
signals          65
changes     7261785
threads           8
load_ms         329
mb_per_s        617
```

## What the checks test

`tests/stage6_fast.rs`. The checks of stages 1 to 5 run too, and stage 5's now go through `fast::load`.

- **decode_id**: `!`, `~`, `!!`, `"!` and a nine-character code decode; `""`, a space, `é` and ten `~` give `None`. A failure usually means the digits are read from the wrong end.
- **same_as_parse**: both fixtures, three generated dumps and the stage 3 glitch cases, for 1, 2, 3 and 8 threads and block sizes 1, 7, 64, 4096 and the default. A failure usually means the stage 3 invariant isn't applied at a seam.
- **comment_across_blocks**: a body comment with lines starting `#`, at block size 1. A failure usually means no repair after a wrong mode guess.
- **same_errors**: every stage 3 bad body, under every combination above, gives the identical `ParseError`. A failure usually means block-relative line numbers, or a later block's error reported first.
- **non_send_reader**: `load` accepts a reader that holds an `Rc`. A failure usually means the reader was moved into a spawned thread.
- **stops_after_error**: an endless input with an error on line 10, with 4 threads and 64 KiB blocks, returns the error after reading less than 4 MiB. A failure usually means an unbounded queue, or no stop signal.
- **allocations**: a thread-local counting allocator in the test file measures rule 5, with 8 one-bit signals over 50 000 steps, and separately 40 000 changes of 8-bit vectors. A failure usually means `lines()`, a cloned `Value`, or `collect` from `chars()`.
- **cli_threads**: `-j 4`, `--threads=2` and `-j x` (exit 2); `stats` with its six rows, `bytes` equal to the file's size, from a file and from stdin. A failure usually means `bytes` counted the header twice, or never counted it.

## Run it by hand

Make a big dump (in `target/`, so `cargo clean` removes it), then time it at different thread counts:

```sh
cargo run --release --example gen_vcd -- \
  --signals 64 --steps 4000000 > target/big.vcd
cargo build --release
for j in 1 2 4 8; do
  target/release/waves stats -j $j target/big.vcd
done
```

`/usr/bin/time -l` in front of a command (`-v` on Linux) also reports peak memory. The rest of the CLI works as before, now fast:

```sh
target/release/waves query target/big.vcd \
  'count rise(clk) where s3 == 5'
```

## When it goes wrong

- **No faster on 8 threads than on 1**: look for a lock held across the work, such as the `while let` trap above. In the profile, the workers spend their time waiting on the lock instead of parsing.
- **E0277, "`StdinLock<'static>` cannot be sent between threads safely"**: the reader was moved into a spawned thread. Keep reading on the calling thread, and spawn the merger instead.
- **A hang at the end**: some `Sender` is still alive, so a `recv()` loop never ends. Drop the original sender after cloning it for the workers, and drop the work sender when reading is done.
- **A hang after an error**: the merger stopped receiving, the workers block on `send`, and the reader blocks on a full queue. Keep draining results after an error, and stop the reader with a flag.
- **`same_errors` fails on a line number**: block-relative lines need the newline count of every earlier block, including the header's lines.
- **The allocation check fails**: set `<leader>db` on the allocator's `alloc` in the test, run it with `<leader>dn`, and read the backtrace at a hit: it names the line that allocates.

## Go deeper

Docs, under the rustup doc root (`learn docs rust`):

```text
std/thread/fn.scope.html
std/sync/mpsc/fn.sync_channel.html
std/sync/struct.Mutex.html
std/sync/struct.Arc.html
std/alloc/trait.GlobalAlloc.html
std/time/struct.Instant.html
std/thread/fn.available_parallelism.html
std/io/struct.BufReader.html (with_capacity)
std/collections/struct.HashMap.html
  the SipHash 1-3 note at the top
book/ch16-02-message-passing.html
book/ch21-02-multithreaded.html
  Listing 21-21, the while let lock
cargo/reference/profiles.html
```

Real code. Scoped threads, and how `scope` guarantees every thread is joined:

```text
$(rustc --print sysroot)/lib/rustlib/src/rust/
  library/std/src/thread/scoped.rs
```

Once `learn/fetch.sh` fetches them (see PLAN.md): wellen's `read_values`, `determine_thread_chunks` and `parse_body` take another approach to blocks. Each thread starts at an arbitrary byte offset, skips to the next line, and the previous thread reads past its nominal end until the next `#time`. rust-vcd's `idcode.rs` is `decode_id`.

```text
wellen/wellen/src/vcd.rs
rust-vcd/src/idcode.rs
```

Stretch goals, not checked:

1. Load only the signals a query uses. The parsing work stays, but memory and merge time drop sharply, and it is the biggest real-world win.
2. Pack vectors of up to 64 bits as two `u64`s (aval/bval) and measure the memory against the 3.7–4.1 GB above.
3. Dropping 58 million `Vec`s takes over a second at exit. Time it, and consider `std::mem::forget` on the trace at the very end of `main`, after the output is flushed. Why is that safe here, and when would it not be?
