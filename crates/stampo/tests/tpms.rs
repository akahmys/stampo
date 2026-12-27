//! TPMS sheets (ARCHITECTURE.md §5.1, ADR-0033) against their surfaces worked out another
//! way (TESTING.md T8): the gyroid, Schwarz P and the diamond of period 10 mm, and Schwarz P
//! of period 20 mm, cut by the cube from 0 to 10 mm, at a voxel of 0.5 mm.
//!
//! - **The wall.** Where the sheet's value changes sign between face neighbours inside the
//!   cube and decides both ends, the crossing's distance to the surface f = 0 is half the
//!   thickness within 0.06 mm. The distance is found by projecting the crossing onto the
//!   field written here, not from a mesh. Measured as this test was planned (2026-11-07),
//!   the way not taken, the field scaled by k√3, makes the gyroid's wall at T = 1 up to
//!   0.6313 mm half thick, the nearest of the four to the tolerance; the mid-surface's
//!   distance makes the diamond's from 0.4635 to 0.5439 mm, the farthest.
//! - **The values.** Where the sheet decides a voxel inside the cube and its value lies
//!   within the band, it is the distance from the voxel's centre to the surface less half
//!   the thickness, within the same 0.06 mm: the diamond's, the farthest, 0.0542 off when
//!   this check was added. Schwarz P of period 20 mm and 4 mm thick has voxels farther
//!   from its surface than the mesh's false surface where g's leaves end would be, were
//!   they to end at the cube's regions: without the margin past them its values fail here
//!   (2026-11-07). At a period of 10 mm and up to 8 mm thick no value inside a cube changed
//!   without the margin.
//! - **The body.** Outside the cube no voxel is inside, although the surface crosses the
//!   band outside it.
//! - **Hermite data** (ADR-0020). Each crossing's normal points from the edge's inside end
//!   to its outside end. A crossing the sheet decides is in the group `tpms<node>:side +`
//!   where f ≥ 0 there, `side −` where f < 0; it lies half the thickness from the surface,
//!   within the wall's tolerance; and its normal is the sheet's as defined: the line back
//!   along it from the crossing meets the surface, found here by Newton's method along that
//!   line, at a point whose own normal is the crossing's within 10⁻⁶ rad. The check holds
//!   only for the direction to the surface's nearest point; the mesh's own direction was up
//!   to 0.24 rad off, the surface's normal at the mesh's nearest point up to 0.066 rad
//!   (2026-11-07). The cube's crossings are its faces'. The SDF is the same bytes with
//!   Hermite data asked for and without, and both the same at one thread and four.
//! - **Placed.** Two copies of a transformed sheet, transformed again: at each voxel and
//!   crossing the sheet decides, mapped back by turns about the axes written here, the
//!   values, the wall and the normals are the surface's as above, times the scale.

/// What the tests share.
pub mod common;

use std::error::Error;
use std::f64::consts::TAU;

use brodo::cache::{WriteOptions, to_bytes};
use brodo::tree::Axis;
use stampo::{Sdf, Settings, Unit, evaluate};
use stampo_param::{
    CircularPattern, Cylinder, Difference, Extrusion, Graph, Node, NodeId, Tpms, TpmsKind,
    Transform,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;
/// The cube's edge, and its voxels along each axis.
const SIDE: f64 = 10.0;
const VOXELS: i32 = 20;
/// How far the wall's half may lie from half the thickness, in mm.
const TOLERANCE: f64 = 0.06;

/// A sheet: its surface, period and thickness.
#[derive(Clone, Copy, Debug)]
struct Case {
    kind: TpmsKind,
    period: f64,
    thickness: f64,
}

const fn case(kind: TpmsKind, period: f64, thickness: f64) -> Case {
    Case { kind, period, thickness }
}

/// The sheet `c` in the cube.
fn sheet(c: Case) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let square = vec![[0.0, 0.0], [SIDE, 0.0], [SIDE, SIDE], [0.0, SIDE]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, SIDE)))?;
    let root = graph.add(Node::Tpms(Tpms::new(c.kind, cube, c.period, c.thickness)))?;
    Ok((graph, root))
}

/// f and its gradient at `p` for the sheet `c`, f's argument 2π p / period.
fn field(c: Case, p: [f64; 3]) -> (f64, [f64; 3]) {
    let k = TAU / c.period;
    let [x, y, z] = p.map(|c| c * k);
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    let (v, g) = match c.kind {
        TpmsKind::Gyroid => (
            sx * cy + sy * cz + sz * cx,
            [cx * cy - sz * sx, -sx * sy + cy * cz, -sy * sz + cz * cx],
        ),
        TpmsKind::SchwarzP => (cx + cy + cz, [-sx, -sy, -sz]),
        TpmsKind::Diamond => (
            sx * sy * sz + sx * cy * cz + cx * sy * cz + cx * cy * sz,
            [
                cx * sy * sz + cx * cy * cz - sx * sy * cz - sx * cy * sz,
                sx * cy * sz - sx * sy * cz + cx * cy * cz - cx * sy * sz,
                sx * sy * cz - sx * cy * sz - cx * sy * sz + cx * cy * cz,
            ],
        ),
    };
    (v, g.map(|c| c * k))
}

/// The distance from `q` to f's zero set: see [`surface_foot`].
fn surface_distance(c: Case, q: [f64; 3]) -> f64 {
    distance(q, surface_foot(c, q))
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// The point of f's zero set nearest `q`: the nearest of the feet found from `q` and from
/// six points half a voxel from it along the axes. Each foot lies on the surface, so none is
/// nearer than the surface's nearest point.
fn surface_foot(c: Case, q: [f64; 3]) -> [f64; 3] {
    let mut starts = vec![q];
    for axis in 0..3 {
        for step in [-0.5 * H, 0.5 * H] {
            let mut s = q;
            s[axis] += step;
            starts.push(s);
        }
    }
    let feet = starts.into_iter().map(|s| foot(c, q, s));
    feet.min_by(|a, b| distance(q, *a).total_cmp(&distance(q, *b))).unwrap_or(q)
}

/// A foot of `q` on f's zero set, by alternating projections from `start`: onto the
/// surface along the gradient, then along it towards the point whose normal passes through
/// `q`.
fn foot(c: Case, q: [f64; 3], start: [f64; 3]) -> [f64; 3] {
    let mut x = start;
    for _ in 0..200 {
        for _ in 0..4 {
            let (v, g) = field(c, x);
            let gg: f64 = g.iter().map(|c| c * c).sum();
            x = [0, 1, 2].map(|a| x[a] - v * g[a] / gg);
        }
        let (_, g) = field(c, x);
        let norm = g.iter().map(|c| c * c).sum::<f64>().sqrt();
        let n = g.map(|c| c / norm);
        let d: [f64; 3] = [0, 1, 2].map(|a| q[a] - x[a]);
        let along: f64 = (0..3).map(|a| d[a] * n[a]).sum();
        let step = [0, 1, 2].map(|a| 0.5 * (d[a] - along * n[a]));
        x = [0, 1, 2].map(|a| x[a] + step[a]);
        if step.iter().all(|s| s.abs() < 1e-12) {
            break;
        }
    }
    x
}

fn centre(v: [i32; 3]) -> [f64; 3] {
    common::centre(v, H)
}

/// The cube's signed distance at `p` inside it: less the distance to its nearest face.
fn cube_inside(p: [f64; 3]) -> f64 {
    -p.iter().map(|c| c.min(SIDE - c)).fold(f64::INFINITY, f64::min)
}

fn settings() -> Result<Settings, BoxError> {
    common::settings(H)
}

fn value(sdf: &Sdf, v: [i32; 3]) -> Result<f64, BoxError> {
    Ok(f64::from(sdf.grid.value_at(v)?))
}

/// Decided by the sheet: its value above the cube's, past f32's rounding.
fn sheet_decides(v: [i32; 3], value: f64) -> bool {
    value > cube_inside(centre(v)) + 1e-4
}

/// Checks the value at `a`, if the sheet decides it within the band; whether it did.
fn check_value(sdf: &Sdf, c: Case, a: [i32; 3]) -> Result<bool, BoxError> {
    let here = value(sdf, a)?;
    if !sheet_decides(a, here) || here.abs() >= 3.0 * H - 1e-4 {
        return Ok(false);
    }
    let off = (here - (surface_distance(c, centre(a)) - 0.5 * c.thickness)).abs();
    assert!(off <= TOLERANCE, "{c:?}: the value at {a:?} is {off} off");
    Ok(true)
}

/// Checks the wall where the sheet's value changes sign from `a` to `b`, if it does and
/// decides both; whether it did.
fn check_wall(sdf: &Sdf, c: Case, (a, b): ([i32; 3], [i32; 3])) -> Result<bool, BoxError> {
    let (va, vb) = (value(sdf, a)?, value(sdf, b)?);
    if (va < 0.0) == (vb < 0.0) || !sheet_decides(a, va) || !sheet_decides(b, vb) {
        return Ok(false);
    }
    let t = va / (va - vb);
    let (pa, pb) = (centre(a), centre(b));
    let q = [0, 1, 2].map(|i| pa[i] + t * (pb[i] - pa[i]));
    let off = (surface_distance(c, q) - 0.5 * c.thickness).abs();
    assert!(off <= TOLERANCE, "{c:?}: the wall at {q:?} is {off} off");
    Ok(true)
}

#[test]
fn a_sheet_s_wall_is_its_thickness() -> Result<(), BoxError> {
    for c in [
        case(TpmsKind::Gyroid, 10.0, 1.0),
        case(TpmsKind::SchwarzP, 10.0, 1.0),
        case(TpmsKind::Diamond, 10.0, 1.0),
        case(TpmsKind::SchwarzP, 10.0, 2.0),
        case(TpmsKind::SchwarzP, 20.0, 4.0),
    ] {
        let (graph, root) = sheet(c)?;
        let sdf = evaluate(&graph, root, &settings()?)?;
        let (mut crossings, mut valued) = (0_usize, 0_usize);
        for z in 0..VOXELS {
            for y in 0..VOXELS {
                for x in 0..VOXELS {
                    let a = [x, y, z];
                    valued += usize::from(check_value(&sdf, c, a)?);
                    for axis in 0..3 {
                        let mut b = a;
                        b[axis] += 1;
                        if b[axis] < VOXELS {
                            crossings += usize::from(check_wall(&sdf, c, (a, b))?);
                        }
                    }
                }
            }
        }
        assert!(crossings > 0 && valued > 0, "{c:?}: no crossing or value to measure");
    }
    Ok(())
}

#[test]
fn the_sheet_stays_within_its_body() -> Result<(), BoxError> {
    let c = case(TpmsKind::Gyroid, 10.0, 1.0);
    let (graph, root) = sheet(c)?;
    let sdf = evaluate(&graph, root, &settings()?)?;
    let band = 3;
    let (mut outside, mut surface_crossed) = (0_usize, false);
    for z in -band..VOXELS + band {
        for y in -band..VOXELS + band {
            for x in -band..VOXELS + band {
                let v = [x, y, z];
                if v.iter().all(|i| (0..VOXELS).contains(i)) {
                    continue;
                }
                outside += 1;
                let here = value(&sdf, v)?;
                assert!(here >= 0.0, "voxel {v:?}, outside the cube, is inside: {here}");
                let mut w = v;
                w[0] += 1;
                let (fv, fw) = (field(c, centre(v)).0, field(c, centre(w)).0);
                surface_crossed |= (fv < 0.0) != (fw < 0.0);
            }
        }
    }
    assert!(outside > 0 && surface_crossed, "the surface does not cross the band outside");
    Ok(())
}

/// How far a sheet's normal may be from the surface's where the line back along it meets
/// the surface, in rad: its f32 components' rounding, measured up to 4.5 × 10⁻⁸ (2026-11-07).
const NORMAL_ANGLE: f64 = 1e-6;

fn hermite_settings() -> Result<Settings, BoxError> {
    Ok(settings()?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?)
}

/// The angle between `a` and `b`, by the arctangent of their cross and dot products: the
/// arccosine of the dot product alone loses half its digits near 0, and an f32 normal's
/// length differs from 1 by its rounding.
fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let sine = cross.iter().map(|c| c * c).sum::<f64>().sqrt();
    sine.atan2((0..3).map(|i| a[i] * b[i]).sum::<f64>())
}

/// One crossing of a set: its edge's lower end and axis, whether that end is inside, its
/// point, normal and group's name.
struct Crossing<'s> {
    v: [i32; 3],
    axis: usize,
    inside: bool,
    point: [f64; 3],
    normal: [f64; 3],
    group: &'s str,
}

/// Every crossing of `set`.
fn crossings(set: &brodo::hermite::Hermite) -> Result<Vec<Crossing<'_>>, BoxError> {
    let (t, names, mut out) = (set.topology(), set.group_names(), Vec::new());
    for (axis, a) in Axis::ALL.into_iter().enumerate() {
        for n in t.leaf_numbers() {
            for (k, v) in t.leaf_voxels(n)?.enumerate() {
                let Some(c) = set.crossings().get(n, a, k) else {
                    continue;
                };
                if c.group == 0 {
                    continue;
                }
                let mut point = v.map(|i| f64::from(i) * H);
                point[axis] += f64::from(c.fraction) * H;
                let group = names.get(usize::try_from(c.group)?).ok_or("no group")?;
                let inside = set.signs().value_at(t, v)? == 1;
                let normal = c.normal.map(f64::from);
                out.push(Crossing { v, axis, inside, point, normal, group });
            }
        }
    }
    Ok(out)
}

/// Checks a crossing the sheet `c` decides: its side, its distance and its normal.
fn check_sheet_crossing(c: Case, x: &Crossing<'_>, side: &str) {
    check_side_and_wall(c, x, side);
    let p = x.point;
    let off = grazing(c, x).map_or_else(|| normal_off(c, x), |want| angle(x.normal, want));
    assert!(off <= NORMAL_ANGLE, "{c:?}: the normal at {p:?} is {off} rad off the surface's");
}

/// The normal of a crossing whose edge grazes the sheet: where the surface's points against
/// the edge's change of sign, the crossing lying off it by the mesh's error, the surface's
/// with its component along the edge taken out (ADR-0020).
fn grazing(c: Case, x: &Crossing<'_>) -> Option<[f64; 3]> {
    let (p, foot) = (x.point, surface_foot(c, x.point));
    let mut out = [0, 1, 2].map(|i| (p[i] - foot[i]) / distance(p, foot));
    let along = if x.inside { out[x.axis] } else { -out[x.axis] };
    out[x.axis] = 0.0;
    (along < -1e-9).then_some(out)
}

/// Checks the side and the distance of a crossing the sheet `c` decides.
fn check_side_and_wall(c: Case, x: &Crossing<'_>, side: &str) {
    let p = x.point;
    let positive = field(c, p).0 >= 0.0;
    assert_eq!(side, if positive { "side +" } else { "side −" }, "{c:?}: at {p:?}");
    let off = (surface_distance(c, p) - 0.5 * c.thickness).abs();
    assert!(off <= TOLERANCE, "{c:?}: the crossing at {p:?} is {off} off");
}

/// The angle between a crossing's normal and the surface's where the line back along it
/// meets the surface, nearest half the thickness; infinite where it meets none.
fn normal_off(c: Case, x: &Crossing<'_>) -> f64 {
    let (p, n) = (x.point, x.normal);
    let mut s = 0.5 * c.thickness;
    for _ in 0..50 {
        let at = [0, 1, 2].map(|i| p[i] - s * n[i]);
        let (f, g) = field(c, at);
        let slope: f64 = -(0..3).map(|i| g[i] * n[i]).sum::<f64>();
        s -= f / slope;
    }
    let foot = [0, 1, 2].map(|i| p[i] - s * n[i]);
    let (f, g) = field(c, foot);
    let length = g.iter().map(|a| a * a).sum::<f64>().sqrt();
    if !(s > 0.0 && f.abs() < 1e-9 * length) {
        return f64::INFINITY;
    }
    let outward: f64 = (0..3).map(|i| n[i] * g[i]).sum();
    angle(n, g.map(|a| a / length * outward.signum()))
}

/// A cylinder less a sheet nearly as thick as its half period, whose sides meet in edges,
/// has its Hermite data, each normal pointing the way its edge's signs change, where
/// `EvalError::NoNormal` refused it.
#[test]
fn a_sheet_s_edges_have_normals() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let square = vec![[-3.1, -3.1], [3.1, -3.1], [3.1, 3.1], [-3.1, 3.1]];
    let body = graph.add(Node::Extrusion(Extrusion::new(square, -3.1, 3.1)))?;
    let sheet = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 4.0, 1.23)))?;
    let rod = graph.add(Node::Cylinder(Cylinder::new(3.0, -3.0, 3.0)))?;
    let root = graph.add(Node::Difference(Difference::new(rod, sheet)))?;
    let settings = Settings::new(0.25, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let set = evaluate(&graph, root, &settings)?.hermite.ok_or("no Hermite data")?;
    let mut checked = 0;
    for x in crossings(&set)? {
        let along = if x.inside { x.normal[x.axis] } else { -x.normal[x.axis] };
        assert!(along >= 0.0, "the normal at {:?} {} points inwards", x.v, x.axis);
        checked += usize::from(x.group.starts_with("tpms"));
    }
    assert!(checked > 100, "{checked} crossings on the sheet");
    Ok(())
}

#[test]
fn a_sheet_s_hermite_data_is_its_surface_s() -> Result<(), BoxError> {
    for c in [
        case(TpmsKind::Gyroid, 10.0, 1.0),
        case(TpmsKind::SchwarzP, 10.0, 1.0),
        case(TpmsKind::Diamond, 10.0, 1.0),
        case(TpmsKind::SchwarzP, 20.0, 4.0),
        // A period the voxel does not divide, whose nodes lie off the lattice.
        case(TpmsKind::Gyroid, 10.37, 0.6),
    ] {
        let (graph, root) = sheet(c)?;
        let sdf = evaluate(&graph, root, &hermite_settings()?)?;
        let set = sdf.hermite.ok_or("no Hermite data")?;
        let (mut on_cube, mut on_sheet) = (0_usize, 0_usize);
        let sheet_group = format!("tpms{root}:");
        for x in crossings(&set)? {
            let along = if x.inside { x.normal[x.axis] } else { -x.normal[x.axis] };
            assert!(along >= 0.0, "{c:?}: the normal at {:?} {} points inwards", x.v, x.axis);
            if let Some(side) = x.group.strip_prefix(&sheet_group) {
                on_sheet += 1;
                check_sheet_crossing(c, &x, side);
            } else {
                assert!(x.group.starts_with("extrusion"), "{c:?}: group {}", x.group);
                on_cube += 1;
            }
        }
        assert!(
            on_cube > 0 && on_sheet > 0,
            "{c:?}: {on_cube} on the cube, {on_sheet} on the sheet"
        );
    }
    Ok(())
}

/// The scales of [`placed`]'s two transforms together.
const SCALE: f64 = 0.8 * 1.6;

/// The sheet `c` in the cube, scaled by 0.8, mirrored in x = 0, turned about x by 0.7 and
/// moved, twice about z half a turn apart, then scaled by 1.6, turned about y by 0.4 and
/// moved: the copies lie either side of a plane through the pattern's axis.
fn placed(c: Case) -> Result<(Graph, NodeId, NodeId), BoxError> {
    let (mut graph, sheet) = sheet(c)?;
    let inner = Transform::new(sheet).scaled(0.8).mirrored([1.0, 0.0, 0.0]);
    let inner = inner.turned([1.0, 0.0, 0.0], 0.7).moved([9.3, -4.0, 2.0]);
    let inner = graph.add(Node::Transform(inner))?;
    let two = graph.add(Node::CircularPattern(CircularPattern::new(inner, 2)))?;
    let outer = Transform::new(two).scaled(1.6).turned([0.0, 1.0, 0.0], 0.4);
    let root = graph.add(Node::Transform(outer.moved([1.3, -2.1, 0.7])))?;
    Ok((graph, sheet, root))
}

/// `p` mapped back into the cube's frame of the copy on whose side it lies, and `n`, a
/// direction at it, turned back.
fn back(p: [f64; 3], n: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let about_y = |[x, y, z]: [f64; 3]| {
        let (s, c) = 0.4_f64.sin_cos();
        [c * x - s * z, y, s * x + c * z]
    };
    let about_x = |[x, y, z]: [f64; 3]| {
        let (s, c) = 0.7_f64.sin_cos();
        [x, c * y + s * z, c * z - s * y]
    };
    let q = about_y([p[0] - 1.3, p[1] + 2.1, p[2] - 0.7]).map(|e| e / 1.6);
    let side = q[0].signum();
    let copy = |[x, y, z]: [f64; 3]| [side * x, side * y, z];
    let [x, y, z] = copy(q);
    let q = about_x([x - 9.3, y + 4.0, z - 2.0]).map(|e| e / 0.8);
    let m = about_x(copy(about_y(n)));
    ([-q[0], q[1], q[2]], [-m[0], m[1], m[2]])
}

#[test]
fn a_placed_sheet_is_its_surface_placed() -> Result<(), BoxError> {
    for c in [case(TpmsKind::Gyroid, 10.0, 1.0), case(TpmsKind::SchwarzP, 20.0, 4.0)] {
        let (graph, sheet, root) = placed(c)?;
        let sdf = evaluate(&graph, root, &hermite_settings()?)?;
        let (mut valued, t) = ([0_usize; 2], sdf.grid.topology());
        for n in t.leaf_numbers() {
            for (v, value) in t.leaf_voxels(n)?.zip(sdf.grid.field().leaf(t, n)?) {
                let (here, (p, _)) = (f64::from(*value), back(centre(v), [0.0; 3]));
                let decided = here > SCALE * cube_inside(p) + 1e-4;
                if cube_inside(p) >= 0.0 || !decided || here.abs() >= 3.0 * H - 1e-4 {
                    continue;
                }
                let off = (here / SCALE - (surface_distance(c, p) - 0.5 * c.thickness)).abs();
                assert!(off <= TOLERANCE, "{c:?}: the value at {v:?} is {off} off");
                valued[usize::from(centre(v)[0] < 1.3)] += 1;
            }
        }
        assert!(valued.iter().all(|n| *n > 1000), "{c:?}: {valued:?} values on the copies");
        let set = sdf.hermite.ok_or("no Hermite data")?;
        let (mut on_sheet, mut off) = (0_usize, 0_usize);
        for x in crossings(&set)? {
            let Some((_, side)) = x.group.split_once(&format!("tpms{sheet}:")) else { continue };
            let (point, normal) = back(x.point, x.normal);
            let local = Crossing { point, normal, ..x };
            check_side_and_wall(c, &local, side);
            off += usize::from(normal_off(c, &local) > NORMAL_ANGLE);
            on_sheet += 1;
        }
        // Unplaced sheets have such normals too, at most 6 of 3567 at five periods off the
        // lattice (2026-12-27): 7 of 15154 here on the gyroid, by up to 0.155 rad.
        assert!(on_sheet > 1000 && 1000 * off <= on_sheet, "{c:?}: {off} of {on_sheet} off");
    }
    Ok(())
}

/// The gyroid of period 100 and thickness 10 in a cube of 100 scaled by 0.1 is the gyroid of
/// period 10 and thickness 1 in the cube, at every voxel of its leaves within 1e-5: its field
/// is scaled before it is meshed, whose clamping at the band would move the mesh.
#[test]
fn a_sheet_scaled_down_is_the_smaller_sheet() -> Result<(), BoxError> {
    let c = case(TpmsKind::Gyroid, 10.0, 1.0);
    let (small, root) = sheet(c)?;
    let want = evaluate(&small, root, &settings()?)?;
    let mut graph = Graph::new(Unit::Millimetre);
    let side = 10.0 * SIDE;
    let square = vec![[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, side)))?;
    let large = graph.add(Node::Tpms(Tpms::new(c.kind, cube, 100.0, 10.0)))?;
    let root = graph.add(Node::Transform(Transform::new(large).scaled(0.1)))?;
    let got = evaluate(&graph, root, &settings()?)?;
    let (t, mut inside) = (want.grid.topology(), 0_usize);
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            let (a, b) = (value(&want, v)?, value(&got, v)?);
            assert!((a - b).abs() < 1e-5, "{v:?}: {b} instead of {a}");
            inside += usize::from(a < 0.0);
        }
    }
    assert!(inside > 1000, "{inside} voxels inside");
    Ok(())
}

/// The gyroid's SDF and its Hermite data written as brodo's cache file, made in a pool of
/// `threads` threads; the SDF checked to be the one made without Hermite data.
fn written(threads: usize) -> Result<(Vec<u8>, Vec<u8>), BoxError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    pool.install(|| -> Result<(Vec<u8>, Vec<u8>), BoxError> {
        let (graph, root) = sheet(case(TpmsKind::Gyroid, 10.0, 1.0))?;
        let sdf = evaluate(&graph, root, &hermite_settings()?)?;
        let plain = evaluate(&graph, root, &settings()?)?;
        let frozen = |g: &brodo::grid::Grid<f32>| brodo::frozen::freeze(g.topology(), g.field());
        let bytes = frozen(&sdf.grid)?.as_bytes().to_vec();
        assert_eq!(bytes, frozen(&plain.grid)?.as_bytes(), "the SDF changed");
        let meta = sdf.hermite_meta();
        let set = sdf.hermite.ok_or("no Hermite data")?;
        Ok((to_bytes(&set.entries("set", &meta)?, &WriteOptions::new())?, bytes))
    })
}

#[test]
fn a_sheet_s_bytes_are_the_same_at_any_thread_count() -> Result<(), BoxError> {
    assert_eq!(written(1)?, written(4)?, "the bytes differ with four threads");
    Ok(())
}
