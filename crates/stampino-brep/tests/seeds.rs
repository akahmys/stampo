//! `fuzz/seeds/read_output/` still read as accepted (TESTING.md §3, ADR-0006): each seed is
//! DRAWEXE's output for a file stampino or OpenCASCADE wrote, framed as the fuzz target reads
//! it, its standard output, a zero byte, then each face's triangles and name, each a
//! little-endian `u32` length and its bytes.

use std::path::Path;

use stampino::Unit;
use stampino_brep::{Names, Part, ReadLimits, take};

/// The seed's output and files, as `fuzz/fuzz_targets/read_output.rs` splits them.
fn split(data: &[u8]) -> (&[u8], Vec<Vec<u8>>) {
    let end = data.iter().position(|b| *b == 0).expect("a zero byte after the output");
    let (stdout, mut rest) = (&data[..end], &data[end + 1..]);
    let mut files = Vec::new();
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = usize::try_from(u32::from_le_bytes(*length)).unwrap();
        let (file, next) = after.split_at(length);
        files.push(file.to_vec());
        rest = next;
    }
    (stdout, files)
}

/// Each seed is taken whole: its faces as many as its output says, named or not as it says.
#[test]
fn each_seed_is_read_as_accepted() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/read_output");
    let mut seeds: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    seeds.sort();
    let found: Vec<(String, usize, bool)> = seeds
        .iter()
        .map(|path| {
            let data = std::fs::read(path).unwrap();
            let (stdout, files) = split(&data);
            let file = |face: usize, part: Part| {
                files.get(2 * face + usize::from(part == Part::Name)).cloned()
            };
            let mesh = take(stdout, file, Unit::Millimetre, ReadLimits::DEFAULT)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let named = matches!(mesh.names(), Names::Named(_));
            (path.file_name().unwrap().to_string_lossy().into_owned(), mesh.face_count(), named)
        })
        .collect();
    let expected = [("box.bin", 6, false), ("cylinder.bin", 5, true), ("pattern.bin", 18, true)];
    assert_eq!(found, expected.map(|(n, f, k)| (n.to_owned(), f, k)));
}
