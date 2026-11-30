//! Blends (ARCHITECTURE.md §5.1, ADR-0035) against the rolling ball's join of their
//! operands' distances, each worked out by its closed form (TESTING.md T8), at every voxel of
//! a box holding both and the band past them, background and tiles included.
//!
//! The pairs are Q13's (`spikes/q13-smooth/REPORT.md`): two beams crossing at different
//! heights, two overlapping cylinders, a beam through a cylinder; at a voxel of 0.25 and a
//! band of 3, each joined three ways by a radius of 0.75, as wide as the band, and of 3, four
//! times as wide, whose operands are evaluated at a band of 12. The round union of distances
//! a and b by r is max(r, min(a, b)) − |(max(r − a, 0), max(r − b, 0))|, the difference
//! −round(−a, b), the intersection −round(−a, −b).
//!
//! - **The values.** Every voxel's value is the closed form's clamped to the band, within
//!   2.383e-6: ten times the most an operand's grid was off its closed form in Q13's
//!   spike, `OUTPUT.txt`, so that the operands' own error passes and a voxel joined from
//!   values clamped short of the radius does not: the nearest such, the spike's beams
//!   joined by 3 with their operands a voxel short of it, were off by 3.005e-3, and the
//!   most a voxel was off here was 9.749e-8 when this test was written (2026-11-09).
//! - **The topology.** A voxel within the band lies in a leaf, a tile's is inside past the
//!   band, the background's outside past it.
//! - **The seam.** Each case has voxels within the band where the blend and the hard
//!   Boolean differ by more than ten times the tolerance, so that the hard Boolean fails it.

/// What the tests share.
pub mod common;

use std::error::Error;

use brodo::topology::Location;
use stampino::{EvalError, Settings, Source, Unit, evaluate, evaluate_with_sources, redistance};
use stampino_param::{
    Blend, BlendOperation, Curve, Extrusion, Graph, Node, NodeId, Profile, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
const BAND: f64 = 3.0 * H;
/// Ten times the most an operand's grid was off its closed form, Q13's `OUTPUT.txt`.
const TOLERANCE: f64 = 2.383e-6;

/// A solid with a closed-form distance: a box [x0, x1, y0, y1, z0, z1], or a cylinder
/// along z, centre (x, y), radius, z0, z1.
#[derive(Clone, Copy)]
enum Solid {
    Block([f64; 6]),
    Disc([f64; 5]),
}

impl Solid {
    fn distance(self, p: [f64; 3]) -> f64 {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                let q = [
                    (p[0] - 0.5 * (x0 + x1)).abs() - 0.5 * (x1 - x0),
                    (p[1] - 0.5 * (y0 + y1)).abs() - 0.5 * (y1 - y0),
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                let out = q.iter().map(|v| v.max(0.0).powi(2)).sum::<f64>().sqrt();
                out + q[0].max(q[1]).max(q[2]).min(0.0)
            }
            Self::Disc([cx, cy, r, z0, z1]) => {
                let q = [
                    (p[0] - cx).hypot(p[1] - cy) - r,
                    (p[2] - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0),
                ];
                q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
            }
        }
    }

    fn bounds(self) -> [[f64; 3]; 2] {
        match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => [[x0, y0, z0], [x1, y1, z1]],
            Self::Disc([cx, cy, r, z0, z1]) => [[cx - r, cy - r, z0], [cx + r, cy + r, z1]],
        }
    }

    fn add(self, graph: &mut Graph) -> Result<NodeId, BoxError> {
        Ok(match self {
            Self::Block([x0, x1, y0, y1, z0, z1]) => {
                let rect = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                graph.add(Node::Extrusion(Extrusion::new(rect, z0, z1)))?
            }
            Self::Disc([cx, cy, r, z0, z1]) => {
                let circle = graph.add(Node::Curve(Curve::circle([cx, cy], r)))?;
                graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), z0, z1)))?
            }
        })
    }
}

const BEAM_X: Solid = Solid::Block([-3.0, 3.0, -1.0, 1.0, -1.0, 1.0]);
const BEAM_Y: Solid = Solid::Block([-1.0, 1.0, -3.0, 3.0, -0.5, 1.5]);
const DISC_A: Solid = Solid::Disc([0.0, 0.0, 2.0, -1.0, 3.0]);
const DISC_B: Solid = Solid::Disc([2.5, 0.0, 2.0, 0.0, 4.0]);
const DISC_C: Solid = Solid::Disc([2.0, 0.0, 1.5, -2.0, 2.0]);

const PAIRS: [(&str, Solid, Solid); 3] =
    [("beams", BEAM_X, BEAM_Y), ("discs", DISC_A, DISC_B), ("beam-disc", BEAM_X, DISC_C)];

const OPERATIONS: [BlendOperation; 3] =
    [BlendOperation::Union, BlendOperation::Difference, BlendOperation::Intersection];

/// The rolling ball's union of distances `a` and `b` by `r`, written apart from the code.
fn round(a: f64, b: f64, r: f64) -> f64 {
    let (u, v) = ((r - a).max(0.0), (r - b).max(0.0));
    a.min(b).max(r) - u.hypot(v)
}

fn blended(operation: BlendOperation, a: f64, b: f64, r: f64) -> f64 {
    match operation {
        BlendOperation::Union => round(a, b, r),
        BlendOperation::Difference => -round(-a, b, r),
        BlendOperation::Intersection => -round(-a, -b, r),
    }
}

fn hard(operation: BlendOperation, a: f64, b: f64) -> f64 {
    match operation {
        BlendOperation::Union => a.min(b),
        BlendOperation::Difference => a.max(-b),
        BlendOperation::Intersection => a.max(b),
    }
}

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

fn centre(v: [i32; 3], h: f64) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * h)
}

/// The voxels of the box holding `solids`, grown by the band and a leaf of 8 voxels.
#[expect(clippy::cast_possible_truncation, reason = "a few hundred voxels")]
fn voxels(solids: &[Solid], h: f64, band: f64) -> Vec<[i32; 3]> {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for s in solids {
        let [l, u] = s.bounds();
        for k in 0..3 {
            lo[k] = lo[k].min(l[k] - band - 8.0 * h);
            hi[k] = hi[k].max(u[k] + band + 8.0 * h);
        }
    }
    let range = |k: usize| ((lo[k] / h).floor() as i32)..((hi[k] / h).ceil() as i32);
    let mut out = Vec::new();
    for z in range(2) {
        for y in range(1) {
            for x in range(0) {
                out.push([x, y, z]);
            }
        }
    }
    out
}

/// What a check of one SDF found: the voxels where the blend and the hard Boolean differ
/// past ten times the tolerance within the band.
struct Checked {
    seam: u32,
}

/// Checks `grid` against `want` at every voxel of `box_`: its value within the tolerance of
/// `want` clamped to `band`, its place in the topology by that value.
fn check(
    grid: &brodo::grid::Grid<f32>,
    box_: &[[i32; 3]],
    h: f64,
    band: f64,
    want: impl Fn([f64; 3]) -> (f64, f64),
    name: &str,
) -> Result<Checked, BoxError> {
    let mut found = Checked { seam: 0 };
    for &v in box_ {
        let (blend, hard) = want(centre(v, h));
        let wanted = blend.clamp(-band, band);
        let got = f64::from(grid.value_at(v)?);
        let off = (got - wanted).abs();
        assert!(off <= TOLERANCE, "{name} {v:?}: {got} instead of {wanted}");
        match grid.topology().locate(v) {
            Location::Leaf(_) => {}
            Location::Tile(..) => assert!(wanted <= -band + TOLERANCE, "{name} {v:?}: a tile"),
            Location::Background => {
                assert!(wanted >= band - TOLERANCE, "{name} {v:?}: the background");
            }
        }
        if blend.abs() < band && (blend - hard).abs() > 10.0 * TOLERANCE {
            found.seam += 1;
        }
    }
    Ok(found)
}

#[test]
fn a_blend_is_the_rolling_ball_s_join_of_its_operands() -> Result<(), BoxError> {
    for (name, a, b) in PAIRS {
        let box_ = voxels(&[a, b], H, BAND);
        for operation in OPERATIONS {
            for r in [0.75, 3.0] {
                let mut graph = Graph::new(Unit::Millimetre);
                let (x, y) = (a.add(&mut graph)?, b.add(&mut graph)?);
                let root = graph.add(Node::Blend(Blend::new(operation, x, y, r)))?;
                let grid = evaluate(&graph, root, &settings()?)?.grid;
                let label = format!("{name} {operation:?} r {r}");
                let want = |p| {
                    let (da, db) = (a.distance(p), b.distance(p));
                    (blended(operation, da, db, r), hard(operation, da, db))
                };
                let found = check(&grid, &box_, H, BAND, want, &label)?;
                assert!(found.seam > 0, "{label}: no voxel where the blend is not the hard one");
                let background = grid.field().background().to_bits();
                assert_eq!(background, 0.75_f32.to_bits(), "{label}: the band");
            }
        }
    }
    Ok(())
}

/// A blend among a blend's operands: the beams joined by a radius of 3, their union taken
/// out of a cylinder by a radius of 0.75. The inner blend is the widest, so it alone needs
/// the band of 12.
#[test]
fn a_blend_of_a_blend_is_the_join_of_the_joins() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (x, y, c) = (BEAM_X.add(&mut graph)?, BEAM_Y.add(&mut graph)?, DISC_B.add(&mut graph)?);
    let inner = graph.add(Node::Blend(Blend::new(BlendOperation::Union, x, y, 3.0)))?;
    let outer = Blend::new(BlendOperation::Difference, c, inner, 0.75);
    let root = graph.add(Node::Blend(outer))?;
    let s = settings()?;
    let grid = evaluate(&graph, root, &s)?.grid;
    // The inner blend is not an exact-distance primitive, so option (d) (ADR-0035, Q31)
    // redistances it via Hermite-QEF at the widened band (12 voxels) before the outer join.
    let wide = Settings::new(H, 12)?;
    let inner_dist = redistance(&graph, inner, &wide)?.grid;
    let box_ = voxels(&[BEAM_X, BEAM_Y, DISC_B], H, BAND);
    let mut seam = 0_u32;
    for &v in &box_ {
        let p = centre(v, H);
        let d_inner = f64::from(inner_dist.value_at(v)?);
        let d = DISC_B.distance(p);
        let blend = -round(-d, d_inner, 0.75);
        let hard = d.max(-d_inner);
        let wanted = blend.clamp(-BAND, BAND);
        let got = f64::from(grid.value_at(v)?);
        assert!((got - wanted).abs() <= TOLERANCE, "nested {v:?}: {got} instead of {wanted}");
        if blend.abs() < BAND && (blend - hard).abs() > 10.0 * TOLERANCE {
            seam += 1;
        }
    }
    assert!(seam > 0, "nested: no voxel where the blend is not the hard one");
    Ok(())
}

/// Q31 (ADR-0035, ADR-0045): blending a union of two overlapping boxes with a crossing box
/// must match blending the equivalent single box (zero sign disagreements, within `TOLERANCE`
/// on axis-aligned boxes, both on- and off-lattice).
#[test]
fn a_blend_of_a_union_matches_the_single_box() -> Result<(), BoxError> {
    let a_whole = Solid::Block([-3.0, 3.0, -1.1, 1.1, -1.1, 1.1]);
    let a_left = Solid::Block([-3.0, 0.9, -1.1, 1.1, -1.1, 1.1]);
    let a_right = Solid::Block([0.6, 3.0, -1.1, 1.1, -1.1, 1.1]);
    let cross = Solid::Block([-0.5, 0.5, -3.0, 3.0, -0.4, 1.6]);
    let s = settings()?;
    let box_ = voxels(&[a_whole, cross], H, BAND);
    for off_opt in [None, Some([0.0371 * H, 0.0529 * H, 0.0613 * H])] {
        let off = off_opt.unwrap_or([0.0; 3]);
        for r in [0.75, 1.5] {
            for operation in OPERATIONS {
                let mut graph = Graph::new(Unit::Millimetre);
                let l = a_left.add(&mut graph)?;
                let ri = a_right.add(&mut graph)?;
                let mut a = graph.add(Node::Union(Union::new(vec![l, ri])))?;
                let mut b = cross.add(&mut graph)?;
                if let Some(m) = off_opt {
                    a = graph.add(Node::Transform(Transform::new(a).moved(m)))?;
                    b = graph.add(Node::Transform(Transform::new(b).moved(m)))?;
                }
                let root = graph.add(Node::Blend(Blend::new(operation, a, b, r)))?;
                let grid = evaluate(&graph, root, &s)?.grid;
                let want = |p: [f64; 3]| {
                    let q = [p[0] - off[0], p[1] - off[1], p[2] - off[2]];
                    let (da, db) = (a_whole.distance(q), cross.distance(q));
                    (blended(operation, da, db, r), hard(operation, da, db))
                };
                let found = check(&grid, &box_, H, BAND, want, "seam")?;
                assert!(found.seam > 0, "seam {operation:?} r={r}: no blended voxel");
            }
        }
    }
    Ok(())
}

/// A blend placed at a scale of 2 is the blend of its operands scaled, by twice its radius.
#[test]
fn a_scaled_blend_scales_its_radius() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (DISC_A.add(&mut graph)?, DISC_B.add(&mut graph)?);
    let blend = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 0.75)))?;
    let root = graph.add(Node::Transform(Transform::new(blend).scaled(2.0)))?;
    let grid = evaluate(&graph, root, &settings()?)?.grid;
    let scaled = |s: Solid| match s {
        Solid::Disc([cx, cy, r, z0, z1]) => {
            Solid::Disc([2.0 * cx, 2.0 * cy, 2.0 * r, 2.0 * z0, 2.0 * z1])
        }
        Solid::Block(b) => Solid::Block(b.map(|x| 2.0 * x)),
    };
    let (sa, sb) = (scaled(DISC_A), scaled(DISC_B));
    let box_ = voxels(&[sa, sb], H, BAND);
    let want = |p| {
        let (da, db) = (sa.distance(p), sb.distance(p));
        (round(da, db, 1.5), da.min(db))
    };
    let found = check(&grid, &box_, H, BAND, want, "scaled")?;
    assert!(found.seam > 0, "scaled: no voxel where the blend is not the hard one");
    Ok(())
}

/// A blend's sources are its hard Boolean's: the operand with the smaller value, for a
/// union, the first where both are equal.
#[test]
fn a_blend_s_sources_follow_the_nearer_operand() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (DISC_A.add(&mut graph)?, DISC_B.add(&mut graph)?);
    let root = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 3.0)))?;
    let sourced = evaluate_with_sources(&graph, root, &settings()?)?;
    let (mut first, mut second) = (0, 0);
    for v in voxels(&[DISC_A, DISC_B], H, BAND) {
        let source = sourced.source_at(v)?;
        let Source::Shape { node, .. } = source else { continue };
        let p = centre(v, H);
        let (da, db) = (DISC_A.distance(p), DISC_B.distance(p));
        if (da - db).abs() < 1e-3 {
            continue;
        }
        let nearer = if da < db { a } else { b };
        assert_eq!(node, nearer, "{v:?}: the source");
        if da < db {
            first += 1;
        } else {
            second += 1;
        }
    }
    assert!(first > 0 && second > 0, "{first} voxels of the first, {second} of the second");
    Ok(())
}

/// A blend's Hermite data is made (`tests/hermite_blend.rs` checks it), and asking for it
/// leaves the SDF as it is, bit for bit at every voxel (ADR-0035, amended).
#[test]
fn asking_for_a_blend_s_hermite_data_leaves_its_sdf() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (DISC_A.add(&mut graph)?, DISC_B.add(&mut graph)?);
    let root = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 3.0)))?;
    let plain = evaluate(&graph, root, &settings()?)?;
    let asked = evaluate(&graph, root, &settings()?.with_hermite(160)?)?;
    assert!(asked.hermite.is_some(), "no Hermite data");
    for v in voxels(&[DISC_A, DISC_B], H, BAND) {
        let (x, y) = (plain.grid.value_at(v)?, asked.grid.value_at(v)?);
        assert_eq!(x.to_bits(), y.to_bits(), "{v:?}: {y} instead of {x}");
    }
    Ok(())
}

/// A radius whose band passes `u32` is refused as a band not finite; one whose band fits
/// but whose regions pass the budget, by the budget, both before anything is allocated.
#[test]
fn a_radius_too_wide_is_refused_before_anything_is_allocated() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let (a, b) = (DISC_A.add(&mut graph)?, DISC_B.add(&mut graph)?);
    let huge = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 1e300)))?;
    let refused = evaluate(&graph, huge, &settings()?);
    assert!(matches!(refused, Err(EvalError::BandNotFinite)), "{refused:?}");
    let wide = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 1e6)))?;
    let refused = evaluate(&graph, wide, &settings()?);
    assert!(matches!(refused, Err(EvalError::OverBudget { .. })), "{refused:?}");
    Ok(())
}
