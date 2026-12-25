//! Closed voids (`stampo::closed_voids`, ADR-0048): solid and open-pocket shapes have
//! none; closed shells (including large cavities whose interior is unallocated background)
//! report the void with volume and an interior point; draining a cavity removes it; M1's
//! impeller has none.

/// What the tests share.
pub mod common;

use stampo::{EvalError, Settings, Unit, closed_voids, evaluate, mass_properties};
use stampo_param::primitives::cuboid;
use stampo_param::{Cylinder, Difference, Graph, Node, Shell, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// An SDF changed since it was evaluated so that it is none on one voxel size, its metadata
/// stating no convention or stretched along x, or a value of its made no number, is refused by its
/// voids and its mass (ADR-0060).
#[test]
fn an_sdf_changed_past_an_sdf_is_refused() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let sdf = evaluate(&g, b, &common::settings(0.1)?)?;
    let (mut unmarked, mut stretched, mut broken) = (sdf.clone(), sdf.clone(), sdf);
    unmarked.meta.extra.clear();
    stretched.meta.transform[0][0] = 0.2;
    broken.grid.par_update_leaves(|_, _, values| -> Result<(), EvalError> {
        values.fill(f32::NAN);
        Ok(())
    })?;
    for sdf in [unmarked, stretched] {
        let found = [closed_voids(&sdf).err(), mass_properties(&sdf).err()];
        for refused in found {
            assert!(matches!(refused, Some(EvalError::SdfRefused { .. })), "{refused:?}");
        }
    }
    let found = [closed_voids(&broken).err(), mass_properties(&broken).err()];
    assert_eq!(found, [Some(EvalError::NotFinite), Some(EvalError::NotFinite)]);
    Ok(())
}

/// A solid box, a box with a through-hole, and a box with a blind pocket open to one face
/// all have zero closed voids.
#[test]
fn solid_and_open_cavity_have_no_voids() -> Result<(), BoxError> {
    let settings = common::settings(0.1)?;
    // 1. Plain solid box.
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    assert!(closed_voids(&evaluate(&g, b, &settings)?)?.is_empty(), "solid box has a void");

    // 2. Through-hole cylinder.
    let hole = g.add(Node::Cylinder(Cylinder::new(0.4, -2.0, 2.0)))?;
    let through = g.add(Node::Difference(Difference::new(b, hole)))?;
    assert!(closed_voids(&evaluate(&g, through, &settings)?)?.is_empty(), "through-hole has void");

    // 3. Blind pocket open to the +z face.
    let pocket = cuboid(&mut g, [1.0, 1.0, 1.5])?;
    let pocket = g.add(Node::Transform(Transform::new(pocket).moved([0.0, 0.0, 0.5])))?;
    let open = g.add(Node::Difference(Difference::new(b, pocket)))?;
    assert!(closed_voids(&evaluate(&g, open, &settings)?)?.is_empty(), "open pocket has a void");
    Ok(())
}

/// A large `Node::Shell` (10 × 10 × 10 box, wall 1.0, cavity 8 × 8 × 8 = 512) at `h = 0.25`
/// has a 32³-voxel cavity whose deep interior is unallocated background (past `band = 3h`);
/// `closed_voids` detects 1 void, counts the background blocks in its volume, and returns a
/// point inside the cavity (`φ > 0`).
#[test]
fn shell_and_large_hollow_cavity_are_detected_with_volume() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let outer = cuboid(&mut g, [10.0, 10.0, 10.0])?;
    let shell = g.add(Node::Shell(Shell::new(outer, 1.0)))?;
    let h = 0.25;
    let sdf = evaluate(&g, shell, &common::settings(h)?)?;
    let voids = closed_voids(&sdf)?;
    assert_eq!(voids.len(), 1, "expected 1 closed void, got {}", voids.len());
    let v = voids[0];
    let want_vol = 8.0 * 8.0 * 8.0;
    let rel = (v.volume - want_vol).abs() / want_vol;
    assert!(rel <= 0.05, "void volume got {:.3}, want {want_vol:.3}, rel {rel:e}", v.volume);
    // Representative point lies strictly inside the inner cavity [-4, 4]³.
    for c in v.point {
        assert!(c.abs() < 4.0, "void point {:?} outside cavity [-4, 4]³", v.point);
    }
    // Bounds enclose the cavity and stay inside the outer box [-5, 5]³.
    for a in 0..3 {
        assert!(v.bounds[0][a] >= -4.5 && v.bounds[0][a] <= -3.5, "lo {:?}", v.bounds);
        assert!(v.bounds[1][a] >= 3.5 && v.bounds[1][a] <= 4.5, "hi {:?}", v.bounds);
    }
    Ok(())
}

/// Two separated interior cavities inside one block yield 2 closed voids; drilling a drain
/// hole from the exterior into one of them reduces the count to 1.
#[test]
fn two_separate_cavities_and_drained_cavity() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let block = cuboid(&mut g, [10.0, 4.0, 4.0])?;
    let c1 = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let c1 = g.add(Node::Transform(Transform::new(c1).moved([-2.5, 0.0, 0.0])))?;
    let c2 = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let c2 = g.add(Node::Transform(Transform::new(c2).moved([2.5, 0.0, 0.0])))?;
    let cut1 = g.add(Node::Difference(Difference::new(block, c1)))?;
    let two_cavities = g.add(Node::Difference(Difference::new(cut1, c2)))?;

    let settings = common::settings(0.25)?;
    let before = closed_voids(&evaluate(&g, two_cavities, &settings)?)?;
    assert_eq!(before.len(), 2, "expected 2 closed voids, got {}", before.len());

    // Drill a drain hole from +z into the x = -2.5 cavity.
    let drain = g.add(Node::Cylinder(Cylinder::new(0.5, 0.0, 3.0)))?;
    let drain = g.add(Node::Transform(Transform::new(drain).moved([-2.5, 0.0, 0.0])))?;
    let drained = g.add(Node::Difference(Difference::new(two_cavities, drain)))?;
    let after = closed_voids(&evaluate(&g, drained, &settings)?)?;
    assert_eq!(after.len(), 1, "expected 1 closed void after drain, got {}", after.len());
    assert!(after[0].point[0] > 0.0, "remaining void should be at x > 0, got {:?}", after[0].point);
    Ok(())
}

/// M1's radial impeller has no trapped closed voids.
#[test]
fn m1_impeller_has_no_closed_voids() -> Result<(), BoxError> {
    let path = format!("{}/tests/golden/m1_radial_impeller.json", env!("CARGO_MANIFEST_DIR"));
    let (g, root) = stampo_param::read(&std::fs::read(path)?)?;
    let sdf = evaluate(&g, root, &Settings::new(1.0, Settings::DEFAULT_BAND)?)?;
    let voids = closed_voids(&sdf)?;
    assert!(voids.is_empty(), "m1 impeller reported {} closed voids", voids.len());
    Ok(())
}
