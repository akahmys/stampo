//! Beam lattices cut by a solid (ARCHITECTURE.md §5.1, ADR-0059) against their field worked
//! out another way (TESTING.md T8): simple-cubic and body-centred cells of 3.9 mm, their
//! struts' radius constant, linear along z, steep and cubic, cut by a cube of 7.5 mm whose
//! faces lie off the lattice, at a voxel of 0.2 mm.
//!
//! - **The values.** At every voxel of the cube's leaf-sized regions, the SDF holds the
//!   larger of the cube's value and the lattice's, the least over every strut of the cells
//!   about the cube of the distance to its segment less the radius at the voxel's z, as the
//!   grid holds a value: clamped to the band and rounded to `f32`. The product finds each
//!   region's struts from a list; this reference takes every strut, so a list missing a
//!   strut that brings a voxel within the band shows here as a value apart.
//! - **The regions.** The SDF has no leaf or tile but at the cube's regions.
//! - **The refusals.** A lattice placed by a transform is refused, as is Hermite data
//!   through one, and a law whose slope its control values do not bound.

/// What the tests share.
pub mod common;

use std::collections::BTreeSet;
use std::error::Error;

use stampo::brodo::tree::Coord;
use stampo::{EvalError, Settings, Unit, evaluate};
use stampo_param::{
    Blend, BlendOperation, Extrusion, Graph, GraphError, Lattice, LatticeCell, Law, Node, NodeId,
    Offset, Requirement, Shell, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.2;
/// A cell's edge, which no voxel's edge divides.
const SIZE: f64 = 3.9;
/// The cube's lower corner along each axis, off the lattice, and its edge.
const LOW: f64 = 0.0137;
const SIDE: f64 = 7.5;
/// The cells, along each axis, whose struts the reference takes: every cell within two of
/// the cube.
const CELLS: std::ops::RangeInclusive<i32> = -2..=4;

/// A lattice: its cell and the points its radius runs through, along z.
struct Case {
    name: &'static str,
    cell: LatticeCell,
    radius: Vec<[f64; 2]>,
}

fn cases() -> Vec<Case> {
    let top = LOW + SIDE;
    vec![
        Case {
            name: "simple cubic, constant",
            cell: LatticeCell::SimpleCubic,
            radius: vec![[0.0, 0.4], [1.0, 0.4]],
        },
        Case {
            name: "body-centred, linear",
            cell: LatticeCell::BodyCentred,
            radius: vec![[LOW, 0.2], [top, 0.8]],
        },
        Case {
            name: "body-centred, steep",
            cell: LatticeCell::BodyCentred,
            radius: vec![[3.0, 0.2], [5.0, 1.0]],
        },
        Case {
            name: "simple cubic, steeper",
            cell: LatticeCell::SimpleCubic,
            radius: vec![[2.6, 0.2], [3.2, 1.4]],
        },
        Case {
            name: "body-centred, cubic",
            cell: LatticeCell::BodyCentred,
            radius: vec![[LOW, 0.3], [2.5, 0.6], [5.0, 0.5], [top, 0.8]],
        },
    ]
}

/// The cube.
fn cube(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let (a, b) = (LOW, LOW + SIDE);
    let square = vec![[a, a], [b, a], [b, b], [a, b]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(square, a, b)))?)
}

/// The lattice `c` cut by the cube: its graph, the cube, its radius and the lattice.
fn lattice(c: &Case) -> Result<(Graph, [NodeId; 3]), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cube(&mut graph)?;
    let radius = graph.add(Node::Law(Law::through(&c.radius)?))?;
    let root = graph.add(Node::Lattice(Lattice::new(c.cell, body, radius, SIZE)))?;
    Ok((graph, [body, radius, root]))
}

/// The voxels of the leaf-sized region at `origin`.
fn voxels(origin: Coord) -> impl Iterator<Item = Coord> {
    (0..512).map(move |i: i32| [origin[0] + i % 8, origin[1] + i / 8 % 8, origin[2] + i / 64])
}

/// Every strut of the reference's cells: from each cell's corner along +x, +y and +z for
/// simple cubic, from each corner to the centre for body-centred.
fn struts(cell: LatticeCell) -> Vec<([f64; 3], [f64; 3])> {
    let mut out = Vec::new();
    for z in CELLS {
        for y in CELLS {
            for x in CELLS {
                let o = [x, y, z].map(|k| f64::from(k) * SIZE);
                let at = |d: [f64; 3]| [o[0] + d[0], o[1] + d[1], o[2] + d[2]];
                match cell {
                    LatticeCell::SimpleCubic => {
                        for d in [[SIZE, 0.0, 0.0], [0.0, SIZE, 0.0], [0.0, 0.0, SIZE]] {
                            out.push((o, at(d)));
                        }
                    }
                    LatticeCell::BodyCentred => {
                        for i in 0..8_u8 {
                            let corner = [1, 2, 4].map(|bit| if i & bit == 0 { 0.0 } else { SIZE });
                            out.push((at(corner), at([0.5 * SIZE; 3])));
                        }
                    }
                }
            }
        }
    }
    out
}

/// The distance from `p` to the segment from `a` to `b`.
fn segment(p: [f64; 3], (a, b): ([f64; 3], [f64; 3])) -> f64 {
    let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let t = (dot(ap, ab) / dot(ab, ab)).clamp(0.0, 1.0);
    let d = [ap[0] - ab[0] * t, ap[1] - ab[1] * t, ap[2] - ab[2] * t];
    dot(d, d).sqrt()
}

/// The origins of `grid`'s leaves and tiles.
fn regions(grid: &stampo::brodo::grid::Grid<f32>) -> Result<BTreeSet<Coord>, BoxError> {
    let t = grid.topology();
    let mut out = BTreeSet::new();
    for n in t.leaf_numbers() {
        out.insert(t.leaf_origin(n)?);
    }
    for n in t.tile_numbers() {
        out.insert(t.tile(n)?.1);
    }
    Ok(out)
}

#[test]
fn values_are_the_larger_of_the_body_and_every_strut() -> Result<(), BoxError> {
    let settings = common::settings(H)?;
    let band = settings.band_width();
    for c in cases() {
        let (graph, [body, radius, root]) = lattice(&c)?;
        let (cut, alone) = (evaluate(&graph, root, &settings)?, evaluate(&graph, body, &settings)?);
        let Node::Law(law) = graph.get(radius)? else {
            return Err(format!("{}: no law", c.name).into());
        };
        let all = struts(c.cell);
        let held = regions(&alone.grid)?;
        let made = regions(&cut.grid)?;
        assert!(made.is_subset(&held), "{}: a region past the cube's", c.name);
        let (mut decided, mut inside) = (0_usize, 0_usize);
        for origin in &held {
            for v in voxels(*origin) {
                let p = common::centre(v, H);
                let nearest = all.iter().map(|s| segment(p, *s)).fold(f64::INFINITY, f64::min);
                let beam = common::clamped(band, nearest - stampo::law::value(law, p[2])?);
                let own = alone.grid.value_at(v)?;
                let got = cut.grid.value_at(v)?;
                assert_eq!(got.to_bits(), own.max(beam).to_bits(), "{}: voxel {v:?}", c.name);
                decided += usize::from(beam > own && got < cut.grid.field().background());
                inside += usize::from(got < 0.0);
            }
        }
        assert!(decided > 0 && inside > 0, "{}: {decided} decided, {inside} inside", c.name);
    }
    Ok(())
}

#[test]
fn a_placed_lattice_and_its_points_are_refused() -> Result<(), BoxError> {
    let c = &cases()[0];
    let (mut graph, [_, _, root]) = lattice(c)?;
    let moved = graph.add(Node::Transform(Transform::new(root).moved([1.0, 0.0, 0.0])))?;
    let settings = common::settings(H)?;
    assert!(matches!(evaluate(&graph, moved, &settings), Err(EvalError::PlacedLattice { .. })));
    let hermite = Settings::new(H, Settings::DEFAULT_BAND)?.with_hermite(64)?;
    assert!(matches!(evaluate(&graph, root, &hermite), Err(EvalError::LatticePoint { .. })));
    Ok(())
}

/// A shell, an offset and a blend of a lattice take its Hermite data, so they are refused,
/// the lattice named; a union of it with a shell takes the shell's cube's alone, and is
/// evaluated.
#[test]
fn a_solid_made_from_a_lattice_s_points_is_refused_and_one_beside_it_is_not() -> Result<(), BoxError>
{
    let (mut graph, [body, _, root]) = lattice(&cases()[0])?;
    let settings = common::settings(H)?;
    let beside = graph.add(Node::Union(Union::new(vec![root, body])))?;
    for node in [
        Node::Shell(Shell::new(root, 0.5)),
        Node::Offset(Offset::new(beside, 0.5)),
        Node::Blend(Blend::new(BlendOperation::Union, body, root, 0.5)),
    ] {
        let made = graph.add(node)?;
        let refused = evaluate(&graph, made, &settings);
        assert!(
            matches!(refused, Err(EvalError::LatticePoint { node }) if node == root),
            "{:?}: {:?}",
            graph.get(made)?,
            refused.err(),
        );
    }
    let hollow = graph.add(Node::Shell(Shell::new(body, 0.5)))?;
    let both = graph.add(Node::Union(Union::new(vec![root, hollow])))?;
    assert!(evaluate(&graph, both, &settings)?.grid.topology().leaf_count() > 0);
    Ok(())
}

/// The bound on each case's law's slope lies above its slope sampled every micrometre over
/// its domain and a millimetre past each end, and within twice it, so that a bound too
/// small or far too large fails here.
#[test]
fn a_law_s_slope_bound_holds_its_slope() -> Result<(), BoxError> {
    for c in cases() {
        let law = Law::through(&c.radius)?;
        let bound = law.slope_bound().ok_or("no bound")?;
        let (a, b) = (c.radius[0][0] - 1.0, c.radius[c.radius.len() - 1][0] + 1.0);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "some thousands of steps over a few millimetres"
        )]
        let steps = ((b - a) / 1e-3).ceil() as u32;
        let mut most = 0.0_f64;
        for i in 0..steps {
            let z = a + (b - a) * f64::from(i) / f64::from(steps);
            let dz = (b - a) / f64::from(steps);
            let at = |z: f64| stampo::law::value(&law, z);
            most = most.max(((at(z + dz)? - at(z)?) / dz).abs());
        }
        assert!(most <= bound * (1.0 + 1e-9), "{}: slope {most} past the bound {bound}", c.name);
        assert!(bound <= 2.0 * most.max(1e-12), "{}: bound {bound} past twice {most}", c.name);
    }
    Ok(())
}

#[test]
fn a_law_whose_slope_is_unbounded_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cube(&mut graph)?;
    let weighted = Law::new(1, vec![0.0, 0.0, 1.0, 1.0], vec![0.4, 0.8], vec![1.0, 2.0]);
    let radius = graph.add(Node::Law(weighted))?;
    let refused =
        graph.add(Node::Lattice(Lattice::new(LatticeCell::SimpleCubic, body, radius, SIZE)));
    let bounded = Requirement::BoundedSlope;
    assert!(
        matches!(
            refused,
            Err(GraphError::InvalidParameter { parameter: "radius", requirement, .. })
                if requirement == bounded
        ),
        "{refused:?}"
    );
    Ok(())
}

/// A law's slope is bounded wherever the bound is within the largest float, though a step on the
/// way to it is not; past it the lattice is refused for its slope.
#[test]
fn a_lattice_s_slope_is_within_the_largest_float() -> Result<(), BoxError> {
    let cubic = |end: f64, top: f64| {
        let knots = vec![0.0, 0.0, 0.0, 0.0, end, end, end, end];
        Law::new(3, knots, vec![1.0, 1.0, 1.0, top], vec![1.0; 4])
    };
    let line = |knots: [f64; 2], values: [f64; 2]| {
        let [a, b] = knots;
        Law::new(1, vec![a, a, b, b], values.to_vec(), vec![1.0; 2])
    };
    let bounds = [
        (cubic(4.0, 1.7e308), 1.275e308),
        (line([-1e308, 1e308], [1e308, 1.5e308]), 0.25),
        (line([0.0, 4.0], [-1e308, 1e308]), 5e307),
    ];
    for (law, want) in bounds {
        let got = law.slope_bound().ok_or("no bound")?;
        assert!((got / want - 1.0).abs() < 1e-15, "{got:e}, not {want:e}");
    }
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cube(&mut graph)?;
    let steep = graph.add(Node::Law(line([0.0, 1e-10], [1.0, 1e300])))?;
    let lattice = Lattice::new(LatticeCell::SimpleCubic, body, steep, SIZE);
    let error = graph.add(Node::Lattice(lattice)).err().ok_or("taken")?.to_string();
    assert!(error.contains("a slope bounded within the largest float"), "{error}");
    Ok(())
}
