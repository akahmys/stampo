//! `read_graph`'s seeds (TESTING.md T6, ADR-0006): each is read as accepted and written back
//! to its own bytes, so that the fuzzer starts past refusals, and a change of the format
//! that leaves a seed behind fails here.

use std::error::Error;
use std::path::Path;

use stampo_param::{canonical, read};

type BoxError = Box<dyn Error + Send + Sync>;

/// The seeds the repository holds; a count, so that losing them fails too.
const SEEDS: usize = 6;

#[test]
fn every_seed_is_read_and_is_canonical() -> Result<(), BoxError> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fuzz/seeds/read_graph");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        let bytes = std::fs::read(&path)?;
        let (graph, root) = read(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        assert!(canonical(&graph, root)? == bytes, "{} is not canonical", path.display());
        count += 1;
    }
    assert_eq!(count, SEEDS, "seeds in {}", dir.display());
    Ok(())
}
