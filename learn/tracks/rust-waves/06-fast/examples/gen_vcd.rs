//! Writes a synthetic VCD to stdout, for timing the loaders:
//!
//!     cargo run --release --example gen_vcd -- \
//!       --signals 64 --steps 4000000 > target/big.vcd
//!
//! The same arguments always give the same bytes: it uses its own xorshift, not the clock.

use std::io::{self, BufWriter, Write};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// The id code of signal `n`: `!`, `"`, … `~`, `!!`, `"!`, … (bijective base 94).
fn code(mut n: usize) -> String {
    let mut s = String::new();
    loop {
        s.push(char::from(b'!' + (n % 94) as u8));
        if n < 94 {
            return s;
        }
        n = n / 94 - 1;
    }
}

fn change(rng: &mut Rng, id: &str, width: u32) -> String {
    let r = rng.next();
    if width == 1 {
        let v = match r % 16 {
            0 => 'x',
            1 => 'z',
            n if n.is_multiple_of(2) => '0',
            _ => '1',
        };
        return format!("{v}{id}\n");
    }
    let bits: String = (0..width.min(64))
        .rev()
        .map(|b| if r >> b & 1 == 1 { '1' } else { '0' })
        .collect();
    let bits = bits.trim_start_matches('0'); // writers drop leading zeros
    format!("b{} {id}\n", if bits.is_empty() { "0" } else { bits })
}

fn main() -> io::Result<()> {
    let (mut signals, mut steps, mut seed) = (64usize, 100_000u64, 1u64);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let value: u64 = match args.next().and_then(|v| v.parse().ok()) {
            Some(v) => v,
            None => {
                eprintln!(
                    "gen_vcd: {flag} needs a number\nusage: gen_vcd [--signals N] [--steps N] [--seed N]"
                );
                std::process::exit(2);
            }
        };
        match flag.as_str() {
            "--signals" => signals = value as usize,
            "--steps" => steps = value,
            "--seed" => seed = value.max(1),
            _ => {
                eprintln!("gen_vcd: unknown option {flag}");
                std::process::exit(2);
            }
        }
    }
    let widths: Vec<u32> = (0..signals)
        .map(|i| [1, 1, 1, 4, 8, 32, 64, 128][i % 8])
        .collect();
    let ids: Vec<String> = (0..signals).map(|i| code(i + 1)).collect();
    let mut out = BufWriter::with_capacity(1 << 20, io::stdout().lock());
    writeln!(
        out,
        "$version gen_vcd $end\n$timescale 1ps $end\n$scope module top $end"
    )?;
    writeln!(out, "$var wire 1 {} clk $end", code(0))?;
    for (i, (w, id)) in widths.iter().zip(&ids).enumerate() {
        let index = if *w > 1 {
            format!(" [{}:0]", w - 1)
        } else {
            String::new()
        };
        writeln!(out, "$var wire {w} {id} s{i}{index} $end")?;
    }
    writeln!(
        out,
        "$upscope $end\n$enddefinitions $end\n#0\n$dumpvars\n0{}",
        code(0)
    )?;
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for (w, id) in widths.iter().zip(&ids) {
        out.write_all(change(&mut rng, id, *w).as_bytes())?;
    }
    writeln!(out, "$end")?;
    for step in 1..=steps {
        writeln!(out, "#{}\n{}{}", step * 5000, step % 2, code(0))?;
        for (w, id) in widths.iter().zip(&ids) {
            if rng.next().is_multiple_of(4) {
                out.write_all(change(&mut rng, id, *w).as_bytes())?;
            }
        }
        if step.is_multiple_of(50_000) {
            // A comment with a line that starts with `#`: the parallel loader's hard case.
            writeln!(
                out,
                "$comment\nstep {step}\n#{} is inside a comment\n$end",
                step * 5000
            )?;
        }
    }
    out.flush()
}
