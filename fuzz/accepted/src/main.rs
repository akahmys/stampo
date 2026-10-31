//! `accepted <target> <dir>`: how many of the files in `dir` the fuzz target `<target>` reads
//! as accepted, each read as `fuzz/fuzz_targets/<target>.rs` reads it (TESTING.md T6). A
//! target added or changed is matched here by hand; nothing checks that the two agree.

use stampino::Unit;
use stampino_brep::{Part, ReadLimits, take};

/// `read_output`'s input: DRAWEXE's output up to the first zero byte, then each file as a
/// little-endian `u32` length and its bytes, a length past the end taking what is left.
fn output(data: &[u8]) -> bool {
    let (stdout, mut rest) = match data.iter().position(|b| *b == 0) {
        Some(end) => (&data[..end], &data[end + 1..]),
        None => (data, &data[data.len()..]),
    };
    let mut files = Vec::new();
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(usize::MAX);
        let (file, next) = after.split_at(length.min(after.len()));
        files.push(file.to_vec());
        rest = next;
    }
    let file = |face: usize, part: Part| files.get(2 * face + usize::from(part == Part::Name)).cloned();
    take(stdout, file, Unit::Millimetre, ReadLimits::DEFAULT).is_ok()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, target, dir] = args.as_slice() else {
        eprintln!("usage: accepted <target> <dir>");
        std::process::exit(2);
    };
    let accepts: fn(&[u8]) -> bool = match target.as_str() {
        "read_graph" => |data| stampino_param::read(data).is_ok(),
        "parse_expression" => |data| {
            std::str::from_utf8(data).is_ok_and(|text| stampino_param::Expression::parse(text).is_ok())
        },
        "read_output" => output,
        _ => {
            eprintln!("accepted: no target {target}");
            std::process::exit(2);
        }
    };
    let (mut read, mut accepted) = (0_usize, 0_usize);
    for entry in std::fs::read_dir(dir).expect("the directory is read") {
        let data = std::fs::read(entry.expect("its entry is read").path()).expect("a file is read");
        read += 1;
        accepted += usize::from(accepts(&data));
    }
    println!("{target}: {accepted} of {read} accepted");
}
