//! `stampino_param::read` on any bytes (TESTING.md T6): a refusal is an answer; a panic, a
//! hang or an allocation past the limit is a finding. A graph read must write canonically,
//! and read back to the same bytes.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok((graph, root)) = stampino_param::read(data) {
        let bytes = stampino_param::canonical(&graph, root).expect("a graph read is written");
        let (again, again_root) = stampino_param::read(&bytes).expect("what is written is read");
        let rewritten = stampino_param::canonical(&again, again_root).expect("and written again");
        assert!(rewritten == bytes, "writing what was read back changed it");
    }
});
