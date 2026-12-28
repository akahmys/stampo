//! Crossings' normals where no shape's distance gives them (ADR-0020), each against its
//! surface worked out apart from the code (TESTING.md T8): an offset's, a shell's, an
//! opening's and a closing's from closed forms, a skewed blade's from its definition, and
//! those of whole-number profiles, whose corners lie on the lattice, by the faces there.

/// What the tests share.
pub mod common;

use std::error::Error;
use std::f64::consts::LN_2;

use stampo::brodo::tree::Axis;
use stampo::{Settings, Unit, evaluate};
use stampo_param::{
    Blend, BlendOperation, Closing, Curve, Curve3d, Difference, Extrusion, Graph, Law, Loft,
    MeridionalMap, Node, NodeId, Offset, OnMap, Opening, Profile, Revolution, Ruled, Section,
    Shell, Thickening, Tpms, TpmsKind,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// A normal's error: its `f32` components' rounding, at most 5.4 × 10⁻⁸ measured.
const NORMAL: f64 = 1e-6;

/// A crossing's point, normal, and group's name.
type Crossing = ([f64; 3], [f64; 3], String);

/// `root`'s crossings at voxels of `h`.
fn crossings(graph: &Graph, root: NodeId, h: f64) -> Result<Vec<Crossing>, BoxError> {
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    let (t, mut out) = (set.topology(), Vec::new());
    for n in t.leaf_numbers() {
        for (k, v) in t.leaf_voxels(n)?.enumerate() {
            for (axis, a) in Axis::ALL.into_iter().enumerate() {
                let Some(c) = set.crossings().get(n, a, k) else { continue };
                let mut p = v.map(|i| f64::from(i) * h);
                p[axis] += f64::from(c.fraction) * h;
                let name = set.group_names().get(usize::try_from(c.group)?).ok_or("no group")?;
                out.push((p, c.normal.map(f64::from), name.clone()));
            }
        }
    }
    Ok(out)
}

/// The shapes scaled: a gyroid's sheet in a block, whose field is no distance; a torus opened
/// by a ball; and a bent square loft offset, whose distance's own gradient on its face is
/// rounding's.
#[derive(Debug, Clone, Copy)]
enum Scaled {
    Sheet,
    Opened,
    Offset,
}

/// The loft of a square through three sections, its lengths by `s`.
fn bent(graph: &mut Graph, s: f64) -> Result<NodeId, BoxError> {
    let nodes = [[-6.03, -5.07], [-2.03, -4.37], [1.97, -1.03], [4.97, 2.03]];
    let nodes = nodes.map(|[x, y]| [s * x, s * y, s * 0.31]).to_vec();
    let knots = vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0];
    let path = graph.add(Node::Curve3d(Curve3d::new(3, knots, nodes, vec![1.0; 4])))?;
    let square = [[-0.83, -0.71], [0.79, -0.71], [0.79, 0.87], [-0.83, 0.87]];
    let section = |at: f64, k: f64| {
        Section::new(at, Profile::Polygon(square.map(|q| q.map(|c| k * s * c)).to_vec()))
    };
    let sections = vec![section(0.0, 0.7), section(0.37, 1.4), section(1.0, 0.5)];
    Ok(graph.add(Node::Loft(Loft::new(path, sections, 2.03)))?)
}

/// `shape`, its lengths by `s`.
fn by_scale(graph: &mut Graph, shape: Scaled, s: f64) -> Result<NodeId, BoxError> {
    let node = match shape {
        Scaled::Sheet => {
            let base = [[0.13, 0.17], [7.31, 0.17], [7.31, 7.29], [0.13, 7.29]];
            let base = base.map(|q| q.map(|c| s * c)).to_vec();
            let block = graph.add(Node::Extrusion(Extrusion::new(base, 0.11 * s, 7.37 * s)))?;
            Node::Tpms(Tpms::new(TpmsKind::Gyroid, block, 7.3 * s, 0.9 * s))
        }
        Scaled::Opened => {
            let circle = Curve::circle(RING.map(|c| s * c), TUBE * s);
            let circle = graph.add(Node::Curve(circle))?;
            let ring = graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))?;
            Node::Opening(Opening::new(ring, 0.31 * s))
        }
        Scaled::Offset => Node::Offset(Offset::new(bent(graph, s)?, 0.41 * s)),
    };
    Ok(graph.add(node)?)
}

/// Lengths scaled by a power of two scale every rounding with them, so that a normal turned by
/// it is turned by a tolerance held in the graph's unit.
#[test]
fn normals_do_not_turn_with_the_unit() -> Result<(), BoxError> {
    for (shape, power) in [(Scaled::Sheet, 40), (Scaled::Opened, -20), (Scaled::Offset, 10)] {
        let scale = 2.0_f64.powi(power);
        let made = |s: f64| -> Result<Vec<Crossing>, BoxError> {
            let mut graph = Graph::new(Unit::Millimetre);
            let root = by_scale(&mut graph, shape, s)?;
            crossings(&graph, root, 0.5 * s)
        };
        let (own, scaled) = (made(1.0)?, made(scale)?);
        assert!(own.len() > 500 && own.len() == scaled.len(), "{}", own.len());
        let turns = own.iter().zip(&scaled).map(|(a, b)| angle(a.1, b.1));
        let most = turns.fold(0.0, f64::max);
        assert!(most <= NORMAL, "{shape:?}: a normal turned by {most:.1e}");
    }
    Ok(())
}

/// The angle between `a` and `b`, by the arctangent of their cross and dot products, exact
/// near 0, where the arccosine is not.
fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let sine = c.iter().map(|c| c * c).sum::<f64>().sqrt();
    sine.atan2((0..3).map(|i| a[i] * b[i]).sum::<f64>())
}

/// A solid whose offsets are known: its way out at a point, and the point's distance from
/// its surface, none where the nearest point is on no smooth part of it.
type Known = fn([f64; 3]) -> Option<([f64; 3], f64)>;

/// A solid added to a graph.
type Made = fn(&mut Graph) -> Result<NodeId, BoxError>;

/// A torus: its tube's middle in the (ρ, z) half-plane, and the tube's radius.
const RING: [f64; 2] = [5.03, 0.07];
const TUBE: f64 = 1.71;

/// The torus, a circle turned: a field in closed form.
fn torus(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let circle = graph.add(Node::Curve(Curve::circle(RING, TUBE)))?;
    Ok(graph.add(Node::Revolution(Revolution::of(Profile::Curve(circle))))?)
}

fn out_of_torus([x, y, z]: [f64; 3]) -> Option<([f64; 3], f64)> {
    let rho = x.hypot(y);
    let (a, b) = (rho - RING[0], z - RING[1]);
    let d = a.hypot(b);
    let off = d - TUBE;
    (off.abs() < 1.0).then_some(([a * x / rho / d, a * y / rho / d, b / d], off))
}

/// A cone's foot, its radii at its ends, and its height.
const FOOT: [f64; 3] = [0.03, 0.07, 0.11];
const RADII: [f64; 2] = [1.53, 3.27];
const TALL: f64 = 6.0;

/// The cone, two circles lofted: a field found numerically, changing faster than the
/// distance.
fn cone(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let ends = vec![FOOT, [FOOT[0], FOOT[1], FOOT[2] + TALL]];
    let path = graph.add(Node::Curve3d(Curve3d::polyline(ends)))?;
    let mut sections = Vec::new();
    for (at, radius) in [0.0, 1.0].into_iter().zip(RADII) {
        let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], radius)))?;
        sections.push(Section::new(at, Profile::Curve(circle)));
    }
    Ok(graph.add(Node::Loft(Loft::new(path, sections, 1.5)))?)
}

/// The cone's side alone, a sixth of its height or more from its ends, past the joins' and
/// the opening's rims.
fn out_of_cone(p: [f64; 3]) -> Option<([f64; 3], f64)> {
    let [x, y, z] = [0, 1, 2].map(|i| p[i] - FOOT[i]);
    let (rho, k) = (x.hypot(y), (RADII[1] - RADII[0]) / TALL);
    let l = 1.0_f64.hypot(k);
    let d = (rho - RADII[0] - k * z) / l;
    let along = (z + d * k / l) / TALL;
    ((1.0 / 6.0..5.0 / 6.0).contains(&along) && d.abs() < 1.0)
        .then_some(([x / rho / l, y / rho / l, -k / l], d))
}

/// How far the shapes made of the solid move its surface.
const BY: f64 = 0.41;
const WALL: f64 = 0.63;

/// The solid `a` made into a shape, and the distances from the solid's surface at which the
/// shape's lie, each with whether it faces out.
fn made(graph: &mut Graph, a: NodeId, how: &str) -> Result<(NodeId, Vec<(f64, bool)>), BoxError> {
    let grown = Node::Offset(Offset::new(a, BY));
    let (node, faces) = match how {
        "offset" => (grown, vec![(BY, true)]),
        "inset" => (Node::Offset(Offset::new(a, -BY)), vec![(-BY, true)]),
        "shell" => (Node::Shell(Shell::new(a, WALL)), vec![(0.0, true), (-WALL, false)]),
        "opening" => (Node::Opening(Opening::new(a, BY)), vec![(0.0, true)]),
        "closing" => (Node::Closing(Closing::new(a, BY)), vec![(0.0, true)]),
        "offset's shell" => {
            let grown = graph.add(grown)?;
            (Node::Shell(Shell::new(grown, WALL)), vec![(BY, true), (BY - WALL, false)])
        }
        "offset's offset" => {
            let grown = graph.add(grown)?;
            (Node::Offset(Offset::new(grown, BY)), vec![(2.0 * BY, true)])
        }
        "block less offset" => {
            let grown = graph.add(grown)?;
            let square = vec![[-9.1, -9.1], [9.1, -9.1], [9.1, 9.1], [-9.1, 9.1]];
            let block = graph.add(Node::Extrusion(Extrusion::new(square, -0.93, 5.13)))?;
            (Node::Difference(Difference::new(block, grown)), vec![(BY, false)])
        }
        "cut block's offset" => {
            let grown = graph.add(grown)?;
            let square = vec![[-9.1, -9.1], [9.1, -9.1], [9.1, 9.1], [-9.1, 9.1]];
            let block = graph.add(Node::Extrusion(Extrusion::new(square, -3.93, 9.13)))?;
            let cut = graph.add(Node::Difference(Difference::new(block, grown)))?;
            (Node::Offset(Offset::new(cut, 0.23)), vec![(BY - 0.23, false)])
        }
        _ => return Err(how.into()),
    };
    Ok((graph.add(node)?, faces))
}

/// The surfaces made by moving a solid's take the solid's normal at the point's own nearest
/// point on it, through one mesh or two, turned where the shape is taken out or hollowed: a
/// torus, its field a distance, and a lofted cone, its field not one, against their closed
/// forms. By the meshes' nearest points alone they lay up to 0.26 rad off (2026-12-28).
#[test]
fn a_moved_surface_s_normal_is_its_solid_s_at_the_foot() -> Result<(), BoxError> {
    let solids: [(&str, Made, Known); 2] =
        [("torus", torus, out_of_torus), ("cone", cone, out_of_cone)];
    for (name, solid, known) in solids {
        for how in [
            "offset",
            "inset",
            "shell",
            "opening",
            "closing",
            "offset's shell",
            "offset's offset",
            "block less offset",
            "cut block's offset",
        ] {
            // A mesh of a mesh of the cone takes long, and one shape of it tells the search
            // on its own field from the torus's.
            if name == "cone" && !["offset", "shell", "offset's shell"].contains(&how) {
                continue;
            }
            let mut graph = Graph::new(Unit::Millimetre);
            let a = solid(&mut graph)?;
            let (root, faces) = made(&mut graph, a, how)?;
            let mut checked = vec![0; faces.len()];
            for (p, normal, group) in crossings(&graph, root, 0.5)? {
                let Some((out, d)) = known(p).filter(|_| !group.starts_with("extrusion")) else {
                    continue;
                };
                // The surface the crossing lies on, within the meshes' error of its place.
                let near = |f: &&(usize, &(f64, bool))| (f.1.0 - d).abs() < 0.2;
                let faces: Vec<_> = faces.iter().enumerate().collect();
                let (k, (_, outward)) = faces.iter().find(near).ok_or("on no surface")?;
                let want = if *outward { out } else { out.map(|c| -c) };
                let off = angle(normal, want);
                assert!(off <= NORMAL, "{name} {how}: {off} rad off at {p:?}, {group}");
                checked[*k] += 1;
            }
            assert!(checked.iter().all(|n| *n > 200), "{name} {how}: {checked:?} checked");
        }
    }
    Ok(())
}

/// A fillet between the lofted cone, redistanced from its mesh, and a slab has the rolling
/// ball's normal: with a and b the distances to the two and R the radius, along
/// (R − a)∇a + (R − b)∇b, each in closed form.
#[test]
fn a_fillet_s_normal_is_by_its_operands_feet() -> Result<(), BoxError> {
    const R: f64 = 0.75;
    let (below, above) = (2.93, 3.53);
    let mut graph = Graph::new(Unit::Millimetre);
    let a = cone(&mut graph)?;
    let square = vec![[-7.1, -7.1], [7.1, -7.1], [7.1, 7.1], [-7.1, 7.1]];
    let slab = graph.add(Node::Extrusion(Extrusion::new(square, below, above)))?;
    let root = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, slab, R)))?;
    let mut checked = 0;
    for (p, normal, group) in crossings(&graph, root, 0.5)? {
        let Some((out, d)) = out_of_cone(p).filter(|_| group.contains("fillet")) else {
            continue;
        };
        let (b, up) = if p[2] > above { (p[2] - above, 1.0) } else { (below - p[2], -1.0) };
        let want = [0.0, 0.0, up * (R - b)];
        let want = [0, 1, 2].map(|i| want[i] + (R - d) * out[i]);
        let off = angle(normal, want);
        assert!(off <= NORMAL, "{off} rad off at {p:?}");
        checked += 1;
    }
    assert!(checked > 50, "{checked} normals checked");
    Ok(())
}

/// A blade between two paths on discs at z = 0 and 3, θ = k m′, ρ = 1.5 e^{m′} from 1.5 to
/// 6: each path's slope k, so that the surface is skewed.
const SLOPES: [f64; 2] = [0.2, 0.9];
const HEIGHT: f64 = 3.0;
/// The blade's thickness from its start to its end.
const THICK: [f64; 2] = [0.43, 1.21];

/// The surface at (`s`, `t`), and its derivative by t: m′ = t ln 4.
fn ruled(s: f64, t: f64) -> ([f64; 3], [f64; 3]) {
    let l = 2.0 * LN_2;
    let (mut point, mut rate) = ([0.0, 0.0, HEIGHT * s], [0.0; 3]);
    for (k, w) in SLOPES.into_iter().zip([1.0 - s, s]) {
        let (rho, (sin, cos)) = (1.5 * (l * t).exp(), (k * l * t).sin_cos());
        point = [point[0] + w * rho * cos, point[1] + w * rho * sin, point[2]];
        rate[0] += w * l * rho * (cos - k * sin);
        rate[1] += w * l * rho * (sin + k * cos);
    }
    (point, rate)
}

/// The nearest s to `p` on the ruling at `t`, not held within it, and (S − p)·S_t there.
fn slope(p: [f64; 3], t: f64) -> (f64, f64) {
    let (a, b) = (ruled(0.0, t).0, ruled(1.0, t).0);
    let dot = |f: &dyn Fn(usize) -> f64| (0..3).map(f).sum::<f64>();
    let s = dot(&|i| (p[i] - a[i]) * (b[i] - a[i])) / dot(&|i| (b[i] - a[i]).powi(2));
    let (point, rate) = ruled(s, t);
    (s, dot(&|i| (point[i] - p[i]) * rate[i]))
}

/// The surface's nearest (s, t) to `p` by bisection of [`slope`] about `near`, or none where
/// it has no root there.
fn nearest(p: [f64; 3], near: f64) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (near - 0.02, near + 0.02);
    (slope(p, lo).1 < 0.0 && slope(p, hi).1 > 0.0).then_some(())?;
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if slope(p, mid).1 < 0.0 { lo = mid } else { hi = mid }
    }
    Some((slope(p, lo).0, lo))
}

/// A skewed blade thickened unevenly has the normal of its definition, d − τ(t*)/2: the way
/// from its nearest point, less half the thickness's change by t* times t*'s gradient, here
/// by differences of a nearest point found by bisection.
#[test]
fn a_skewed_blade_s_normal_is_its_definition_s() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut paths = Vec::new();
    for (z, k) in [0.0, HEIGHT].into_iter().zip(SLOPES) {
        let l = 2.0 * LN_2;
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [l, k * l]])))?;
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::linear(THICK[0], THICK[1])))?;
    let root = graph.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?;
    let (mut checked, mut changed) = (0, 0.0_f64);
    for (p, normal, group) in crossings(&graph, root, 0.25)? {
        // The start of the bisection: the least distance of 200 rulings.
        let far = |t: f64| (0..3).map(|i| (ruled(slope(p, t).0, t).0[i] - p[i]).powi(2)).sum();
        let start = (1..200).map(|k| f64::from(k) / 200.0);
        let start = start.min_by(|a, b| f64::total_cmp(&far(*a), &far(*b))).unwrap_or(0.5);
        let Some((s, t)) = nearest(p, start) else { continue };
        if !group.contains("side") || !(0.05..0.95).contains(&s) || !(0.05..0.95).contains(&t) {
            continue;
        }
        let foot = ruled(s, t).0;
        let away = [0, 1, 2].map(|i| p[i] - foot[i]);
        let d = away.iter().map(|c| c * c).sum::<f64>().sqrt();
        let moved = |i: usize, by: f64| {
            let mut q = p;
            q[i] += by;
            nearest(q, t).map_or(f64::NAN, |n| n.1)
        };
        let change = 0.5 * (THICK[1] - THICK[0]);
        let want =
            [0, 1, 2].map(|i| away[i] / d - change * (moved(i, 1e-5) - moved(i, -1e-5)) / 2e-5);
        let off = angle(normal, want);
        assert!(off <= NORMAL, "{off} rad off at {p:?}, s {s}, t {t}");
        changed = changed.max(angle(away, want));
        checked += 1;
    }
    assert!(checked > 500, "{checked} normals checked");
    assert!(changed > 0.05, "the thickness's change turns a normal by {changed} rad at most");
    Ok(())
}

/// The outward normals, in its plane, of the edges of `polygon` passing within 10⁻⁶ of `q`.
fn edges(polygon: &[[f64; 2]], q: [f64; 2]) -> Vec<[f64; 2]> {
    let next = |k: usize| polygon[(k + 1) % polygon.len()];
    let area: f64 =
        polygon.iter().enumerate().map(|(k, a)| a[0] * next(k)[1] - a[1] * next(k)[0]).sum();
    let mut out = Vec::new();
    for (k, a) in polygon.iter().enumerate() {
        let e = [next(k)[0] - a[0], next(k)[1] - a[1]];
        let w = [q[0] - a[0], q[1] - a[1]];
        let t = ((w[0] * e[0] + w[1] * e[1]) / e[0].hypot(e[1]).powi(2)).clamp(0.0, 1.0);
        if (w[0] - t * e[0]).hypot(w[1] - t * e[1]) <= 1e-6 {
            let l = e[0].hypot(e[1]) * area.signum();
            out.push([e[1] / l, -e[0] / l]);
        }
    }
    out
}

/// Whole-number triangles and quadrilaterals, whose corners and edges lie on the lattice, have
/// Hermite data extruded and turned, where `EvalError::NoNormal` refused some, and a crossing
/// where one face alone passes has that face's normal (Q48).
#[test]
fn a_whole_number_profile_has_its_normals() -> Result<(), BoxError> {
    let mut seed = 7_u64;
    let mut whole = |low: f64, wide: u64| -> Result<f64, BoxError> {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        Ok(low + f64::from(u32::try_from((seed >> 33) % wide)?))
    };
    let (mut shapes, mut alone, mut met) = ([0, 0], 0, 0);
    while shapes[0] < 60 {
        let mut polygon = Vec::new();
        for _ in 0..3 + shapes[0] % 2 {
            polygon.push([whole(1.0, 8)?, whole(-4.0, 9)?]);
        }
        let mut graph = Graph::new(Unit::Millimetre);
        // A polygon crossing itself is no profile.
        let Ok(extruded) = graph.add(Node::Extrusion(Extrusion::new(polygon.clone(), 0.0, 2.0)))
        else {
            continue;
        };
        let turned =
            graph.add(Node::Revolution(Revolution::of(Profile::Polygon(polygon.clone()))))?;
        for (k, root) in [extruded, turned].into_iter().enumerate() {
            let found =
                crossings(&graph, root, 0.5).map_err(|e| format!("{polygon:?}, {k}: {e}"))?;
            shapes[k] += 1;
            for ([x, y, z], normal, _) in found {
                let (rho, mut faces) = (x.hypot(y), Vec::new());
                if k == 0 {
                    faces.extend(edges(&polygon, [x, y]).into_iter().map(|[a, b]| [a, b, 0.0]));
                    faces.extend((z.abs() <= 1e-6).then_some([0.0, 0.0, -1.0]));
                    faces.extend(((z - 2.0).abs() <= 1e-6).then_some([0.0, 0.0, 1.0]));
                } else {
                    let turn = |[a, b]: [f64; 2]| [a * x / rho, a * y / rho, b];
                    faces.extend(edges(&polygon, [rho, z]).into_iter().map(turn));
                }
                if let [face] = faces[..] {
                    let off = angle(normal, face);
                    assert!(off <= NORMAL, "{polygon:?}, {k}: {off} rad off at {:?}", [x, y, z]);
                    alone += 1;
                } else {
                    met += 1;
                }
            }
        }
    }
    assert!(alone > 10_000 && met > 100, "{alone} on one face, {met} where faces meet");
    Ok(())
}
