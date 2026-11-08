//! A curve profile meeting the axis along one run of its spans (ADR-0012, amended
//! 2026-11-09), as `primitives::sphere` makes one, against references worked out apart from
//! the code (TESTING.md T8): a sphere's distance |p| − r, and its outward normal p / |p|.

use std::error::Error;

use brodo::cache::{from_bytes, to_bytes};
use brodo::hermite::{Hermite, HermiteView};
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::Graph;
use stampino_param::primitives::sphere;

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
