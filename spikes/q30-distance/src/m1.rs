//! M1's impeller at the voxel the first argument gives, evaluated, then offset inwards by
//! 0.5 and opened by 0.5, timed by the caller (`timed.py`), under the mode `Q30` names:
//! the leaves of each output and a digest of their values, so that two modes' work is seen
//! to be the same.

use stampino::{Sdf, Settings, evaluate, offset, opening};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A digest of `sdf`'s leaves' values, by their bits.
fn digest(sdf: &Sdf) -> Result<u64, BoxError> {
    let mut d: u64 = 0xcbf2_9ce4_8422_2325;
    let t = sdf.grid.topology();
    for n in t.leaf_numbers() {
        for v in sdf.grid.field().leaf(t, n)? {
            for b in v.to_bits().to_le_bytes() {
                d = (d ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    Ok(d)
}

fn main() -> Result<(), BoxError> {
    let h: f64 = std::env::args().nth(1).ok_or("m1 <h>")?.parse()?;
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m1_radial_impeller.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let (graph, root) = stampino_param::read(&std::fs::read(path)?)?;
    let sdf = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    let inward = offset(&sdf, -0.5, Settings::DEFAULT_MAX_REGIONS)?;
    let opened = opening(&sdf, 0.5, Settings::DEFAULT_MAX_REGIONS)?;
    for (name, s) in [("sdf", &sdf), ("offset in", &inward), ("opening", &opened)] {
        println!("m1 h {h} mode {} {name}: {} leaves, digest {:016x}", stampino::q30::mode(), s.grid.topology().leaf_count(), digest(s)?);
    }
    Ok(())
}
