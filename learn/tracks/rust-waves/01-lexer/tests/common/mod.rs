//! Helpers shared by every stage's checks. Read-only: `learn check` refreshes this file.
#![allow(dead_code)] // each stage's checks use a different subset

/// A file from `tests/data/`.
pub fn fixture(name: &str) -> String {
    let path = format!("tests/data/{name}");
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("can't read {path}: {e}"))
}

pub const ICARUS: &str = "icarus_counter.vcd";
pub const VERILATOR: &str = "verilator_counter.vcd";

/// A small deterministic xorshift: std has no random numbers, and checks must repeat.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A synthetic dump with what real ones contain: a clock, scalars with x and z, vectors of
/// several widths written with leading bits dropped, a real, repeated values, same-time
/// rewrites, `$dumpoff`/`$dumpon`, and multi-line comments whose lines start with `#`.
pub fn generated(seed: u64, steps: u64) -> String {
    let widths = [1u32, 1, 1, 4, 8, 32, 128];
    let mut rng = Rng::new(seed);
    let mut s = String::from("$date today $end\n$timescale 10ns $end\n$scope module top $end\n");
    s += "$var wire 1 ! clk $end\n$var real 64 \" level $end\n";
    for (i, w) in widths.iter().enumerate() {
        let id = char::from(b'#' + i as u8);
        let index = if *w > 1 {
            format!(" [{}:0]", w - 1)
        } else {
            String::new()
        };
        s += &format!("$var wire {w} {id} s{i}{index} $end\n");
    }
    s += "$upscope $end\n$enddefinitions $end\n#0\n$dumpvars\n0!\nr0 \"\n";
    for (i, w) in widths.iter().enumerate() {
        s += &value(&mut rng, *w, char::from(b'#' + i as u8));
    }
    s += "$end\n";
    for step in 1..=steps {
        s += &format!("#{}\n{}!\n", step * 5, step % 2);
        for (i, w) in widths.iter().enumerate() {
            let id = char::from(b'#' + i as u8);
            match rng.below(8) {
                0 | 1 => s += &value(&mut rng, *w, id),
                2 => {
                    // two writes in one time step: only the last one counts
                    s += &value(&mut rng, *w, id);
                    s += &value(&mut rng, *w, id);
                }
                _ => {}
            }
        }
        match rng.below(40) {
            0 => s += &format!("r{}.5 \"\n", rng.below(100)),
            1 => {
                s += &format!(
                    "$comment\nnote {step}\n#{} inside a comment\n$end\n",
                    step * 5
                )
            }
            2 => s += "$dumpoff\nx!\nx#\n$end\n",
            3 => s += "$dumpon\n0!\n0#\n$end\n",
            _ => {}
        }
    }
    s
}

fn value(rng: &mut Rng, width: u32, id: char) -> String {
    let r = rng.next();
    if width == 1 {
        let v = ['0', '1', '0', '1', '0', '1', 'x', 'z'][(r % 8) as usize];
        return format!("{v}{id}\n");
    }
    let mut bits: String = (0..width.min(64))
        .rev()
        .map(|b| if r >> b & 1 == 1 { '1' } else { '0' })
        .collect();
    match r >> 60 {
        0 => bits.replace_range(0..1, "x"),
        1 => bits.replace_range(0..1, "z"),
        _ => {}
    }
    let short = bits.trim_start_matches('0');
    format!("b{} {id}\n", if short.is_empty() { "0" } else { short })
}
