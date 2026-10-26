//! `stampino_param::Expression::parse` on any text (TESTING.md T6): a refusal is an answer; a
//! panic, a hang or a stack overflow is a finding. An expression read must write text that
//! reads back to the same expression, written the same.

#![no_main]

use libfuzzer_sys::fuzz_target;
use stampino_param::Expression;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else { return };
    if let Ok(read) = Expression::parse(text) {
        let written = read.to_string();
        let again = Expression::parse(&written).expect("what is written is read");
        assert!(again == read, "reading what was written changed it");
        assert!(again.to_string() == written, "writing it again changed it");
        let _ = read.evaluate(|_| Some(1.5));
    }
});
