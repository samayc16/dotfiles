use std::io::{self, BufWriter};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut out = BufWriter::new(io::stdout().lock());
    let args = std::env::args_os().skip(1);
    waves::cli::run(args, &mut out, &mut io::stderr())
}
