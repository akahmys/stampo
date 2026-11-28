//! M1's impeller's Hermite data at the voxel the first argument gives, moved off the lattice
//! by fractions of a voxel so that no face meets a sample, timed by the caller (`timed.py`):
//! built in HEAD's copy as it is, and in the patched copy under the procedure `Q29B` names.
//! It prints the leaves', voxels' and crossings' counts and a digest of the crossings, as
//! Q29c's did, and with `dump` as its second argument each crossing, a line each: its
//! voxel, axis, fraction's bits, normal's bits and group.

use brodo::field::LEAF_VOXELS;
use brodo::tree::Axis;
use stampino::{Settings, evaluate};
use stampino_param::{Node, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The move, as Q29a's overlap series has it, in voxels.
const MOVE: [f64; 3] = [0.0371, 0.0529, 0.0613];

struct Fold(u64);
impl Fold {
    fn eat(&mut self, w: u32) {
        for b in w.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let h: f64 = args.get(1).ok_or("m1 <h> [dump]")?.parse()?;
    let dump = args.get(2).is_some_and(|a| a == "dump");
    let path = format!(
        "{}/../../crates/stampino/tests/golden/m1_radial_impeller.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let (mut graph, root) = stampino_param::read(&std::fs::read(path)?)?;
    let root = graph.add(Node::Transform(Transform::new(root).moved(MOVE.map(|m| m * h))))?;
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(&graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    let t = set.topology();
    let (mut f, mut crossings) = (Fold(0xcbf2_9ce4_8422_2325), 0_u64);
    for n in t.leaf_numbers() {
        for (k, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    crossings += 1;
                    v.iter().for_each(|x| f.eat(x.cast_unsigned()));
                    f.eat(c.fraction.to_bits());
                    c.normal.iter().for_each(|x| f.eat(x.to_bits()));
                    f.eat(c.group);
                    if dump {
                        let [nx, ny, nz] = c.normal.map(f32::to_bits);
                        println!(
                            "x {} {} {} {k} {:08x} {nx:08x} {ny:08x} {nz:08x} {}",
                            v[0], v[1], v[2], c.fraction.to_bits(), c.group
                        );
                    }
                }
            }
        }
    }
    let voxels = t.leaf_count() * LEAF_VOXELS;
    println!(
        "m1 moved, h {h}: {} leaves, {voxels} voxels, {crossings} crossings, digest {:016x}",
        t.leaf_count(),
        f.0
    );
    Ok(())
}
