//! The project's own tooling (CODING.md Rule 11): nothing depends on it, and it may print.
//!
//! `xtask boundary CASE SIZE [h]` builds one of the input boundary's probe cases
//! (TESTING.md T10, ADR-0024) and prints one line: `RESULT ok …` with what was made, or
//! `RESULT refused …` with the error, `h` asking for Hermite data. It does not time
//! itself: `scripts/audit/boundary.py` runs it through `timed.py`'s wait and reads its time
//! and memory, so that a time is taken as TESTING.md T13 asks.
//!
//! `xtask bits …` writes a grid's and Hermite data's bits and compares two such files
//! (`bits.rs`).
#![expect(clippy::print_stdout, reason = "xtask reports on stdout (CODING.md Rule 18)")]

mod bits;
mod boundary;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("boundary") => boundary::run(args.get(1..).unwrap_or_default()),
        Some("bits") => bits::run(args.get(1..).unwrap_or_default()),
        _ => Err("usage: xtask boundary CASE SIZE [h] | bits …".to_owned()),
    };
    match result {
        Ok(line) => {
            println!("{line}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            println!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}
