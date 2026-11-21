//! A curve profile meeting the axis along one run of its spans (ADR-0012, amended
//! 2026-11-09 and 2026-11-12), as `primitives::sphere` makes one and a cylinder's polyline,
//! against references worked out apart from the code (TESTING.md T8): a sphere's distance
//! |p| − r and its outward normal p / |p|, a cylinder's distance and its faces' normals.

use std::error::Error;

use brodo::cache::{from_bytes, to_bytes};
use brodo::hermite::{Hermite, HermiteView};
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::primitives::sphere;
use stampino_param::{Curve, Graph, Node, NodeId, Profile, Revolution};

type BoxError = Box<dyn Error + Send + Sync>;

const R: f64 = 5.0;
const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;

/// Every voxel from (−14, −14, −14) to (14, 14, 14), the sphere and its band, is |p| − 5
/// within 2 × 10⁻⁶ (tests/primitives.rs's). The nearest wrong field, the distance taken to
/// the whole curve, its run along the axis a surface, is off by up to 4.2 inside within a
/// voxel of the axis (spikes/q17-pole, S-a), and by 0.35 at the voxels nearest it here, the
/// distance from their centres to the axis: far past the bound.
#[test]
fn a_sphere_is_its_distance() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let root = sphere(&mut graph, R)?;
    let grid =
        evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?.grid;
    let (mut inside, mut by_the_axis) = (0, 0);
    for z in -14..14 {
        for y in -14..14 {
            for x in -14..14 {
                let v = [x, y, z];
                let p = v.map(|i| (f64::from(i) + 0.5) * H);
                let exact = p.iter().map(|c| c * c).sum::<f64>().sqrt() - R;
                #[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
                let want = exact.clamp(-BAND, BAND) as f32;
                let got = grid.value_at(v)?;
                assert!((got - want).abs() <= 2e-6, "{v:?}: {got} instead of {want}");
                inside += usize::from(want < 0.0);
                by_the_axis +=
                    usize::from(want < 0.0 && x.abs() <= 1 && y.abs() <= 1 && -want >= 0.35);
            }
        }
    }
    assert!(inside > 2000, "{inside} voxels inside");
    // Voxels inside by the axis deeper than 0.35, where the nearest wrong field differs.
    assert!(by_the_axis > 10, "{by_the_axis} voxels inside by the axis");
    Ok(())
}

/// Every crossing of the sphere's Hermite data, which brodo's reader takes, lies on the
/// sphere, and its normal is p / |p| within 10⁻⁶ in each component, its f32's rounding and
/// the crossing's place's (tests/hermite.rs's), the poles among them: the z edges on the
/// axis cross at (0, 0, ±5). The nearest wrong normal there, taken from the whole curve's
/// nearest point, the corner where the half circle meets the axis's run, is 45° off, 0.29
/// off in a component.
#[test]
fn a_sphere_s_hermite_data_has_its_normals() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let root = sphere(&mut graph, R)?;
    let settings = Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&graph, root, &settings)?;
    let meta = sdf.hermite_meta();
    let set: Hermite = sdf.hermite.ok_or("no Hermite data")?;
    HermiteView::find(&from_bytes(&to_bytes(&set.entries("set", &meta)?)?)?, "set")?;
    let t = set.topology();
    let (mut count, mut poles) = (0, 0);
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, i) else { continue };
                let mut p = v.map(|k| f64::from(k) * H);
                p[axis] += f64::from(c.fraction) * H;
                let r = p.iter().map(|x| x * x).sum::<f64>().sqrt();
                assert!((r - R).abs() < 1e-5, "{v:?} {axis}: at {p:?}, {r} from the centre");
                let normal = c.normal.map(f64::from);
                let off = normal.iter().zip(p).map(|(n, x)| (n - x / r).abs()).fold(0.0, f64::max);
                assert!(off <= 1e-6, "{v:?} {axis}: normal {normal:?} at {p:?}, {off} off");
                count += 1;
                poles += usize::from(v[0] == 0 && v[1] == 0 && axis == 2);
            }
        }
    }
    assert!(count > 1000, "{count} crossings");
    assert_eq!(poles, 2, "the axis's z edges cross at the two poles");
    Ok(())
}

/// A cylinder of radius 1.5 from z = −5 to 5 as a polyline meeting the axis along two spans,
/// (0, 5) to (0, 0) to (0, −5): its seam a pole, or the knot (0, 0) between the two. Its
/// knots are shifted by `shift`, which the graph takes and the shape does not depend on.
fn cylinder(seam_on_the_axis: bool, shift: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut points = vec![[0.0, -5.0], [THIN, -5.0], [THIN, 5.0], [0.0, 5.0], [0.0, 0.0]];
    if seam_on_the_axis {
        points.rotate_left(4);
    }
    points.push(points[0]);
    let polyline = Curve::polyline(points);
    let knots = polyline.knots().iter().map(|k| k + shift).collect();
    let curve = Curve::new(1, knots, polyline.points().to_vec(), polyline.weights().to_vec());
    let mut graph = Graph::new();
    let curve = graph.add(Node::Curve(curve))?;
    let root = graph.add(Node::Revolution(Revolution::of(Profile::Curve(curve))))?;
    Ok((graph, root))
}

/// The cylinder's radius.
const THIN: f64 = 1.5;

/// The cylinder's signed distance at `p`.
fn cylinder_distance(p: [f64; 3]) -> f64 {
    let (dr, dz) = (p[0].hypot(p[1]) - THIN, p[2].abs() - 5.0);
    dr.max(0.0).hypot(dz.max(0.0)) + dr.max(dz).min(0.0)
}

/// The search's tolerance in the parameter (`curve::Search::DEFAULT`).
const TOLERANCE: f64 = 1e-10;

/// A shift of the knots whose ulp lies between half the search's tolerance and the whole,
/// where the search's last bracket, its tolerance absolute, was an ulp wide and its middle
/// rounded onto a knot (2026-11-12); its tolerance takes two ulps there since (2026-11-22).
fn lands_on_knots(shift: f64) -> bool {
    let ulp = f64::from_bits(shift.to_bits() + 1) - shift;
    ulp <= TOLERANCE && 2.0 * ulp > TOLERANCE
}

/// The knot between the cylinder's two spans on the axis, the seam among them, is left out
/// of the nearest point as the spans are (ADR-0012, amended 2026-11-12): every voxel from
/// (−7, −7, −7) to (7, 7, 7) is the cylinder's distance within 2 × 10⁻⁶ (5.7 × 10⁻⁸
/// measured). With the knots shifted by 3 × 10⁵ the search landed on the knot (0, 0); taken
/// for a point of the surface, 16 voxels by it were off by up to 0.71 (2026-11-12). Since the
/// tolerance takes two ulps where wider it lands on no knot at any shift measured, so the
/// rule's break fails no test (ADR-0012, amended 2026-11-22); the voxels are held still.
#[test]
fn a_knot_between_spans_on_the_axis_is_no_nearest_point() -> Result<(), BoxError> {
    let shift = 3e5;
    assert!(lands_on_knots(shift), "{shift}'s ulp is where the search had landed on knots");
    for seam_on_the_axis in [false, true] {
        let (graph, root) = cylinder(seam_on_the_axis, shift)?;
        let grid =
            evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?
                .grid;
        let mut by_the_knot = 0;
        for z in -14..14 {
            for y in -14..14 {
                for x in -14..14 {
                    let v = [x, y, z];
                    let p = v.map(|i| (f64::from(i) + 0.5) * H);
                    let exact = cylinder_distance(p);
                    #[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
                    let want = exact.clamp(-BAND, BAND) as f32;
                    let got = grid.value_at(v)?;
                    assert!(
                        (got - want).abs() <= 2e-6,
                        "seam on the axis {seam_on_the_axis}, {v:?}: {got} instead of {want}"
                    );
                    // Voxels in the band nearer the knot than the surface, where a field
                    // taking the knot differs.
                    let to_knot = p[0].hypot(p[1]).hypot(p[2]);
                    by_the_knot += usize::from(-exact <= BAND && to_knot < -exact - 0.1);
                }
            }
        }
        assert!(by_the_knot >= 10, "{by_the_knot} voxels nearer the knot than the surface");
    }
    Ok(())
}

/// Knots far from zero, an ulp of the parameter wider than the search's tolerance, are
/// searched within two ulps (ADR-0012, amended 2026-11-22): shifted by 6 × 10⁵, 10⁶ and 10⁷,
/// whose ulps pass 10⁻¹⁰, the cylinder each way is its distance within 2 × 10⁻⁶ at every
/// voxel from −14 to 14, and its crossings lie on it, their normals the faces' within 10⁻⁶
/// off its rims; with the tolerance absolute each was refused, `NotConverged` (spikes/q20).
#[test]
fn knots_far_from_zero_are_searched_within_two_ulps() -> Result<(), BoxError> {
    for shift in [6e5_f64, 1e6, 1e7] {
        let ulp = f64::from_bits(shift.to_bits() + 1) - shift;
        assert!(ulp > TOLERANCE, "{shift}'s ulp {ulp} within the tolerance");
        for seam_on_the_axis in [false, true] {
            let label = format!("shift {shift}, seam on the axis {seam_on_the_axis}");
            let (graph, root) = cylinder(seam_on_the_axis, shift)?;
            let settings = Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?
                .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
            let sdf = evaluate(&graph, root, &settings);
            let sdf = sdf.map_err(|e| format!("{label}: {e:?}"))?;
            for z in -14..14 {
                for y in -14..14 {
                    for x in -14..14 {
                        let v = [x, y, z];
                        let p = v.map(|i| (f64::from(i) + 0.5) * H);
                        #[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
                        let want = cylinder_distance(p).clamp(-BAND, BAND) as f32;
                        let got = sdf.grid.value_at(v)?;
                        assert!((got - want).abs() <= 2e-6, "{label}, {v:?}: {got}, not {want}");
                    }
                }
            }
            let count = crossings_on_the_cylinder(&sdf.hermite.ok_or("no Hermite data")?, &label)?;
            assert!(count > 400, "{label}: {count} crossings");
        }
    }
    Ok(())
}

/// The crossings of the cylinder's Hermite data, each asserted on it, and off its rims its
/// normal the face's within 10⁻⁶: how many were held to a normal.
fn crossings_on_the_cylinder(set: &Hermite, label: &str) -> Result<usize, BoxError> {
    let t = set.topology();
    let mut count = 0;
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, i) else { continue };
                let mut p = v.map(|k| f64::from(k) * H);
                p[axis] += f64::from(c.fraction) * H;
                let off = cylinder_distance(p).abs();
                assert!(off < 1e-5, "{label}, {v:?} {axis}: {off} off the cylinder");
                let rho = p[0].hypot(p[1]);
                let (side, cap) = ((rho - THIN).abs() < 1e-3, (p[2].abs() - 5.0).abs() < 1e-3);
                let want = match (side, cap) {
                    (true, false) => [p[0] / rho, p[1] / rho, 0.0],
                    (false, true) => [0.0, 0.0, p[2].signum()],
                    _ => continue,
                };
                let normal = c.normal.map(f64::from);
                let off = normal.iter().zip(want).map(|(n, w)| (n - w).abs()).fold(0.0, f64::max);
                assert!(off <= 1e-6, "{label}, {v:?} {axis}: normal {off} off");
                count += 1;
            }
        }
    }
    Ok(count)
}

/// A lattice point on the axis within the cylinder is inside (ADR-0012, amended
/// 2026-11-12): with the knots shifted by 2.5 × 10⁵ the search finds such a point on the
/// curve exactly, at a distance of zero, which had no sign and was taken for outside,
/// failing the Hermite data with `NoNormal` (2026-11-12). Every crossing lies on the
/// cylinder, and off its rims its normal is the face's within 10⁻⁶ (3.4 × 10⁻⁸ measured).
#[test]
fn a_point_on_the_axis_within_the_run_is_inside() -> Result<(), BoxError> {
    let shift = 2.5e5;
    for seam_on_the_axis in [false, true] {
        let (graph, root) = cylinder(seam_on_the_axis, shift)?;
        let settings = Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?
            .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let set: Hermite = evaluate(&graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
        let t = set.topology();
        let (mut count, mut on_the_axis) = (0, 0);
        for n in t.leaf_numbers() {
            for (axis, a) in Axis::ALL.into_iter().enumerate() {
                for (i, v) in t.leaf_voxels(n)?.enumerate() {
                    let Some(c) = set.crossings().get(n, a, i) else { continue };
                    let mut p = v.map(|k| f64::from(k) * H);
                    p[axis] += f64::from(c.fraction) * H;
                    let label = format!("seam on the axis {seam_on_the_axis}, {v:?} {axis}");
                    let off = cylinder_distance(p).abs();
                    assert!(off < 1e-5, "{label}: at {p:?}, {off} off the cylinder");
                    let rho = p[0].hypot(p[1]);
                    let (side, cap) = ((rho - THIN).abs() < 1e-3, (p[2].abs() - 5.0).abs() < 1e-3);
                    let want = match (side, cap) {
                        (true, false) => [p[0] / rho, p[1] / rho, 0.0],
                        (false, true) => [0.0, 0.0, p[2].signum()],
                        _ => continue,
                    };
                    let normal = c.normal.map(f64::from);
                    let off =
                        normal.iter().zip(want).map(|(n, w)| (n - w).abs()).fold(0.0, f64::max);
                    assert!(off <= 1e-6, "{label}: normal {normal:?} at {p:?}, {off} off");
                    count += 1;
                    on_the_axis += usize::from(v[0] == 0 && v[1] == 0);
                }
            }
        }
        assert!(count > 400, "{count} crossings");
        // The z edges on the axis cross the caps.
        assert!(on_the_axis >= 2, "{on_the_axis} crossings on the axis");
    }
    Ok(())
}
