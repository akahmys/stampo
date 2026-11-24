//! stampino's SDF meets brodo's narrow-band SDF convention, version 2, as its
//! `docs/formats.md` §5 states it (v1.0.0), read here from the grid and its metadata alone:
//! the free pair `brodo.sdf.version` = `2`; voxel v sampled at the image of v + ½ under the
//! transform, its value the signed distance there, negative inside, in the grid's unit;
//! leaves' values clamped to ±N·h; inside tiles −N·h; the background +N·h.
//!
//! The shape is a cylinder of radius 10 from z = 0 to 20 at h = 0.5, deep enough on its
//! axis, 10 against the 1.5 + 3.03 a region's centre needs, for tiles; its distance by the
//! nearest point of its (ρ, z) rectangle (`common::cylinder_distance`).

/// What the tests share.
pub mod common;

use std::error::Error;

use brodo::topology::Location;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{Cylinder, Graph, Node};

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn the_sdf_meets_brodo_s_convention() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(10.0, 0.0, 20.0)))?;
    let sdf = evaluate(&graph, root, &Settings::new(0.5, 3)?)?;
    assert_eq!(sdf.meta.extra.get("brodo.sdf.version").map(String::as_str), Some("2"));
    let h = sdf.meta.voxel_size[0];
    let band = 3.0 * h;
    let map =
        |[x, y, z]: [f64; 3]| sdf.meta.transform.map(|[a, b, c, t]| a * x + b * y + c * z + t);
    let (mut tiles, mut leaves) = (0, 0);
    for z in -8..48 {
        for y in -28..28 {
            for x in -28..28 {
                let v = [x, y, z];
                let got = f64::from(sdf.grid.value_at(v)?);
                let at = map(v.map(|i| f64::from(i) + 0.5));
                assert_eq!(at.map(f64::to_bits), common::centre(v, h).map(f64::to_bits), "{v:?}");
                let want = common::cylinder_distance(at, 10.0, 0.0, 20.0).clamp(-band, band);
                match sdf.grid.topology().locate(v) {
                    Location::Tile(..) => {
                        assert_eq!(got.to_bits(), (-band).to_bits(), "{v:?}: a tile");
                        tiles += 1;
                    }
                    Location::Background => {
                        assert_eq!(got.to_bits(), band.to_bits(), "{v:?}: the background");
                    }
                    Location::Leaf(_) => {
                        assert!(got.abs() <= band, "{v:?}: {got} unclamped");
                        leaves += 1;
                    }
                }
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
            }
        }
    }
    assert!(tiles > 0 && leaves > 0, "{tiles} voxels in tiles, {leaves} in leaves");
    Ok(())
}
