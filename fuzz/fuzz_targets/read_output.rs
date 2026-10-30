//! `stampino_brep::take` on any bytes (TESTING.md T6), what DRAWEXE gives back when reading
//! STEP: its standard output up to the first zero byte, then each file as a little-endian
//! `u32` length and its bytes, face k's triangles the (2k)th and its name the (2k + 1)th. A
//! refusal is an answer; a panic, a hang or an allocation past the limit is a finding. A
//! triangulation taken must be whole: each triangle's points and face among its own.

#![no_main]

use libfuzzer_sys::fuzz_target;
use stampino::Unit;
use stampino_brep::{Part, ReadLimits, take};

/// The files after the output, each `u32` length and its bytes; a length past the end
/// takes what is left.
fn files(mut rest: &[u8]) -> Vec<Vec<u8>> {
    let mut files = Vec::new();
    while let Some((length, after)) = rest.split_first_chunk::<4>() {
        let length = usize::try_from(u32::from_le_bytes(*length)).unwrap_or(usize::MAX);
        let (file, next) = after.split_at(length.min(after.len()));
        files.push(file.to_vec());
        rest = next;
    }
    files
}

fuzz_target!(|data: &[u8]| {
    let (stdout, rest) = match data.iter().position(|b| *b == 0) {
        Some(end) => (&data[..end], &data[end + 1..]),
        None => (data, &data[data.len()..]),
    };
    let files = files(rest);
    let file = |face: usize, part: Part| {
        let k = 2 * face + usize::from(part == Part::Name);
        files.get(k).cloned()
    };
    if let Ok(mesh) = take(stdout, file, Unit::Millimetre, ReadLimits::DEFAULT) {
        let points = mesh.positions().len();
        assert!(mesh.triangles().iter().flatten().all(|k| (*k as usize) < points), "a point not among the points");
        assert_eq!(mesh.faces().len(), mesh.triangles().len(), "a triangle without its face");
        assert!(mesh.faces().iter().all(|f| (*f as usize) < mesh.face_count()), "a face not among the faces");
    }
});
