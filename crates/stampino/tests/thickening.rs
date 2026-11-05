//! Thickenings (ARCHITECTURE.md §4.1, ADR-0028) against fields worked out another way
//! (TESTING.md T8), at every voxel of a box holding the shape, background and tiles
//! included, so that a region classified wrongly fails too.
//!
//! Both surfaces span lines on discs' maps at z = 0 and z = 3, ρ from 1.5 to 6, so
//! ρ = 1.5·e^{m′}, the line from m′ = 0 to L = ln 4, t = m′/L:
//!
//! - θ = 0 on both, thickened by 1 throughout: a rectangle, x from 1.5 to 6 and z from 0 to
//!   3 at y = 0, grown by a ball of 0.5, whose field is the distance to the rectangle less
//!   0.5;
//! - θ = 0.7·m′ on both, thickened from 0.4 to 1.2 along t: a spiral swept along z, whose
//!   field is d − τ(t*)/2, d and t* found on the spiral's closed form by samples and
//!   golden-section search, z clamped to [0, 3]. Spike S measured its field changing at most
//!   1.058 times as fast as the distance; it declares 1.3;
//! - θ = 6·m′ on both, winding past a full turn, thickened from 0.05 to 4 along t, the same
//!   field, at a voxel of 0.25: its regions need a Lipschitz constant above 1.

use std::error::Error;

use brodo::grid::Grid;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    Curve, Graph, GraphError, Law, MeridionalMap, Node, NodeId, OnMap, Requirement, Ruled,
    Thickening,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
const BAND: f64 = 3.0 * H;
/// A value's error: f32's rounding at the band's largest value, and the searches'.
const TOLERANCE: f32 = 2e-6;
const LENGTH: f64 = 1.386_294_361_119_890_6; // ln 4

/// The thickening of the surface between the line θ = k·m′ on the discs at z = 0 and 3.
fn blade(k: f64, law: Law, lipschitz: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(law))?;
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, lipschitz)))?;
    Ok((graph, root))
}

fn grid(graph: &Graph, root: NodeId) -> Result<Grid<f32>, BoxError> {
    Ok(evaluate(graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?.grid)
}

fn check(grid: &Grid<f32>, reference: impl Fn([f64; 3]) -> f64) -> Result<usize, BoxError> {
    let mut near = 0;
    // The field is within the band only within 1.5 + 1.5 of the meridians' hull, ρ ≤ 6 and
    // z in [0, 3], for the thickest plate: at voxels −18 to 17 in x and y, −6 to 11 in z,
    // which the box holds.
    for z in -6..12 {
        for y in -18..18 {
            for x in -18..18 {
                let v = [x, y, z];
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the reference, rounded to f32"
                )]
                let want = reference(v.map(|i| (f64::from(i) + 0.5) * H)).clamp(-BAND, BAND) as f32;
                let got = grid.value_at(v)?;
                assert!((got - want).abs() <= TOLERANCE, "{v:?}: {got} instead of {want}");
                if f64::from(want).abs() < BAND {
                    near += 1;
                }
            }
        }
    }
    Ok(near)
}

/// Thin, and thick enough that the band reaches a leaf past the meridians' hull and the
/// band's width: 1.5 + 1.5 past x = 6 is voxel 17, in the leaf from 16.
#[test]
fn a_plate_thickened_evenly_is_a_rectangle_grown_by_a_ball() -> Result<(), BoxError> {
    for thickness in [1.0, 3.0] {
        let (graph, root) = blade(0.0, Law::constant(thickness), 1.0)?;
        let near = check(&grid(&graph, root)?, |[x, y, z]| {
            let q = [x.clamp(1.5, 6.0), 0.0, z.clamp(0.0, 3.0)];
            ((x - q[0]).powi(2) + (y - q[1]).powi(2) + (z - q[2]).powi(2)).sqrt() - 0.5 * thickness
        })?;
        assert!(near > 1000, "{near} voxels within the band");
    }
    Ok(())
}

/// The distance in the plane from (x, y) to the spiral ρ = 1.5·e^{m}, θ = k·m, m in
/// [0, L], and the t = m/L of its nearest point.
fn spiral(x: f64, y: f64, k: f64) -> (f64, f64) {
    let squared = |m: f64| {
        let (s, c) = (k * m).sin_cos();
        let rho = 1.5 * m.exp();
        (x - rho * c).powi(2) + (y - rho * s).powi(2)
    };
    let n = 100_u32;
    let step = LENGTH / f64::from(n);
    let mut best = (0.0, f64::INFINITY);
    for i in 0..=n {
        let m = step * f64::from(i);
        let e = squared(m);
        if e < best.1 {
            best = (m, e);
        }
    }
    let (mut a, mut b) = ((best.0 - step).max(0.0), (best.0 + step).min(LENGTH));
    for _ in 0..200 {
        let (c, d) = (b - 0.618_033_988_749_895 * (b - a), a + 0.618_033_988_749_895 * (b - a));
        if squared(c) <= squared(d) {
            b = d;
        } else {
            a = c;
        }
    }
    let m = 0.5 * (a + b);
    let (m, e) = if squared(m) < best.1 { (m, squared(m)) } else { best };
    (e.sqrt(), m / LENGTH)
}

/// A law, the Lipschitz constant declared, and the law worked out by hand.
type Case = (Law, f64, fn(f64) -> f64);

/// Linearly, and with a thin leading edge, τ = 0.2 + 3.2·t(1 − t) by the quadratic's
/// Bernstein form, whose field spike S measured changing up to 1.568 times as fast as the
/// distance; it declares 1.7.
#[test]
fn a_spiral_blade_thickened_along_its_chord_is_its_field() -> Result<(), BoxError> {
    let quadratic =
        Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.2, 1.8, 0.2], vec![1.0; 3]);
    let laws: [Case; 2] = [
        (Law::linear(0.4, 1.2), 1.3, |t| 0.4 + 0.8 * t),
        (quadratic, 1.7, |t| 0.2 + 3.2 * t * (1.0 - t)),
    ];
    for (law, lipschitz, tau) in laws {
        let (graph, root) = blade(0.7, law, lipschitz)?;
        let near = check(&grid(&graph, root)?, |[x, y, z]| {
            let (d, t) = spiral(x, y, 0.7);
            d.hypot(z - z.clamp(0.0, 3.0)) - 0.5 * tau(t)
        })?;
        assert!(near > 1000, "{near} voxels within the band");
    }
    Ok(())
}

#[test]
fn a_thickening_declares_a_lipschitz_constant_of_one_or_more() -> Result<(), BoxError> {
    for (lipschitz, requirement) in
        [(0.9, Requirement::AtLeastOne), (f64::NAN, Requirement::Finite)]
    {
        let refused = blade(0.0, Law::constant(1.0), lipschitz);
        let found = refused.err().and_then(|e| e.downcast::<GraphError>().ok()).map(|e| *e);
        assert!(
            matches!(
                found,
                Some(GraphError::InvalidParameter { parameter: "lipschitz", requirement: r, .. }) if r == requirement
            ),
            "{lipschitz}: {found:?}"
        );
    }
    Ok(())
}

/// A blade winding past a full turn, θ = 6·m′, thickened from 0.05 to 4 along t, at a
/// voxel of 0.25 and the default band: `spikes/lipschitz` measured its regions needing a
/// Lipschitz constant of 1.489, 40 voxels wrong at 1 (ADR-0028). It declares 1.6, so a
/// region's reach left unscaled misclassifies.
#[test]
fn a_blade_needing_a_lipschitz_constant_above_one_is_its_field() -> Result<(), BoxError> {
    let h = 0.25;
    let band = f64::from(Settings::DEFAULT_BAND) * h;
    let (graph, root) = blade(6.0, Law::linear(0.05, 4.0), 1.6)?;
    let settings = Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre)?;
    let grid = evaluate(&graph, root, &settings)?.grid;
    let (mut near, mut wrong) = (0_usize, Vec::new());
    // Within the band only within 2 + 0.75 of ρ ≤ 6 and z in [0, 3]: voxels −35 to 34 in x
    // and y, −11 to 22 in z, which the box, whole regions, holds.
    for z in -16..32 {
        for y in -40..40 {
            for x in -40..40 {
                let v = [x, y, z];
                let [px, py, pz] = v.map(|i| (f64::from(i) + 0.5) * h);
                let (d, t) = spiral(px, py, 6.0);
                let field = d.hypot(pz - pz.clamp(0.0, 3.0)) - 0.5 * (0.05 + 3.95 * t);
                #[expect(
                    clippy::cast_possible_truncation,
                    reason = "the reference, rounded to f32"
                )]
                let want = field.clamp(-band, band) as f32;
                let got = grid.value_at(v)?;
                if (got - want).abs() > TOLERANCE {
                    wrong.push((v, got, want));
                }
                if f64::from(want).abs() < band {
                    near += 1;
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} voxels wrong, the first {:?}", wrong.len(), wrong.first());
    assert!(near > 1000, "{near} voxels within the band");
    Ok(())
}
