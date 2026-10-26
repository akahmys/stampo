//! Hermite data beside the SDF (ARCHITECTURE.md §5.4, ADR-0020), read by brodo's format, its
//! `docs/formats.md` §4, version 1 (brodo v0.5.0, read 2026-10-26): point v at the corner of
//! voxel v, owning its +x, +y and +z edges; a crossing's fraction its place from the edge's
//! lower end, in [0, 1], its normal the surface's outward unit normal, its group an id into
//! the sign grid's table; an edge with no crossing holds fraction −1.
//!
//! References are worked out apart from the code (TESTING.md T8): a turned cube's crossings
//! as where a lattice edge leaves the slabs between its faces, a revolved polygon's on the
//! z edges as where a line of constant ρ meets the polygon's edges, and signs as inside the
//! cylinder or the box by their own inequalities.

use std::error::Error;

use brodo::cache::{CacheFile, to_bytes};
use brodo::hermite::{Hermite, HermiteView};
use stampino::{EvalError, Settings, Unit, evaluate};
use stampino_param::{
    CircularPattern, Composite, Curve, Cylinder, Difference, Extrusion, Graph, Law, MeridionalMap,
    Node, NodeId, OnMap, Parameter, Profile, Requirement, Revolution, Ruled, Thickening, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.25;
/// A fraction's error: its f32's, about 6 × 10⁻⁸, and the bisection's on φ's rounding.
const FRACTION: f64 = 1e-6;
/// A normal's error: its f32 components' rounding.
const NORMAL: f64 = 1e-6;

fn settings() -> Result<Settings, EvalError> {
    Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)
}

fn hermite(graph: &Graph, root: NodeId) -> Result<Hermite, BoxError> {
    Ok(evaluate(graph, root, &settings()?)?.hermite.ok_or("no Hermite data")?)
}

/// A crossing as the set holds it.
struct Crossing {
    v: [i32; 3],
    axis: usize,
    inside: bool,
    fraction: f64,
    normal: [f64; 3],
    group: String,
}

/// Every crossing of `set`: the edges its leaf points own whose fraction is not −1.
fn crossings(set: &Hermite) -> Result<Vec<Crossing>, BoxError> {
    let t = set.topology();
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        let signs = set.signs().leaf(t, n)?;
        for (axis, c) in set.axes().iter().enumerate() {
            let (f, normal, group) =
                (c.fraction.leaf(t, n)?, c.normal.leaf(t, n)?, c.group.leaf(t, n)?);
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if f[i] < 0.0 {
                    continue;
                }
                out.push(Crossing {
                    v,
                    axis,
                    inside: signs[i] == 1,
                    fraction: f64::from(f[i]),
                    normal: normal[i].map(f64::from),
                    group: set.group_names()[usize::try_from(group[i])?].clone(),
                });
            }
        }
    }
    Ok(out)
}

fn corner(v: [i32; 3]) -> [f64; 3] {
    v.map(|c| f64::from(c) * H)
}

fn close(a: [f64; 3], b: [f64; 3], tolerance: f64) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tolerance)
}

fn square(c: [f64; 2], s: f64, angle: f64) -> Vec<[f64; 2]> {
    let (sn, co) = angle.sin_cos();
    [[-s, -s], [s, -s], [s, s], [-s, s]]
        .iter()
        .map(|[x, y]| [c[0] + co * x - sn * y, c[1] + sn * x + co * y])
        .collect()
}

/// Where the edge from `v` along `axis` leaves, if `v` is inside, or enters the box
/// |u|, |w| ≤ s, z in `z`, (u, w) the plane turned back by `angle`: by the slabs' intervals.
fn box_crossing(v: [i32; 3], axis: usize, inside: bool, s: f64, angle: f64, z: [f64; 2]) -> f64 {
    let (sn, c) = angle.sin_cos();
    let frame = |[x, y, z]: [f64; 3]| [c * x + sn * y, -sn * x + c * y, z];
    let mut step = [0.0; 3];
    step[axis] = H;
    let (q, dq) = (frame(corner(v)), frame(step));
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for (k, [a, b]) in [[-s, s], [-s, s], z].into_iter().enumerate() {
        if dq[k].abs() > 1e-12 {
            let (t0, t1) = ((a - q[k]) / dq[k], (b - q[k]) / dq[k]);
            lo = lo.max(t0.min(t1));
            hi = hi.min(t0.max(t1));
        }
    }
    if inside { hi } else { lo }
}

/// A cube 4 wide turned by 0.3 rad about z, z from 0.1 to 4.1 (h1): each crossing where its
/// edge leaves the box's slabs, and away from the cube's edges the face's normal and name.
#[test]
fn a_cube_turned_about_z_crosses_where_its_faces_are() -> Result<(), BoxError> {
    let (s, angle, z) = (2.0, 0.3, [0.1, 4.1]);
    let mut graph = Graph::new();
    let root =
        graph.add(Node::Extrusion(Extrusion::new(square([0.0; 2], s, angle), z[0], z[1])))?;
    let (sn, c) = angle.sin_cos();
    let mut faces_checked = 0;
    for x in crossings(&hermite(&graph, root)?)? {
        let exact = box_crossing(x.v, x.axis, x.inside, s, angle, z);
        assert!(
            (x.fraction - exact).abs() <= FRACTION,
            "{:?} {}: {} against {exact}",
            x.v,
            x.axis,
            x.fraction
        );
        let mut p = corner(x.v);
        p[x.axis] += exact * H;
        let (u, w) = (c * p[0] + sn * p[1], -sn * p[0] + c * p[1]);
        let mut faces = [
            ((w + s).abs(), "side 0", [sn, -c, 0.0]),
            ((u - s).abs(), "side 1", [c, sn, 0.0]),
            ((w - s).abs(), "side 2", [-sn, c, 0.0]),
            ((u + s).abs(), "side 3", [-c, -sn, 0.0]),
            ((p[2] - z[0]).abs(), "bottom", [0.0, 0.0, -1.0]),
            ((p[2] - z[1]).abs(), "top", [0.0, 0.0, 1.0]),
        ];
        faces.sort_by(|a, b| a.0.total_cmp(&b.0));
        let ((_, name, normal), (second, _, _)) = (faces[0], faces[1]);
        if second > 1e-3 {
            assert!(
                close(x.normal, normal, NORMAL),
                "{:?}: {:?} against {normal:?}",
                x.v,
                x.normal
            );
            assert_eq!(x.group, format!("extrusion{root}:{name}"), "{:?}", x.v);
            faces_checked += 1;
        }
    }
    assert!(faces_checked > 1000, "{faces_checked} crossings on a face");
    Ok(())
}

/// A 16-gon of radius 1 about ρ = 3, z = 0, turned about z (h2): on each z edge, the crossing
/// where its line of constant ρ meets the polygon's one edge it crosses there, and away from
/// the vertices that edge's normal and name. Within rounding of its inner vertex the
/// gradient points the wrong way and the face's own normal is taken (ADR-0020).
#[test]
fn a_revolved_polygon_crosses_where_its_edges_are() -> Result<(), BoxError> {
    let section: Vec<[f64; 2]> = (0..16)
        .map(|k| {
            let a = std::f64::consts::TAU * f64::from(k) / 16.0;
            [3.0 + a.cos(), a.sin()]
        })
        .collect();
    let mut graph = Graph::new();
    let root = graph.add(Node::Revolution(Revolution::new(section.clone())))?;
    let mut checked = 0;
    for x in crossings(&hermite(&graph, root)?)?.iter().filter(|x| x.axis == 2) {
        let p = corner(x.v);
        let rho = p[0].hypot(p[1]);
        let mut hits = Vec::new();
        for (k, (a, b)) in section.iter().zip(section.iter().cycle().skip(1)).enumerate() {
            if (a[0] - rho) * (b[0] - rho) < 0.0 {
                let s = (rho - a[0]) / (b[0] - a[0]);
                let at = a[1] + s * (b[1] - a[1]);
                if at >= p[2] && at <= p[2] + H {
                    hits.push((k, s, at, [b[1] - a[1], a[0] - b[0]]));
                }
            }
        }
        let [(k, s, at, [n_rho, nz])] = hits[..] else {
            continue;
        };
        let exact = (at - p[2]) / H;
        assert!(
            (x.fraction - exact).abs() <= FRACTION,
            "{:?}: {} against {exact}",
            x.v,
            x.fraction
        );
        if s > 1e-6 && s < 1.0 - 1e-6 {
            let length = n_rho.hypot(nz);
            let want = [n_rho * p[0] / rho / length, n_rho * p[1] / rho / length, nz / length];
            assert!(close(x.normal, want, NORMAL), "{:?}: {:?} against {want:?}", x.v, x.normal);
            assert_eq!(x.group, format!("revolution{root}:edge {k}"));
            checked += 1;
        }
    }
    assert!(checked > 100, "{checked} z crossings checked");
    Ok(())
}

/// A union of a cylinder and a turned box: every leaf point's sign is inside either by their
/// own inequalities, where no surface is within 10⁻⁹; its groups name both shapes' faces.
#[test]
fn a_union_s_signs_and_groups_are_its_shapes() -> Result<(), BoxError> {
    let (s, angle, centre) = (2.5, 0.2, [2.0, 1.0]);
    let mut graph = Graph::new();
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
    let block = graph.add(Node::Extrusion(Extrusion::new(square(centre, s, angle), 1.0, 7.0)))?;
    let union = graph.add(Node::Union(Union::new(vec![block, cylinder])))?;
    let set = hermite(&graph, union)?;
    let (sn, c) = angle.sin_cos();
    let (t, mut compared) = (set.topology(), 0);
    for n in t.leaf_numbers() {
        for (v, sign) in t.leaf_voxels(n)?.zip(set.signs().leaf(t, n)?) {
            let [x, y, z] = corner(v);
            let (u, w) = (
                c * (x - centre[0]) + sn * (y - centre[1]),
                -sn * (x - centre[0]) + c * (y - centre[1]),
            );
            let rho = x.hypot(y);
            let margins = [rho - 3.0, z, z - 6.0, u - s, u + s, w - s, w + s, z - 1.0, z - 7.0];
            if margins.iter().any(|m| m.abs() < 1e-9) {
                continue;
            }
            let in_cylinder = rho < 3.0 && z > 0.0 && z < 6.0;
            let in_block = u.abs() < s && w.abs() < s && z > 1.0 && z < 7.0;
            assert_eq!(*sign == 1, in_cylinder || in_block, "{v:?}");
            compared += 1;
        }
    }
    assert!(compared > 10_000, "{compared} points compared");
    let names = &set.group_names()[1..];
    let ours = |shape: String| names.iter().filter(|n| n.starts_with(&shape)).count();
    assert!(
        ours(format!("cylinder{cylinder}:")) >= 2 && ours(format!("extrusion{block}:")) >= 4,
        "{names:?}"
    );
    assert_eq!(
        ours(format!("cylinder{cylinder}:")) + ours(format!("extrusion{block}:")),
        names.len()
    );
    Ok(())
}

/// Groups are named by their paths: a pattern's copies within a composite apart, and a shape
/// two composites reach by the first one's (ADR-0020); a difference's both shapes named.
#[test]
fn groups_are_named_by_their_paths() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let pin = graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0, 0.0), 0.0, 3.0)))?;
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
    let r = graph.add(Node::Parameter(Parameter::new("r", 1.0)))?;
    let ring = graph.add(Node::Composite(Composite::new("ring", vec![r, pattern])))?;
    let names = hermite(&graph, ring)?.group_names().to_vec();
    for k in 0..3 {
        let copy = format!("ring{ring}/copy {k} of {pattern}/extrusion{pin}:");
        assert!(names.iter().any(|n| n.starts_with(&copy)), "{copy} not in {names:?}");
    }
    assert!(names[1..].iter().all(|n| n.starts_with(&format!("ring{ring}/copy "))), "{names:?}");
    let a = graph.add(Node::Composite(Composite::new("a", vec![r, pin])))?;
    let b = graph.add(Node::Composite(Composite::new("b", vec![r, pin])))?;
    let both = graph.add(Node::Union(Union::new(vec![a, b])))?;
    let names = hermite(&graph, both)?.group_names().to_vec();
    assert!(
        names[1..].iter().all(|n| n.starts_with(&format!("a{a}/extrusion{pin}:"))),
        "{names:?}"
    );
    // Radius 4 reaches into the pin, whose nearest corner, (3, −0.5), is 3.04 from the axis.
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(4.0, -1.0, 2.0)))?;
    let cut = graph.add(Node::Difference(Difference::new(pin, cylinder)))?;
    let names = hermite(&graph, cut)?.group_names().to_vec();
    assert!(names.iter().any(|n| n.starts_with(&format!("cylinder{cylinder}:side"))), "{names:?}");
    assert!(names.iter().any(|n| n.starts_with(&format!("extrusion{pin}:side"))), "{names:?}");
    Ok(())
}

/// A node Hermite data is not made for yet is named before anything is rasterized; the
/// bisection's steps are a setting, and too few is an error, not a crossing.
#[test]
fn what_is_not_made_yet_and_too_few_steps_are_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.4, 1.0]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(0.5)))?;
    let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.0)))?;
    let cylinder = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?;
    let both = graph.add(Node::Union(Union::new(vec![cylinder, blade])))?;
    // A blade inside a cylinder, ρ at most 6.25 and z from −0.25 to 3.25 against 7 and −1
    // to 4: no crossing of its, refused all the same.
    let outer = graph.add(Node::Cylinder(Cylinder::new(7.0, -1.0, 4.0)))?;
    let hidden = graph.add(Node::Union(Union::new(vec![outer, blade])))?;
    for (root, node) in [(both, blade), (hidden, blade)] {
        assert_eq!(
            evaluate(&graph, root, &settings()?).err(),
            Some(EvalError::HermiteUnsupported { node })
        );
    }
    let plain = Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?;
    assert!(evaluate(&graph, cylinder, &plain)?.hermite.is_none());
    let invalid =
        EvalError::InvalidSetting { setting: "hermite_steps", requirement: Requirement::Positive };
    assert_eq!(plain.with_hermite(0), Err(invalid));
    let one = plain.with_hermite(1)?;
    assert_eq!(evaluate(&graph, cylinder, &one).err(), Some(EvalError::NotConverged { steps: 1 }));
    Ok(())
}

/// The bytes of a set written as brodo's cache file, made in a pool of `threads` threads.
fn written(threads: usize) -> Result<(Vec<u8>, Vec<u8>), BoxError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    pool.install(|| -> Result<(Vec<u8>, Vec<u8>), BoxError> {
        let mut graph = Graph::new();
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let pin =
            graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0, 0.1), 0.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 5)))?;
        let root = graph.add(Node::Union(Union::new(vec![cylinder, pattern])))?;
        let sdf = evaluate(&graph, root, &settings()?)?;
        let set = sdf.hermite.ok_or("no Hermite data")?;
        let plain =
            evaluate(&graph, root, &Settings::new(H, Settings::DEFAULT_BAND, Unit::Millimetre)?)?;
        let frozen = |g: &brodo::grid::Grid<f32>| brodo::frozen::freeze(g.topology(), g.field());
        assert_eq!(
            frozen(&sdf.grid)?.as_bytes(),
            frozen(&plain.grid)?.as_bytes(),
            "the SDF changed"
        );
        Ok((to_bytes(&set.entries("set", &sdf.meta)?)?, frozen(&sdf.grid)?.as_bytes().to_vec()))
    })
}

/// Written and read back by §4, the set is the one made, at any thread count; on the
/// cylinder's top, at z = 6 on a lattice plane, a z edge's fraction is 1 and its normal +z.
#[test]
fn a_set_read_back_is_the_one_made_at_any_thread_count() -> Result<(), BoxError> {
    let (bytes, sdf) = written(1)?;
    assert_eq!(written(4)?, (bytes.clone(), sdf), "the bytes differ with four threads");
    let file = CacheFile::from_bytes(&bytes)?;
    let view = HermiteView::find(&file, "set")?;
    let z = &view.axes()[2];
    let mut on_top = 0;
    for x in [-4, 0, 5] {
        for y in [-3, 2, 6] {
            let v = [x, y, 23];
            assert_eq!(view.signs().get(v)?, 1, "{v:?} is inside");
            assert!((f64::from(z.fraction.get(v)?) - 1.0).abs() <= FRACTION, "{v:?}");
            assert!(close(z.normal.get(v)?.map(f64::from), [0.0, 0.0, 1.0], NORMAL), "{v:?}");
            let name = &view.group_names()[usize::try_from(z.group.get(v)?)?];
            assert!(name.starts_with("cylinder") && name.ends_with(":top"), "{v:?}: {name}");
            on_top += 1;
        }
    }
    assert_eq!(on_top, 9);
    Ok(())
}

/// The parameters in [0, 1] where the edge from `v` along `axis`, as p + t·h, meets the circle
/// of `radius` about `centre` in its plane: the roots of a quadratic in t.
fn circle_crossings(v: [i32; 3], axis: usize, centre: [f64; 2], radius: f64) -> Vec<f64> {
    let p = corner(v);
    let (w, d) = (
        [p[0] - centre[0], p[1] - centre[1]],
        [f64::from(u8::from(axis == 0)), f64::from(u8::from(axis == 1))],
    );
    let (a, b, c) =
        (H * H, 2.0 * H * (w[0] * d[0] + w[1] * d[1]), w[0] * w[0] + w[1] * w[1] - radius * radius);
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return Vec::new();
    }
    [(-b - disc.sqrt()) / (2.0 * a), (-b + disc.sqrt()) / (2.0 * a)]
        .into_iter()
        .filter(|t| (0.0..=1.0).contains(t))
        .collect()
}

/// A circle of radius 2 about (0.3, 0.1) extruded from z = 0 to 2: on the x and y edges, each
/// crossing where the edge's line meets the circle, its normal radial and its group the
/// quarter, the circle's span, its angle lies in, away from the rims and the spans' ends.
#[test]
fn an_extruded_circle_crosses_where_the_circle_is() -> Result<(), BoxError> {
    let (centre, radius) = ([0.3, 0.1], 2.0);
    let mut graph = Graph::new();
    let circle = graph.add(Node::Curve(Curve::circle(centre, radius)))?;
    let root = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.0, 2.0)))?;
    let mut checked = 0;
    for x in crossings(&hermite(&graph, root)?)?.iter().filter(|x| x.axis < 2) {
        let z = corner(x.v)[2];
        let [t] = circle_crossings(x.v, x.axis, centre, radius)[..] else {
            continue;
        };
        if z < 1e-3 || z > 2.0 - 1e-3 {
            continue;
        }
        assert!(
            (x.fraction - t).abs() <= FRACTION,
            "{:?} {}: {} against {t}",
            x.v,
            x.axis,
            x.fraction
        );
        let mut p = corner(x.v);
        p[x.axis] += t * H;
        let radial = [(p[0] - centre[0]) / radius, (p[1] - centre[1]) / radius, 0.0];
        assert!(close(x.normal, radial, NORMAL), "{:?}: {:?} against {radial:?}", x.v, x.normal);
        let quarters = radial[1].atan2(radial[0]).rem_euclid(std::f64::consts::TAU)
            / std::f64::consts::FRAC_PI_2;
        if (quarters - quarters.round()).abs() > 1e-6 {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a quarter, 0 to 3"
            )]
            let k = quarters.floor() as u32;
            assert_eq!(x.group, format!("extrusion{root}:side {k}"), "{:?}", x.v);
        }
        checked += 1;
    }
    assert!(checked > 100, "{checked} crossings checked");
    Ok(())
}

/// A circle of radius 1 about ρ = 3, z = 0, turned about z: a torus. On its z edges the
/// crossing at z = ±√(1 − (ρ − 3)²); at every crossing the torus's normal, along
/// (ρ − 3, z) in its half-plane.
#[test]
fn a_revolved_circle_is_a_torus() -> Result<(), BoxError> {
    let mut graph = Graph::new();
    let section = graph.add(Node::Curve(Curve::circle([3.0, 0.0], 1.0)))?;
    let root = graph.add(Node::Revolution(Revolution::of(Profile::Curve(section))))?;
    let (mut on_z, mut normals) = (0, 0);
    for x in crossings(&hermite(&graph, root)?)? {
        let mut p = corner(x.v);
        let rho = p[0].hypot(p[1]);
        if x.axis == 2 && (rho - 3.0).abs() < 1.0 {
            let half = (1.0 - (rho - 3.0).powi(2)).sqrt();
            let within: Vec<f64> =
                [-half, half].into_iter().filter(|z| *z >= p[2] && *z <= p[2] + H).collect();
            if let [z] = within[..] {
                let exact = (z - p[2]) / H;
                assert!(
                    (x.fraction - exact).abs() <= FRACTION,
                    "{:?}: {} against {exact}",
                    x.v,
                    x.fraction
                );
                on_z += 1;
            }
        }
        p[x.axis] += x.fraction * H;
        let rho = p[0].hypot(p[1]);
        let (a, b) = (rho - 3.0, p[2]);
        let length = a.hypot(b);
        let want = [a * p[0] / rho / length, a * p[1] / rho / length, b / length];
        assert!(
            close(x.normal, want, NORMAL),
            "{:?} {}: {:?} against {want:?}",
            x.v,
            x.axis,
            x.normal
        );
        normals += 1;
    }
    assert!(on_z > 100 && normals > 1000, "{on_z} z crossings, {normals} normals");
    Ok(())
}

/// The crossings of a set, by edge.
fn by_edge(
    set: &Hermite,
) -> Result<std::collections::BTreeMap<([i32; 3], usize), Crossing>, BoxError> {
    Ok(crossings(set)?.into_iter().map(|x| ((x.v, x.axis), x)).collect())
}

/// A square as a closed polyline curve and as a polygon, extruded, anticlockwise and
/// clockwise: the same crossings, the same normals, corners included, and the same faces,
/// the curve's spans being the polygon's edges.
#[test]
fn a_polyline_profile_crosses_as_its_polygon_does() -> Result<(), BoxError> {
    for clockwise in [false, true] {
        let mut corners = square([0.2, 0.1], 1.5, 0.25);
        if clockwise {
            corners.reverse();
        }
        let mut closed = corners.clone();
        closed.push(corners[0]);
        let mut graph = Graph::new();
        let polygon = graph.add(Node::Extrusion(Extrusion::new(corners, 0.0, 2.0)))?;
        let line = graph.add(Node::Curve(Curve::polyline(closed)))?;
        let curve = graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(line), 0.0, 2.0)))?;
        let (want, got) =
            (by_edge(&hermite(&graph, polygon)?)?, by_edge(&hermite(&graph, curve)?)?);
        assert_eq!(want.len(), got.len(), "clockwise {clockwise}");
        for (edge, w) in &want {
            let g = got.get(edge).ok_or("an edge crossed by one only")?;
            assert!(
                (g.fraction - w.fraction).abs() <= FRACTION,
                "{edge:?}: {} against {}",
                g.fraction,
                w.fraction
            );
            assert!(
                close(g.normal, w.normal, NORMAL),
                "{edge:?}: {:?} against {:?}",
                g.normal,
                w.normal
            );
            let face = |name: &str| name.split(':').nth(1).map(str::to_owned);
            assert_eq!(face(&g.group), face(&w.group), "{edge:?}");
        }
    }
    Ok(())
}
