//! The slope of faces (`stampo::facets`, `stampo::area_between`, ADR-0056): the facets sum to
//! the surface area; on a sphere they lie on it along its normal, and its area by angle
//! follows the closed form; a frustum drafted 1° reads its whole side at its draft, none of
//! it past 90°; bad arguments and an SDF without Hermite data are refused.

/// What the tests share.
pub mod common;

use stampo::{EvalError, Facet, Settings, Unit, area_between, evaluate, facets, surface_area};
use stampo_param::primitives::{cone, cuboid, sphere};
use stampo_param::{Cylinder, Graph, Node, NodeId, Requirement, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The voxels across the largest dimension.
const ACROSS: f64 = 50.0;
/// Off the lattice by these fractions of a voxel.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
const PI: f64 = std::f64::consts::PI;

/// The facets' areas against `surface_area`, relative: summed in another order, measured
/// 6.2·10⁻¹⁵ on the sphere and 8.2·10⁻¹⁴ on the boss (2026-12-12). Half a quad's area
/// lost, the break, is a quarter of it.
const SUM: f64 = 1e-12;
/// A sphere's facets off it, in voxels, and their normals off its radius, in radians:
/// measured 5.8·10⁻⁸ and 4.5·10⁻⁸, `f32`'s rounding of Hermite data (2026-12-12). The
/// mesh's own normals, the break, err by up to 1.56° (`spikes/q40-slope`).
const ON_SURFACE: f64 = 1e-6;
const ALONG_NORMAL: f64 = 1e-6;
/// The sphere's area by angle against 2π(1 − cos θ), at every 10°, over its area 4π:
/// measured 8.55·10⁻³ (2026-12-12), the quads' areas given to one normal each
/// (`spikes/q40-slope`'s sup, 9.48·10⁻³ over three places).
const BY_ANGLE: f64 = 0.015;
/// The frustum's side read in [88°, 90°) against its area, relative: measured 1.41·10⁻⁴
/// (2026-12-12), the area's own error at 1/50 (`spikes/q40-slope`, 1.42·10⁻⁴).
const SIDE: f64 = 1e-3;

/// The facets of `root` placed off the lattice, at a voxel of 1/50 of `size`, with the
/// surface area and the voxel.
fn measured(g: &mut Graph, root: NodeId, size: f64) -> Result<(Vec<Facet>, f64, f64), BoxError> {
    let h = size / ACROSS;
    let root = g.add(Node::Transform(Transform::new(root).moved(OFF.map(|o| o * h))))?;
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(g, root, &settings)?;
    Ok((facets(&sdf)?, surface_area(&sdf)?, h))
}

/// A sphere of radius 1 about the origin, moved off the lattice.
fn sphere_facets() -> Result<(Vec<Facet>, f64, f64), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let s = sphere(&mut g, 1.0)?;
    measured(&mut g, s, 2.0)
}

fn total(f: &[Facet]) -> f64 {
    f.iter().map(|f| f.area).sum()
}

fn norm(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// The facets' areas sum to the surface area on a curved solid and on a union's seam.
#[test]
fn facets_sum_to_the_surface_area() -> Result<(), BoxError> {
    let (f, area, _) = sphere_facets()?;
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [6.0, 6.0, 2.0])?;
    let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
    let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
    let boss = g.add(Node::Union(Union::new(vec![b, c])))?;
    let (fb, area_b, _) = measured(&mut g, boss, 6.0)?;
    for (name, f, area) in [("sphere", &f, area), ("boss", &fb, area_b)] {
        let rel = (total(f) - area).abs() / area;
        assert!(
            rel <= SUM,
            "{name}: facets sum {} against surface_area {area}, rel {rel:e}",
            total(f)
        );
    }
    Ok(())
}

/// A sphere's facets lie on it, each along its radius.
#[test]
fn sphere_facets_lie_on_it_along_its_normal() -> Result<(), BoxError> {
    let (f, _, h) = sphere_facets()?;
    let c = OFF.map(|o| o * h);
    assert!(f.len() > 1000, "the sphere has {} facets", f.len());
    for x in &f {
        let r = [x.point[0] - c[0], x.point[1] - c[1], x.point[2] - c[2]];
        let off = (norm(r) - 1.0).abs() / h;
        assert!(off <= ON_SURFACE, "facet at {:?} off the sphere by {off:e} voxels", x.point);
        let cos = (x.normal[0] * r[0] + x.normal[1] * r[1] + x.normal[2] * r[2])
            / (norm(x.normal) * norm(r));
        let angle = cos.clamp(-1.0, 1.0).acos();
        assert!(
            angle <= ALONG_NORMAL,
            "facet at {:?}: normal off its radius by {angle:e} rad",
            x.point
        );
    }
    Ok(())
}

/// A sphere's area by angle against a direction not of unit length follows 2π(1 − cos θ),
/// and the whole range holds every facet.
#[test]
fn sphere_area_by_angle_follows_the_closed_form() -> Result<(), BoxError> {
    let (f, _, _) = sphere_facets()?;
    let d = [0.0, 0.0, 2.0];
    for k in 0..=18 {
        let theta = f64::from(k) * 10.0_f64.to_radians();
        let got = area_between(&f, d, 0.0, theta)?;
        let want = 2.0 * PI * (1.0 - theta.cos());
        let off = (got - want).abs() / (4.0 * PI);
        assert!(off <= BY_ANGLE, "within {k}0°: area {got}, want {want}, off {off:e} of the area");
    }
    let all = area_between(&f, d, 0.0, 4.0)?;
    assert!(all.to_bits() == total(&f).to_bits(), "the whole range holds {all}, not {}", total(&f));
    Ok(())
}

/// A frustum drafted 1° from z reads its whole side within [88°, 90°) of z, none of it past
/// 90° short of its bottom, nor short of 88° past its top.
#[test]
fn frustum_reads_its_draft() -> Result<(), BoxError> {
    let alpha = 1.0_f64.to_radians();
    let top = 1.0 - 2.0 * alpha.tan();
    let mut g = Graph::new(Unit::Millimetre);
    let frustum = cone(&mut g, 1.0, top, 2.0)?;
    let (f, _, _) = measured(&mut g, frustum, 2.0)?;
    let side = PI * (1.0 + top) * (2.0 / alpha.cos());
    let z = [0.0, 0.0, 1.0];
    let deg = f64::to_radians;
    let at = area_between(&f, z, deg(88.0), deg(90.0))?;
    let rel = (at - side).abs() / side;
    assert!(rel <= SIDE, "the side read at {at} in [88°, 90°), want {side}, rel {rel:e}");
    let past = area_between(&f, z, deg(90.0), deg(179.0))?;
    assert!(past == 0.0, "{past} of the frustum read in [90°, 179°): an undercut");
    let before = area_between(&f, z, deg(1.0), deg(88.0))?;
    assert!(before == 0.0, "{before} of the frustum read in [1°, 88°)");
    Ok(())
}

/// A direction not finite or of no length, an angle not finite, and an SDF without Hermite
/// data are refused.
#[test]
fn bad_arguments_are_refused() -> Result<(), BoxError> {
    let f = [Facet { point: [0.0; 3], normal: [0.0, 0.0, 1.0], area: 1.0 }];
    let refused = |setting, requirement| EvalError::InvalidSetting { setting, requirement };
    let cases = [
        ([0.0, 0.0, 0.0], 0.0, 1.0, refused("direction", Requirement::Positive)),
        ([f64::NAN, 0.0, 1.0], 0.0, 1.0, refused("direction", Requirement::Finite)),
        ([0.0, f64::INFINITY, 1.0], 0.0, 1.0, refused("direction", Requirement::Finite)),
        ([0.0, 0.0, 1.0], f64::NAN, 1.0, refused("from", Requirement::Finite)),
        ([0.0, 0.0, 1.0], 0.0, f64::INFINITY, refused("to", Requirement::Finite)),
    ];
    for (d, from, to, want) in cases {
        let got = area_between(&f, d, from, to);
        assert!(
            matches!((&got, &want), (Err(a), b) if a.to_string() == b.to_string()),
            "direction {d:?}, [{from}, {to}): got {got:?}, want {want:?}"
        );
    }
    let read = area_between(&f, [0.0, 0.0, 1.0], 0.0, 1.0)?;
    assert!(read.to_bits() == 1.0_f64.to_bits(), "the facet along z read as {read}");
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [1.0, 1.0, 1.0])?;
    let sdf = evaluate(&g, b, &common::settings(0.1)?)?;
    assert!(
        matches!(facets(&sdf), Err(EvalError::NoHermite)),
        "facets of an SDF without Hermite data: {:?}",
        facets(&sdf).map(|f| f.len())
    );
    Ok(())
}

/// The range `[from, to)` holds a facet at its start and not one at its end: three facets
/// along z, across it and against it, of areas 1, 2 and 4, at angles 0, π/2 and π from z
/// exactly, as atan2 of their cross and dot products with z gives them.
#[test]
fn the_range_is_open_at_its_end() -> Result<(), BoxError> {
    use std::f64::consts::FRAC_PI_2;
    // The fixture: |n × z| and n · z are 1 and 0 across z, 0 and −1 against it, exactly.
    assert!(1.0_f64.atan2(0.0).to_bits() == FRAC_PI_2.to_bits(), "across z is not π/2");
    assert!(0.0_f64.atan2(-1.0).to_bits() == PI.to_bits(), "against z is not π by atan2");
    let at = |normal, area| Facet { point: [0.0; 3], normal, area };
    let f = [at([0.0, 0.0, 1.0], 1.0), at([1.0, 0.0, 0.0], 2.0), at([0.0, 0.0, -1.0], 4.0)];
    let d = [0.0, 0.0, 1.0];
    for (from, to, want) in
        [(0.0, 0.0, 0.0_f64), (0.0, FRAC_PI_2, 1.0), (FRAC_PI_2, PI, 2.0), (PI, 4.0, 4.0)]
    {
        let got = area_between(&f, d, from, to)?;
        assert!(got.to_bits() == want.to_bits(), "[{from}, {to}): read {got}, want {want}");
    }
    Ok(())
}
