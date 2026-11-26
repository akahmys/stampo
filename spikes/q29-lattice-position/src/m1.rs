//! M1's impeller's Hermite data at a voxel of 1, timed by the caller (`timed.py`): built in
//! HEAD's copy as it is, and in the patched copy, where `Q29_SHIFT` moves the lattice.

use stampino::{Settings, evaluate};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), BoxError> {
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m1_radial_impeller.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let (graph, root) = stampino_param::read(&std::fs::read(path)?)?;
    let settings =
        Settings::new(1.0, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(&graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    println!("m1: {} leaves of Hermite data", set.topology().leaf_count());
    Ok(())
}
