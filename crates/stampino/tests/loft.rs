//! Lofts (ARCHITECTURE.md §4.1, ADR-0052) against fields and signs worked out another way
//! (TESTING.md T8):
//!
//! - two equal sections are their sweep: a circle along a quarter circle, a square along a
//!   helix, and a square at the start and the same square as a polyline curve at the end;
//!   a square lofted to one twice its size is its sweep scaled linearly from 1 to 2;
//! - squares of half-sides 1 and 2, 1, 2 and 1 with the middle one a tenth of the way, and
//!   1, 4.5 and 1 with the middle one halfway, along a straight path whose parameter runs
//!   from 0 to 4: inside where the point lies within the square whose half-side is the
//!   sections' linear blend at its fraction;
//! - a circle lofted to a diamond on the circle's knots, its weights 1: inside where the
//!   point lies within the conic the homogeneous blend makes, by its shoulder in closed form;
//! - a circle lofted from radius 1 to 10, needing a Lipschitz constant above 1;
//! - its faces' names, `loft<id>:side <k>`, `start` and `end`.
//!
//! A loft is refused with fewer than two sections, fractions not rising from 0 to 1,
//! sections not corresponding, a closed path or an open section, and its evaluation where a
//! section turns the other way (ADR-0052).

/// What the tests share.
pub mod common;

use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use brodo::grid::Grid;
use stampino::{EvalError, Settings, Unit, evaluate, faces_at};
use stampino_param::{
    Curve, Curve3d, Graph, GraphError, Law, Loft, Node, NodeId, Profile, Requirement, Section,
    Sweep,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn grid(graph: &Graph, root: NodeId, h: f64) -> Result<Grid<f32>, BoxError> {
    Ok(evaluate(graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid)
}

/// The square of half-side `s` about the origin, anticlockwise.
fn square(s: f64) -> Vec<[f64; 2]> {
    vec![[-s, -s], [s, -s], [s, s], [-s, s]]
}

/// A quarter circle of radius `r` about z at height 0, from (r, 0, 0) to (0, r, 0).
fn quarter(r: f64) -> Curve3d {
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[r, 0.0, 0.0], [r, r, 0.0], [0.0, r, 0.0]],
        vec![1.0, FRAC_1_SQRT_2, 1.0],
    )
}

/// One turn of the helix of radius 5 rising 6, through 33 points by `Curve3d::through`.
fn helix() -> Result<Curve3d, BoxError> {
    let turn: Vec<[f64; 3]> = (0..=32)
        .map(|k| {
            let t = f64::from(k) / 32.0;
            [5.0 * (TAU * t).cos(), 5.0 * (TAU * t).sin(), 6.0 * t]
        })
        .collect();
    Ok(Curve3d::through(&turn)?)
}

/// The straight path from z = 0.3 to 4.3, its parameter running from 0 to 4, so that a
/// section is placed at the parameter's fraction of the way and not at the parameter.
fn straight(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let line = Curve3d::new(
        1,
        vec![0.0, 0.0, 4.0, 4.0],
        vec![[0.0, 0.0, 0.3], [0.0, 0.0, 4.3]],
        vec![1.0; 2],
    );
    Ok(graph.add(Node::Curve3d(line))?)
}

/// Asserts `got` equals `want` within 2·10⁻⁶ at every voxel of the box, and returns how
/// many lie within the band.
fn same(got: &Grid<f32>, want: &Grid<f32>, lo: [i32; 3], hi: [i32; 3]) -> Result<usize, BoxError> {
    let mut near = 0;
    for z in lo[2]..hi[2] {
        for y in lo[1]..hi[1] {
            for x in lo[0]..hi[0] {
                let v = [x, y, z];
                let (g, w) = (got.value_at(v)?, want.value_at(v)?);
                assert!((g - w).abs() <= 2e-6, "{v:?}: {g} instead of {w}");
                near += usize::from(w.abs() < 3.0);
            }
        }
    }
    Ok(near)
}

/// Two equal sections blend to themselves all along, so that a loft of them is the sweep of
/// either: a circle along a quarter circle, a square along a helix, and a polygon with the
/// same square as a polyline curve, read as a curve of degree 1. A square of half-side 0.8
/// lofted to one of 1.6 blends at t to the square scaled by 1 + t, so that it is the sweep
/// scaled by the law 1 + t, its field and its end faces alike.
#[test]
fn a_loft_of_one_profile_scaled_is_its_sweep() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let circle = graph.add(Node::Curve(Curve::circle([0.3, -0.2], 2.1)))?;
    let arc = graph.add(Node::Curve3d(quarter(10.0)))?;
    let spiral = graph.add(Node::Curve3d(helix()?))?;
    let mut closed = square(0.8);
    closed.push([-0.8, -0.8]);
    let polyline = graph.add(Node::Curve(Curve::polyline(closed)))?;
    let polygon = |s: f64| Profile::Polygon(square(s));
    let growing = graph.add(Node::Law(Law::linear(1.0, 2.0)))?;
    let cases = [
        (arc, Profile::Curve(circle), Profile::Curve(circle), None, [-6, -6, -6], [16, 16, 6]),
        (spiral, polygon(0.8), polygon(0.8), None, [-9, -9, -3], [9, 9, 10]),
        (spiral, polygon(0.8), Profile::Curve(polyline), None, [-9, -9, -3], [9, 9, 10]),
        (spiral, polygon(0.8), polygon(1.6), Some(growing), [-9, -9, -3], [9, 9, 10]),
    ];
    for (path, first, last, scale, lo, hi) in cases {
        let mut sweep = Sweep::new(first.clone(), path, 2.0);
        if let Some(law) = scale {
            sweep = sweep.scaled(law);
        }
        let swept = graph.add(Node::Sweep(sweep))?;
        let sections = vec![Section::new(0.0, first), Section::new(1.0, last)];
        let lofted = graph.add(Node::Loft(Loft::new(path, sections, 2.0)))?;
        let near = same(&grid(&graph, lofted, 1.0)?, &grid(&graph, swept, 1.0)?, lo, hi)?;
        assert!(near > 500, "loft {lofted}: {near} voxels within the band");
    }
    Ok(())
}

/// Counts the voxel centres of a straight loft's box, between its ends and off its
/// surface by more than 10⁻⁹, that are inside where `half` at their fraction t says they
/// are, asserting each: inside where max(|x|, |y|) is below it.
fn squares_signed(
    got: &Grid<f32>,
    h: f64,
    half: impl Fn(f64) -> f64,
) -> Result<[usize; 2], BoxError> {
    let (mut inside, mut outside) = (0, 0);
    for z in 0..20 {
        for y in -20..20 {
            for x in -20..20 {
                let [px, py, pz] = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                let t = (pz - 0.3) / 4.0;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                let margin = half(t) - px.abs().max(py.abs());
                if margin.abs() <= 1e-9 {
                    continue;
                }
                let value = got.value_at([x, y, z])?;
                assert_eq!(value < 0.0, margin > 0.0, "{:?}: {value}", [px, py, pz]);
                if margin > 0.0 { inside += 1 } else { outside += 1 }
            }
        }
    }
    Ok([inside, outside])
}

/// Squares of half-sides 1 and 2 make a frustum, the half-side 1 + t at the fraction t; 1,
/// 2 and 1 with the middle a tenth of the way, Q34's F4, rise to 2 at t = 0.1 and fall back
/// linearly; 1, 4.5 and 1 rise to 4.5 halfway, past the box's tiles that the end sections
/// alone would grow it to, so that such a box would leave the middle out. At a voxel of
/// 0.25, the squares' sides off its lattice.
#[test]
fn sections_blend_linearly_between_neighbours_at_their_fractions() -> Result<(), BoxError> {
    let h = 0.25;
    let mut graph = Graph::new(Unit::Millimetre);
    let path = straight(&mut graph)?;
    let section = |at: f64, s: f64| Section::new(at, Profile::Polygon(square(s)));
    let frustum = Loft::new(path, vec![section(0.0, 1.03), section(1.0, 2.03)], 1.5);
    let frustum = graph.add(Node::Loft(frustum))?;
    let [inside, outside] = squares_signed(&grid(&graph, frustum, h)?, h, |t| 1.03 + t)?;
    assert!(inside > 1000 && outside > 1000, "frustum: {inside} inside, {outside} outside");
    let sections = vec![section(0.0, 1.03), section(0.1, 2.03), section(1.0, 1.03)];
    let uneven = graph.add(Node::Loft(Loft::new(path, sections, 2.5)))?;
    let half = |t: f64| if t <= 0.1 { 1.03 + 10.0 * t } else { 2.03 - (t - 0.1) / 0.9 };
    let [inside, outside] = squares_signed(&grid(&graph, uneven, h)?, h, half)?;
    assert!(inside > 1000 && outside > 1000, "uneven: {inside} inside, {outside} outside");
    let sections = vec![section(0.0, 1.03), section(0.5, 4.53), section(1.0, 1.03)];
    let bulge = graph.add(Node::Loft(Loft::new(path, sections, 2.5)))?;
    let half = |t: f64| 1.03 + 3.5 * (1.0 - (2.0 * t - 1.0).abs());
    let [inside, outside] = squares_signed(&grid(&graph, bulge, h)?, h, half)?;
    assert!(inside > 1000 && outside > 1000, "bulge: {inside} inside, {outside} outside");
    Ok(())
}

/// The diamond of radius `r` on the knots of `Curve::circle`, its middle control points at
/// the midpoints of its sides, so straight, its weights 1.
fn diamond(r: f64) -> Curve {
    let circle = Curve::circle([0.0, 0.0], r);
    let points = circle
        .points()
        .iter()
        .enumerate()
        .map(|(k, [x, y])| if k % 2 == 1 { [x / 2.0, y / 2.0] } else { [*x, *y] })
        .collect();
    Curve::new(2, circle.knots().to_vec(), points, vec![1.0; 9])
}

/// A circle of radius 2.03 lofted to the diamond of the same radius along the straight
/// path: at the fraction t each quarter is the conic from (r, 0) to (0, r) whose middle
/// control point is the homogeneous blend of the circle's, (r, r) of weight √2/2, and the
/// diamond's, (r/2, r/2) of weight 1: of weight W = (1 − t)·√2/2 + t, at (k, k) with
/// k·W = (1 − t)·r·√2/2 + t·r/2. Its shoulder, at its middle parameter, lies on the
/// diagonal at (r + 2Wk)/(2 + 2W) along each axis. A voxel centre on the diagonal, off the
/// shoulder by more than 10⁻⁹, is inside where it lies within it; blending the points and
/// the weights apart puts the shoulder elsewhere.
#[test]
fn a_circle_lofted_to_a_diamond_blends_homogeneous_control_points() -> Result<(), BoxError> {
    let (h, r) = (0.125, 2.03);
    let mut graph = Graph::new(Unit::Millimetre);
    let path = straight(&mut graph)?;
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], r)))?;
    let diamond = graph.add(Node::Curve(diamond(r)))?;
    let sections =
        vec![Section::new(0.0, Profile::Curve(circle)), Section::new(1.0, Profile::Curve(diamond))];
    let root = graph.add(Node::Loft(Loft::new(path, sections, 1.5)))?;
    let got = grid(&graph, root, h)?;
    let (mut inside, mut outside) = (0, 0);
    for z in 0..40 {
        let t = ((f64::from(z) + 0.5) * h - 0.3) / 4.0;
        if !(0.0..=1.0).contains(&t) {
            continue;
        }
        let w = (1.0 - t) * FRAC_1_SQRT_2 + t;
        let k = ((1.0 - t) * r * FRAC_1_SQRT_2 + t * r / 2.0) / w;
        let shoulder = (r + 2.0 * w * k) / (2.0 + 2.0 * w);
        for i in -24..24 {
            let x = (f64::from(i) + 0.5) * h;
            let margin = shoulder - x.abs();
            if margin.abs() <= 1e-9 {
                continue;
            }
            let value = got.value_at([i, i, z])?;
            assert_eq!(value < 0.0, margin > 0.0, "t = {t}, x = y = {x}: {value}");
            if margin > 0.0 { inside += 1 } else { outside += 1 }
        }
    }
    assert!(inside > 300 && outside > 300, "{inside} inside, {outside} outside");
    Ok(())
}

/// A circle lofted from radius 1 to 10 along the path 4 long, needing a Lipschitz constant
/// above 1 at a voxel of 0.5 and the default band, declaring 4: against the same loft at
/// L = 1 with a band of 24 voxels, its values clamped to the band. Its sign is the cone's,
/// ρ < 1 + 9t.
#[test]
fn a_steep_loft_needing_a_lipschitz_constant_above_one_is_its_wide_band() -> Result<(), BoxError> {
    let h = 0.5;
    let band = f64::from(Settings::DEFAULT_BAND) * h;
    let make = |lipschitz: f64| -> Result<(Graph, NodeId), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let path = straight(&mut graph)?;
        let small = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
        let large = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 10.0)))?;
        let sections = vec![
            Section::new(0.0, Profile::Curve(small)),
            Section::new(1.0, Profile::Curve(large)),
        ];
        let root = graph.add(Node::Loft(Loft::new(path, sections, lipschitz)))?;
        Ok((graph, root))
    };
    let (graph, root) = make(4.0)?;
    let got = evaluate(&graph, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?.grid;
    let (wide, wide_root) = make(1.0)?;
    let reference = evaluate(&wide, wide_root, &Settings::new(h, 24)?)?.grid;
    let (mut near, mut signed) = (0, 0);
    for z in -8..18 {
        for y in -26..26 {
            for x in -26..26 {
                let v = [x, y, z];
                let want = f64::from(reference.value_at(v)?).clamp(-band, band);
                let g = f64::from(got.value_at(v)?);
                assert!((g - want).abs() <= 2e-6, "{v:?}: {g} instead of {want}");
                near += usize::from(want.abs() < band);
                let [px, py, pz] = v.map(|i| (f64::from(i) + 0.5) * h);
                let t = (pz - 0.3) / 4.0;
                let margin = (1.0 + 9.0 * t) - px.hypot(py);
                if (0.0..=1.0).contains(&t) && margin.abs() > 1e-9 {
                    assert_eq!(g < 0.0, margin > 0.0, "{v:?}: {g}");
                    signed += 1;
                }
            }
        }
    }
    assert!(near > 2000 && signed > 10_000, "{near} within the band, {signed} signed");
    Ok(())
}

/// A frustum's faces: a unit below its start and above its end are `start` and `end`, and a
/// point beside it is a side, all of kind `loft`.
#[test]
fn a_loft_names_its_sides_and_ends() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let path = straight(&mut graph)?;
    let sections = vec![
        Section::new(0.0, Profile::Polygon(square(1.03))),
        Section::new(1.0, Profile::Polygon(square(2.03))),
    ];
    let root = graph.add(Node::Loft(Loft::new(path, sections, 1.5)))?;
    let at = [[0.1, 0.2, -0.7], [0.1, 0.2, 5.3], [2.4, 0.1, 2.3]];
    let names = faces_at(&graph, root, &Settings::new(0.5, Settings::DEFAULT_BAND)?, &at)?;
    let names: Vec<String> = names.into_iter().map(Option::unwrap_or_default).collect();
    assert_eq!(names[0], format!("loft{root}:start"), "{names:?}");
    assert_eq!(names[1], format!("loft{root}:end"), "{names:?}");
    assert_eq!(names[2], format!("loft{root}:side 1"), "{names:?}");
    Ok(())
}

/// What a loft is refused for (ADR-0052): fewer than two sections; fractions not rising
/// from 0 to 1; polygons of different counts, or a polygon and a circle, not corresponding;
/// a closed path; an open curve for a section; and, evaluated, a section turning the other
/// way.
#[test]
fn a_loft_is_refused_where_its_sections_do_not_correspond() -> Result<(), BoxError> {
    let refused = |error: Option<GraphError>, parameter: &str, requirement: Requirement| {
        assert!(
            matches!(&error, Some(GraphError::InvalidParameter { parameter: p, requirement: r, .. })
                if *p == parameter && *r == requirement),
            "{error:?}"
        );
    };
    let mut graph = Graph::new(Unit::Millimetre);
    let path = straight(&mut graph)?;
    let at = |t: f64| Section::new(t, Profile::Polygon(square(1.0)));
    let error = graph.add(Node::Loft(Loft::new(path, vec![at(0.0)], 1.0))).err();
    assert!(matches!(error, Some(GraphError::TooFewSections { count: 1, .. })), "{error:?}");
    for fractions in [[0.1, 1.0], [0.0, 0.9], [0.0, 0.0]] {
        let sections = fractions.map(at).to_vec();
        let error = graph.add(Node::Loft(Loft::new(path, sections, 1.0))).err();
        refused(error, "at", Requirement::FromZeroToOne);
    }
    let sections = vec![at(0.0), at(0.5), at(0.4), at(1.0)];
    let error = graph.add(Node::Loft(Loft::new(path, sections, 1.0))).err();
    refused(error, "at", Requirement::FromZeroToOne);

    let triangle = Profile::Polygon(vec![[-1.0, -1.0], [1.0, -1.0], [0.0, 1.0]]);
    let sections = vec![at(0.0), Section::new(1.0, triangle)];
    let error = graph.add(Node::Loft(Loft::new(path, sections, 1.0))).err();
    refused(error, "sections", Requirement::Corresponding);
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let sections = vec![at(0.0), Section::new(1.0, Profile::Curve(circle))];
    let error = graph.add(Node::Loft(Loft::new(path, sections, 1.0))).err();
    refused(error, "sections", Requirement::Corresponding);

    let ring = Curve3d::polyline(vec![
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [-1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
    ]);
    let ring = graph.add(Node::Curve3d(ring))?;
    let error = graph.add(Node::Loft(Loft::new(ring, vec![at(0.0), at(1.0)], 1.0))).err();
    refused(error, "path", Requirement::Open);
    let open = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]])))?;
    let sections =
        vec![Section::new(0.0, Profile::Curve(open)), Section::new(1.0, Profile::Curve(open))];
    let error = graph.add(Node::Loft(Loft::new(path, sections, 1.0))).err();
    assert!(matches!(error, Some(GraphError::OpenProfile { .. })), "{error:?}");

    let mut clockwise = square(1.0);
    clockwise.reverse();
    let sections = vec![at(0.0), Section::new(1.0, Profile::Polygon(clockwise))];
    let root = graph.add(Node::Loft(Loft::new(path, sections, 1.0)))?;
    let error = evaluate(&graph, root, &Settings::new(0.5, Settings::DEFAULT_BAND)?).err();
    assert!(matches!(error, Some(EvalError::TurnsApart { section: 1 })), "{error:?}");
    Ok(())
}
