//! M5's acceptance (ROADMAP.md §2), against references worked out apart from the code: M1's
//! casing, its graph as M1's acceptance checks it in, measured at a millimetre against arris's
//! mass properties and area over the B-rep `stampo-brep` builds (ADR-0058,
//! `spikes/q41-m1-parts-reference`, `OUTPUT.txt`'s first `reference:` line, 2026-12-17). The
//! reference's own error lies under a tenth of each bound there. The casing is measured on the
//! lattice and moved off it by under a tenth of a voxel along each axis. The impeller's area
//! is `acceptance_m5_impeller`'s, run at the version stage alone. Both parts' closed voids are
//! set against their design, which holds none.

/// What the tests share.
pub mod common;

use stampo::mass::{Matrix3, estimated};
use stampo::{MassProperties, Settings, closed_voids, evaluate, surface_area};
use stampo_param::{Graph, Node, NodeId, Transform};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The voxel the casing is measured at (ADR-0058).
const H: f64 = 1.0;
/// Off the lattice by these fractions of a voxel.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
/// ADR-0047's bounds: the volume's and the inertia's relative errors, the centroid's over
/// the part's size, the area's.
const VOLUME: f64 = 0.005;
const CENTROID: f64 = 0.005;
const INERTIA: f64 = 0.01;
const AREA: f64 = 0.01;

/// The casing's reference: arris's volume, centroid, inertia about it and area, and its
/// size, its largest extent by its tessellation.
const CASING_VOLUME: f64 = 40209.391093157;
const CASING_CENTROID: [f64; 3] = [-3.515401890, -8.838733633, 4.000000000];
const CASING_INERTIA: Matrix3 = [
    [58452231.76620715, 5677526.764362595, 4.538378561846912e-10],
    [5677526.764362595, 52433697.21578207, -1.4551915228366852e-9],
    [4.538378561846912e-10, -1.4551915228366852e-9, 107653020.88793027],
];
const CASING_AREA: f64 = 28970.952652268;
const CASING_SIZE: f64 = 122.650492;

/// M1's part `name`, moved by `by`.
fn part(name: &str, by: [f64; 3]) -> Result<(Graph, NodeId), BoxError> {
    let path = format!("{}/tests/golden/m1_{name}.json", env!("CARGO_MANIFEST_DIR"));
    let (mut g, root) = stampo_param::read(&std::fs::read(path)?)?;
    let root = g.add(Node::Transform(Transform::new(root).moved(by)))?;
    Ok((g, root))
}

/// The errors of `got`, its centroid less `by`, against the casing's reference: the volume's,
/// the centroid's distance and the inertia's Frobenius norm.
fn errors(got: &MassProperties, by: [f64; 3]) -> [f64; 3] {
    let dc =
        (0..3).map(|i| (got.centroid[i] - by[i] - CASING_CENTROID[i]).powi(2)).sum::<f64>().sqrt();
    let di = (0..3)
        .flat_map(|i| (0..3).map(move |j| (i, j)))
        .map(|(i, j)| (got.inertia[i][j] - CASING_INERTIA[i][j]).powi(2))
        .sum::<f64>()
        .sqrt();
    [(got.volume - CASING_VOLUME).abs(), dc, di]
}

/// The casing at a millimetre holds ADR-0047's bounds against arris, on the lattice and off
/// it, each estimate at least its error: the spike measured its volume off by 2.55·10⁻³ of it
/// at the most, its area by 2.69·10⁻³.
#[test]
fn m1_s_casing_holds_its_bounds_at_a_millimetre_against_arris() -> Result<(), BoxError> {
    let inertia = CASING_INERTIA.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    for (place, off) in [("on the lattice", [0.0; 3]), ("off it", OFF)] {
        let by = off.map(|o| o * H);
        let (g, root) = part("volute", by)?;
        let e = estimated(&g, root, &common::settings(H)?)?;
        let [dv, dc, di] = errors(&e.properties, by);
        assert!(dv / CASING_VOLUME <= VOLUME, "{place}: volume off by {:e}", dv / CASING_VOLUME);
        assert!(dc / CASING_SIZE <= CENTROID, "{place}: centroid off by {:e}", dc / CASING_SIZE);
        assert!(di / inertia <= INERTIA, "{place}: inertia off by {:e}", di / inertia);
        assert!(
            e.volume >= dv && e.centroid >= dc && e.inertia >= di,
            "{place}: estimate {e:?} under the errors {dv:e} {dc:e} {di:e}"
        );
        let settings = common::settings(H)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let a = (surface_area(&evaluate(&g, root, &settings)?)? - CASING_AREA).abs() / CASING_AREA;
        assert!(a <= AREA, "{place}: area off by {a:e}");
    }
    Ok(())
}

/// Neither part holds a closed void at a millimetre, on the lattice or off it, as designed:
/// the casing's passage opens at its ends and through its slot, and the impeller is solid.
#[test]
fn m1_s_parts_hold_no_closed_void_as_designed() -> Result<(), BoxError> {
    for name in ["volute", "radial_impeller"] {
        for (place, off) in [("on the lattice", [0.0; 3]), ("off it", OFF)] {
            let (g, root) = part(name, off.map(|o| o * H))?;
            let voids = closed_voids(&evaluate(&g, root, &common::settings(H)?)?)?;
            assert!(voids.is_empty(), "{name} {place}: a void, {:?}", voids.first());
        }
    }
    Ok(())
}
