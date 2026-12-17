//! The minimum wall thickness check (ARCHITECTURE.md §5.1, §8, ADR-0025, ADR-0045): a known
//! thin wall is reported where it is, thick shapes (convex edges and union seams included) are
//! not, and thicknesses past twice the band work without clamping.

use std::error::Error;

use stampo::brodo::grid::Grid;
use stampo::{EvalError, Settings, Unit, thickness_field, thin_walls};
use stampo_param::{
    Cylinder, Difference, Extrusion, Graph, Node, NodeId, Requirement, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const MIN_THICKNESS: f64 = 2.0;
/// The move off the lattice, in voxels (the tests' own).
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// How far from a wall's thickness the field may read it, relative (Q43b's rule).
const WITHIN: f64 = 0.1;

/// The field's values at the inside voxels a wall's normal crosses between its faces, the
/// wall's middle at `point` and its faces `half` either side along `normal`, the part moved
/// by `moved`: each voxel the one whose centre lies nearest the point.
fn across(
    field: &Grid<f32>,
    point: [f64; 3],
    normal: [f64; 3],
    half: f64,
    h: f64,
    moved: [f64; 3],
) -> Result<Vec<f64>, BoxError> {
    #[expect(clippy::cast_possible_truncation, reason = "a few dozen steps across a wall")]
    let steps = (2.0 * half / (h / 8.0)).ceil() as i32;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for i in 0..=steps {
        let s = -half + 2.0 * half * f64::from(i) / f64::from(steps);
        let x = [0, 1, 2].map(|a| ((point[a] + s * normal[a] + moved[a]) / h - 0.5).round());
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small part")]
        let v = x.map(|c| c as i32);
        let value = f64::from(field.value_at(v)?);
        if seen.insert(v) && value > 0.0 {
            out.push(value);
        }
    }
    Ok(out)
}

fn rectangle(
    graph: &mut Graph,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
) -> Result<NodeId, BoxError> {
    let profile = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(profile, z0, z1)))?)
}

fn settings() -> Result<Settings, BoxError> {
    Ok(Settings::new(H, Settings::DEFAULT_BAND)?)
}

fn thin_of_box(lo: [f64; 3], hi: [f64; 3]) -> Result<Vec<[f64; 3]>, BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = rectangle(&mut graph, lo, hi)?;
    Ok(thin_walls(&graph, root, &settings()?, MIN_THICKNESS)?)
}

#[test]
fn a_thin_plate_is_reported_where_it_is() -> Result<(), BoxError> {
    let thin = thin_of_box([0.0, 0.0, 0.0], [8.0, 8.0, 1.0])?;
    assert_eq!(thin.len(), 512);
    for [x, y, z] in &thin {
        assert!((0.0..8.0).contains(x) && (0.0..8.0).contains(y) && (0.0..1.0).contains(z));
    }
    Ok(())
}

#[test]
fn a_thick_plate_and_its_edges_are_not() -> Result<(), BoxError> {
    assert_eq!(thin_of_box([0.0, 0.0, 0.0], [8.0, 8.0, 4.0])?, Vec::<[f64; 3]>::new());
    Ok(())
}

#[test]
fn a_cylinder_is_not() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    assert_eq!(thin_walls(&graph, root, &settings()?, MIN_THICKNESS)?, Vec::<[f64; 3]>::new());
    Ok(())
}

#[test]
fn a_thin_fin_on_a_thick_block_is_reported_on_the_fin_alone() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let block = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 4.0])?;
    let fin = rectangle(&mut graph, [8.0, 2.0, 1.5], [12.0, 6.0, 2.5])?;
    let root = graph.add(Node::Union(Union::new(vec![block, fin])))?;
    let thin = thin_walls(&graph, root, &settings()?, MIN_THICKNESS)?;
    // The fin has 8 × 8 × 2 = 128 voxels; its first layer at x = 8.25 (16 voxels, depth 0.25)
    // neighbours x = 7.75 inside the block (true Euclidean depth √(0.25² + 0.25²) ≈ 0.354 > 0.25),
    // leaving 7 × 8 × 2 = 112 medial voxels on the fin.
    assert_eq!(thin.len(), 112);
    for [x, y, z] in &thin {
        assert!((8.0..12.0).contains(x) && (2.0..6.0).contains(y) && (1.5..2.5).contains(z));
    }
    Ok(())
}

/// Q30 core property: two overlapping plates (`[0, 1.6]` and `[1.0, 2.6]` in z) form a 2.6 mm
/// thick solid (> 2.0 mm). Raw φ = min(a, b) has two false medial planes at depth 0.75 < 1.0;
/// `d_QEF` sees the true 2.6 mm thickness and reports nothing.
#[test]
fn a_union_seam_in_a_thick_solid_is_not_reported() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 1.6])?;
    let b = rectangle(&mut graph, [0.0, 0.0, 1.0], [8.0, 8.0, 2.6])?;
    let root = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let thin = thin_walls(&graph, root, &settings()?, MIN_THICKNESS)?;
    assert!(thin.is_empty(), "seam falsely reported: {} voxels", thin.len());
    Ok(())
}

/// Q30 core property: `min_thickness` past twice the band splits inside tiles on demand.
/// A 24 × 24 × 12 plate at h = 0.5 (band = 1.5, 2×band = 3.0) has inside tiles (centre depth
/// 6.0 > 1.5 + 3.5√3·0.5 ≈ 4.53); checking at `min_thickness = 13.0` reports its medial layer
/// (depth 5.75 < 6.5), whereas a 24 × 24 × 16 plate (medial depth 7.75 > 6.5) reports nothing.
#[test]
fn a_thickness_past_twice_the_band_is_checked() -> Result<(), BoxError> {
    let s = settings()?;
    let min_t = 13.0; // > 2 * band = 3.0
    let mut graph = Graph::new(Unit::Millimetre);
    let plate12 = rectangle(&mut graph, [0.0, 0.0, 0.0], [24.0, 24.0, 12.0])?;
    assert!(
        stampo::evaluate(&graph, plate12, &s)?.grid.topology().tile_count() > 0,
        "plate12 has no inside tiles to split"
    );
    let thin = thin_walls(&graph, plate12, &s, min_t)?;
    assert!(!thin.is_empty(), "12 mm plate not reported under min_thickness = 13 mm");
    for [x, y, z] in &thin {
        assert!((0.0..24.0).contains(x) && (0.0..24.0).contains(y) && (0.0..12.0).contains(z));
    }
    let plate16 = rectangle(&mut graph, [0.0, 0.0, 0.0], [24.0, 24.0, 16.0])?;
    assert!(thin_walls(&graph, plate16, &s, min_t)?.is_empty(), "16 mm plate reported under 13 mm");
    Ok(())
}

#[test]
fn a_thickness_not_finite_or_not_positive_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 4.0])?;
    let s = settings()?;
    let invalid =
        |requirement| Err(EvalError::InvalidSetting { setting: "min_thickness", requirement });
    assert_eq!(thin_walls(&graph, root, &s, f64::NAN), invalid(Requirement::Finite));
    assert_eq!(thin_walls(&graph, root, &s, 0.0), invalid(Requirement::Positive));
    assert_eq!(thin_walls(&graph, root, &s, -1.0), invalid(Requirement::Positive));
    Ok(())
}

/// A 12 mm thick plate (`h = 0.5`, `band = 1.5`, so `12 mm >> 2 × band = 3 mm`) reports
/// `≈ 12.0` both at its mid-plane and near its surface, and `0.0` outside.
#[test]
fn thickness_field_of_thick_plate_past_twice_band() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = rectangle(&mut graph, [0.0, 0.0, 0.0], [24.0, 24.0, 12.0])?;
    let field = thickness_field(&graph, root, &settings()?)?;
    // Voxel [24, 24, 12] is near the plate centre (12.25, 12.25, 6.25); [24, 24, 1] is near z = 0.
    let mid = f64::from(field.grid.value_at([24, 24, 12])?);
    let near_face = f64::from(field.grid.value_at([24, 24, 1])?);
    let outside = f64::from(field.grid.value_at([24, 24, -2])?);
    assert!((mid - 12.0).abs() <= H, "mid thickness got {mid}, want 12.0 ± {H}");
    assert!((near_face - 12.0).abs() <= H, "near-face thickness got {near_face}, want 12.0 ± {H}");
    assert!(outside.abs() < 1e-12, "outside thickness got {outside}, want 0.0");
    Ok(())
}

/// A 1 mm fin attached to an 8 mm thick block separates cleanly: fin voxels report `≈ 1.0`,
/// block voxels report `≈ 8.0`.
#[test]
fn thickness_field_separates_fin_and_block() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let block = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 8.0])?;
    let fin = rectangle(&mut graph, [8.0, 0.0, 3.5], [12.0, 8.0, 4.5])?;
    let root = graph.add(Node::Union(Union::new(vec![block, fin])))?;
    let field = thickness_field(&graph, root, &settings()?)?;
    // Fin interior at x = 10.25, y = 4.25, z = 3.75 -> voxel [20, 8, 7].
    let fin_t = f64::from(field.grid.value_at([20, 8, 7])?);
    // Block centre at x = 4.25, y = 4.25, z = 4.25 -> voxel [8, 8, 8].
    let block_t = f64::from(field.grid.value_at([8, 8, 8])?);
    assert!((fin_t - 1.0).abs() <= H, "fin thickness got {fin_t}, want 1.0 ± {H}");
    assert!((block_t - 8.0).abs() <= H, "block thickness got {block_t}, want 8.0 ± {H}");
    Ok(())
}

/// Two overlapping 1.6 mm plates forming a 2.6 mm plate report `≈ 2.6` across the union seam,
/// with no false drop to `1.6`.
#[test]
fn thickness_field_ignores_union_seam() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = rectangle(&mut graph, [0.0, 0.0, 0.0], [8.0, 8.0, 1.6])?;
    let b = rectangle(&mut graph, [0.0, 0.0, 1.0], [8.0, 8.0, 2.6])?;
    let root = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let field = thickness_field(&graph, root, &settings()?)?;
    // At z = 1.25 (inside the overlap [1.0, 1.6], voxel [8, 8, 2]).
    let seam_t = f64::from(field.grid.value_at([8, 8, 2])?);
    assert!((seam_t - 2.6).abs() <= H, "union-seam thickness got {seam_t}, want 2.6 ± {H}");
    Ok(())
}

/// M1's radial impeller at `h = 2.0` builds a wall thickness field with `0` outside and hub
/// maximum thickness well above the thin blade thickness.
#[test]
fn thickness_field_of_m1_impeller() -> Result<(), BoxError> {
    let path = format!("{}/tests/golden/m1_radial_impeller.json", env!("CARGO_MANIFEST_DIR"));
    let (graph, root) = stampo_param::read(&std::fs::read(path)?)?;
    let field = thickness_field(&graph, root, &Settings::new(2.0, Settings::DEFAULT_BAND)?)?;
    let mut max_t = 0.0_f64;
    let mut min_pos_t = f64::INFINITY;
    let t = field.grid.topology();
    for n in t.leaf_numbers() {
        for &val in field.grid.field().leaf(t, n)? {
            let v = f64::from(val);
            if v > 0.0 {
                max_t = max_t.max(v);
                min_pos_t = min_pos_t.min(v);
            }
        }
    }
    assert!(min_pos_t < 3.0, "expected thin blade voxels < 3 mm, got min {min_pos_t}");
    assert!(max_t > 6.0, "expected thick hub voxels > 6 mm, got max {max_t}");
    assert!(f64::from(field.grid.value_at([0, 0, -20])?).abs() < 1e-12, "outside not 0");
    Ok(())
}

/// A tube 3 thick about z, radii 8 to 11, at h 0.5 off the lattice, is read 3 within 10 %
/// at every inside voxel across its wall at every 30°: along the lattice's axes too, where
/// the 26 neighbours' deepest voxels leave its middle (`spikes/q43b-thickness-medial`).
/// Those alone, covering within a voxel and corrected across, read a voxel there 0.85
/// under; a ball covering within its radius alone, as before, more than 0.5 under.
#[test]
fn thickness_field_reads_a_tube_s_wall_along_the_lattice_s_axes() -> Result<(), BoxError> {
    let h = 0.5;
    let moved = OFF.map(|o| o * h);
    let mut graph = Graph::new(Unit::Millimetre);
    let outer = graph.add(Node::Cylinder(Cylinder::new(11.0, -8.0, 8.0)))?;
    let inner = graph.add(Node::Cylinder(Cylinder::new(8.0, -9.0, 9.0)))?;
    let tube = graph.add(Node::Difference(Difference::new(outer, inner)))?;
    let root = graph.add(Node::Transform(Transform::new(tube).moved(moved)))?;
    let field = thickness_field(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    for k in 0..12 {
        let a = f64::from(k) * std::f64::consts::PI / 6.0;
        let n = [a.cos(), a.sin(), 0.0];
        let values = across(&field.grid, n.map(|x| 9.5 * x), n, 1.5, h, moved)?;
        assert!(values.len() >= 6, "at {}°, {} inside voxels across", 30 * k, values.len());
        for t in values {
            assert!(
                (t - 3.0).abs() <= WITHIN * 3.0,
                "tube at {}°: a voxel across read {t}, want 3 within 10 %",
                30 * k
            );
        }
    }
    Ok(())
}

/// M1's casing at h 0.5, its walls between two regular 24-gons 3·cos(π/24) thick across a
/// flat (Q42's closed form, which its zero set meets within 8.2e-11), is read so within 10 %
/// at every inside voxel across its wall at Q42's 20 points, flats 0, 2, 5 and 17 at 60°
/// to 300° about its axis (`spikes/q43b-thickness-medial`, its run reading 6.8e-2 over at
/// most). A ball covering within its radius alone leaves a voxel at a face read about 0
/// there: 0.996 under at 60°, flat 17.
#[test]
fn thickness_field_reads_m1_casing_s_wall_across_its_flats() -> Result<(), BoxError> {
    let h = 0.5;
    let path = format!("{}/tests/golden/m1_volute.json", env!("CARGO_MANIFEST_DIR"));
    let (graph, root) = stampo_param::read(&std::fs::read(path)?)?;
    let field = thickness_field(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    let c = (std::f64::consts::PI / 24.0).cos();
    let wall = 3.0 * c;
    for deg in [60.0_f64, 120.0, 180.0, 240.0, 300.0] {
        let theta = deg.to_radians();
        let t = theta / (1.9 * std::f64::consts::PI);
        let (rho_c, s) = (46.0 + 8.0 * t, 4.0 + 5.0 * t);
        for k in [0.0_f64, 2.0, 5.0, 17.0] {
            let a = (k + 0.5) * std::f64::consts::PI / 12.0;
            let (rho, z) = (rho_c + (s + 1.5) * c * a.cos(), 4.0 + (s + 1.5) * c * a.sin());
            let p = [rho * theta.cos(), rho * theta.sin(), z];
            let n = [a.cos() * theta.cos(), a.cos() * theta.sin(), a.sin()];
            let values = across(&field.grid, p, n, 0.5 * wall, h, [0.0; 3])?;
            assert!(values.len() >= 5, "{deg}° flat {k}, {} inside voxels across", values.len());
            for v in values {
                assert!(
                    (v - wall).abs() <= WITHIN * wall,
                    "casing {deg}° flat {k}: a voxel across read {v}, want {wall} within 10 %"
                );
            }
        }
    }
    Ok(())
}

/// A disc 3 thick and 30 in radius on a hub 12 thick and 10 in radius, along (1, 2, 3), at
/// h 1 off the lattice, is read 3 within 10 % at every inside voxel across the disc from 13
/// to 27 from its axis: a ball beside the hub or the rim, whose neighbour's nearest point
/// lies on a face meeting it at 60° or more, does not read the thick part into the thin
/// wall (`spikes/q43b-thickness-medial`). Corrected over every neighbour across, the field
/// reads a voxel at 13 from the axis 0.31 over.
#[test]
fn thickness_field_reads_a_thin_disc_on_a_thick_hub_as_the_disc() -> Result<(), BoxError> {
    let h = 1.0;
    let moved = OFF.map(|o| o * h);
    let l = 14.0_f64.sqrt();
    let n = [1.0 / l, 2.0 / l, 3.0 / l];
    let mut graph = Graph::new(Unit::Millimetre);
    let disc = graph.add(Node::Cylinder(Cylinder::new(30.0, -1.5, 1.5)))?;
    let hub = graph.add(Node::Cylinder(Cylinder::new(10.0, -6.0, 6.0)))?;
    let both = graph.add(Node::Union(Union::new(vec![disc, hub])))?;
    let side = [-n[1], n[0], 0.0].map(|x| x / (n[0] * n[0] + n[1] * n[1]).sqrt());
    let turned = graph.add(Node::Transform(Transform::new(both).turned(side, n[2].acos())))?;
    let root = graph.add(Node::Transform(Transform::new(turned).moved(moved)))?;
    let field = thickness_field(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    // In the disc's plane: u = n × x, v = n × u.
    let u = [0.0, n[2], -n[1]].map(|x| x / (n[1] * n[1] + n[2] * n[2]).sqrt());
    let v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
    for rho in [13.0, 16.0, 20.0, 24.0, 27.0] {
        for deg in [0.0_f64, 90.0, 180.0, 270.0] {
            let (c, s) = (deg.to_radians().cos(), deg.to_radians().sin());
            let p = [0, 1, 2].map(|i| rho * (c * u[i] + s * v[i]));
            let values = across(&field.grid, p, n, 1.5, h, moved)?;
            assert!(values.len() >= 2, "ρ {rho} at {deg}°, {} inside voxels across", values.len());
            for t in values {
                assert!(
                    (t - 3.0).abs() <= WITHIN * 3.0,
                    "disc ρ {rho} at {deg}°: a voxel across read {t}, want 3 within 10 %"
                );
            }
        }
    }
    Ok(())
}
