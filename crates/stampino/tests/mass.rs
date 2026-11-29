//! A solid's mass properties from its SDF (ADR-0047) against closed forms worked out apart
//! from the code: volume, centroid and inertia about it by the parallel-axis theorem from
//! each part's textbook formula, a turned part by R I Rᵀ; and the estimate at twice the
//! voxel at least the error, thin plates among them.

/// What the tests share.
pub mod common;

use stampino::mass::{Estimated, Matrix3, estimated};
use stampino::{
    EvalError, MassProperties, Settings, Unit, evaluate, mass_properties, surface_area,
};
use stampino_param::primitives::{cuboid, sphere, torus};
use stampino_param::{
    Cylinder, Graph, Intersection, Node, NodeId, Revolution, Shell, Transform, Union,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// ADR-0047's bounds at a voxel of 1/50 of the largest dimension, shapes without thin
/// walls: volume 0.5 %, the centroid 0.5 % of the size, inertia 1 % in the Frobenius norm.
/// Plain occupancy, the break, errs by 6.4·10⁻³ in the cylinder's volume and 1.0·10⁻² in
/// its centroid at 1/50 (`spikes/q22-mass`), past the first two.
const VOLUME: f64 = 0.005;
const CENTROID: f64 = 0.005;
const INERTIA: f64 = 0.01;
/// The voxels across the largest dimension.
const ACROSS: f64 = 50.0;
/// Off the lattice by these fractions of a voxel.
const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];

const PI: f64 = std::f64::consts::PI;

/// A part's volume, centroid and inertia about its centroid.
#[derive(Clone, Copy)]
struct Part {
    volume: f64,
    centroid: [f64; 3],
    inertia: Matrix3,
}

fn diagonal(d: [f64; 3]) -> Matrix3 {
    [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]
}

/// A box from `lo` to `hi`: V/12 (b² + c², a² + c², a² + b²).
fn block(lo: [f64; 3], hi: [f64; 3]) -> Part {
    let [a, b, c] = [0, 1, 2].map(|i| hi[i] - lo[i]);
    let v = a * b * c;
    Part {
        volume: v,
        centroid: [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i])),
        inertia: diagonal([b * b + c * c, a * a + c * c, a * a + b * b].map(|s| v * s / 12.0)),
    }
}

/// A tube about z of radii `r1` to `r2` from `z1` to `z2`: about z V(r1² + r2²)/2, across
/// V(3(r1² + r2²) + h²)/12.
fn tube(r1: f64, r2: f64, z1: f64, z2: f64) -> Part {
    let h = z2 - z1;
    let v = PI * (r2 * r2 - r1 * r1) * h;
    let s = r1 * r1 + r2 * r2;
    let across = v * (3.0 * s + h * h) / 12.0;
    Part {
        volume: v,
        centroid: [0.0, 0.0, 0.5 * (z1 + z2)],
        inertia: diagonal([across, across, v * s / 2.0]),
    }
}

/// Parts added (`sign` 1) or taken away (−1), by the parallel-axis theorem about the whole's
/// centroid.
fn combined(parts: &[(f64, Part)]) -> Part {
    let volume: f64 = parts.iter().map(|(s, p)| s * p.volume).sum();
    let centroid = [0, 1, 2]
        .map(|i| parts.iter().map(|(s, p)| s * p.volume * p.centroid[i]).sum::<f64>() / volume);
    let mut inertia = [[0.0; 3]; 3];
    for (s, p) in parts {
        let d = [0, 1, 2].map(|i| p.centroid[i] - centroid[i]);
        let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        for i in 0..3 {
            for j in 0..3 {
                let shift = p.volume * (if i == j { dd } else { 0.0 } - d[i] * d[j]);
                inertia[i][j] += s * (p.inertia[i][j] + shift);
            }
        }
    }
    Part { volume, centroid, inertia }
}

/// The rotation by `angle` about `axis`, by Rodrigues' formula.
fn rotation(axis: [f64; 3], angle: f64) -> Matrix3 {
    let n = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let [x, y, z] = axis.map(|a| a / n);
    let (s, c) = angle.sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

/// `p` turned by `r` about the origin, then moved by `m`.
fn placed(p: Part, r: &Matrix3, m: [f64; 3]) -> Part {
    let centroid = [0, 1, 2].map(|i| (0..3).map(|j| r[i][j] * p.centroid[j]).sum::<f64>() + m[i]);
    let mut inertia = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            for a in 0..3 {
                for b in 0..3 {
                    inertia[i][j] += r[i][a] * p.inertia[a][b] * r[j][b];
                }
            }
        }
    }
    Part { centroid, inertia, ..p }
}

type Build = Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>;

/// A fixture: its name, its graph at the origin, its largest dimension, its closed form, a
/// turn, and its thickness in voxels where it is a plate.
struct Fixture {
    name: String,
    build: Build,
    size: f64,
    part: Part,
    turn: Option<([f64; 3], f64)>,
    plate: Option<f64>,
}

const TURN: ([f64; 3], f64) = ([1.0, 2.0, 3.0], 0.7);

/// Every fixture: the smooth ones, the unions, then the boxes and plates.
fn fixtures() -> Vec<Fixture> {
    let mut out = smooth();
    out.extend(unions());
    out.extend(blocks());
    out
}

/// A torus of radii `r` and `a` about z: V = 2π²Ra²; about z V(R² + 3a²/4), across
/// V(R²/2 + 5a²/8).
fn ring(r: f64, a: f64) -> Part {
    let v = 2.0 * PI * PI * r * a * a;
    let across = v * (r * r / 2.0 + 5.0 * a * a / 8.0);
    Part {
        volume: v,
        centroid: [0.0; 3],
        inertia: diagonal([across, across, v * (r * r + 0.75 * a * a)]),
    }
}

/// A cylinder, a sphere, a torus and a hollow cylinder.
fn smooth() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "cylinder".into(),
            build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)),
            size: 2.0,
            part: tube(0.0, 1.0, 0.0, 2.0),
            turn: None,
            plate: None,
        },
        Fixture {
            name: "sphere".into(),
            build: Box::new(|g| Ok(sphere(g, 1.0)?)),
            size: 2.0,
            // 2/5 m r².
            part: Part {
                volume: 4.0 / 3.0 * PI,
                centroid: [0.0; 3],
                inertia: diagonal([0.4 * 4.0 / 3.0 * PI; 3]),
            },
            turn: None,
            plate: None,
        },
        Fixture {
            name: "torus".into(),
            build: Box::new(|g| Ok(torus(g, 1.5, 0.5)?)),
            size: 4.0,
            part: ring(1.5, 0.5),
            turn: None,
            plate: None,
        },
        Fixture {
            name: "hollow cylinder".into(),
            build: Box::new(|g| {
                Ok(g.add(Node::Revolution(Revolution::new(vec![
                    [0.5, 0.0],
                    [1.0, 0.0],
                    [1.0, 2.0],
                    [0.5, 2.0],
                ])))?)
            }),
            size: 2.0,
            part: tube(0.5, 1.0, 0.0, 2.0),
            turn: None,
            plate: None,
        },
    ]
}

/// Two unions with seams: a cylinder standing on a box, and two boxes overlapping in an L.
fn unions() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "boss".into(),
            build: Box::new(|g| {
                let b = cuboid(g, [6.0, 6.0, 2.0])?;
                let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
                let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
                Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
            }),
            size: 6.0,
            part: combined(&[
                (1.0, block([-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])),
                (1.0, tube(0.0, 1.5, 0.0, 3.0)),
            ]),
            turn: None,
            plate: None,
        },
        Fixture {
            name: "L".into(),
            build: Box::new(|g| {
                let a = cuboid(g, [4.0, 2.0, 2.0])?;
                let a = g.add(Node::Transform(Transform::new(a).moved([2.0, 1.0, 1.0])))?;
                let b = cuboid(g, [2.0, 2.0, 4.0])?;
                let b = g.add(Node::Transform(Transform::new(b).moved([1.0, 1.0, 2.0])))?;
                Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
            }),
            size: 4.0,
            part: combined(&[
                (1.0, block([0.0; 3], [4.0, 2.0, 2.0])),
                (1.0, block([0.0; 3], [2.0, 2.0, 4.0])),
                (-1.0, block([0.0; 3], [2.0, 2.0, 2.0])),
            ]),
            turn: None,
            plate: None,
        },
    ]
}

/// A box with sharp edges and plates 0.5 to 8 voxels thick, each along the axes and turned.
fn blocks() -> Vec<Fixture> {
    let mut out = Vec::new();
    for turn in [None, Some(TURN)] {
        out.push(Fixture {
            name: format!("box{}", if turn.is_some() { " turned" } else { "" }),
            build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
            size: 1.0,
            part: block([-0.5, -0.4, -0.3], [0.5, 0.4, 0.3]),
            turn,
            plate: None,
        });
    }
    for k in [0.5, 1.0, 2.0, 4.0, 8.0] {
        let t = k / ACROSS;
        for turn in [None, Some(TURN)] {
            out.push(Fixture {
                name: format!("plate {k} voxels{}", if turn.is_some() { " turned" } else { "" }),
                build: Box::new(move |g| Ok(cuboid(g, [1.0, 1.0, t])?)),
                size: 1.0,
                part: block([-0.5, -0.5, -0.5 * t], [0.5, 0.5, 0.5 * t]),
                turn,
                plate: Some(k),
            });
        }
    }
    out
}

/// A fixture placed off the lattice, its graph and root, its closed form there, its voxel.
fn graph(f: &Fixture) -> Result<(Graph, NodeId, Part, f64), BoxError> {
    let h = f.size / ACROSS;
    let mut g = Graph::new(Unit::Millimetre);
    let mut root = (f.build)(&mut g)?;
    let mut r = diagonal([1.0; 3]);
    if let Some((axis, angle)) = f.turn {
        root = g.add(Node::Transform(Transform::new(root).turned(axis, angle)))?;
        r = rotation(axis, angle);
    }
    let m = OFF.map(|o| o * h);
    root = g.add(Node::Transform(Transform::new(root).moved(m)))?;
    Ok((g, root, placed(f.part, &r, m), h))
}

/// The errors of `got` against `want`: |ΔV|, |Δc|, ‖ΔI‖.
fn absolute(got: &MassProperties, want: &Part) -> [f64; 3] {
    let dc = (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt();
    let di = (0..3)
        .flat_map(|i| (0..3).map(move |j| (i, j)))
        .map(|(i, j)| (got.inertia[i][j] - want.inertia[i][j]).powi(2))
        .sum::<f64>()
        .sqrt();
    [(got.volume - want.volume).abs(), dc, di]
}

fn norm(m: &Matrix3) -> f64 {
    m.iter().flatten().map(|x| x * x).sum::<f64>().sqrt()
}

/// Each fixture's properties with their estimate, and its closed form.
fn measured() -> Result<Vec<(Fixture, Estimated, Part)>, BoxError> {
    let mut out = Vec::new();
    for f in fixtures() {
        let (g, root, want, h) = graph(&f)?;
        // The fixture is what it is meant to be: a plate's thickness the voxels named, a
        // turn orthonormal, the closed form's volume positive.
        if let Some(k) = f.plate {
            assert!(
                ((f.part.volume / h) - k).abs() < 1e-9,
                "{}: {} voxels thick",
                f.name,
                f.part.volume / h
            );
        }
        let r = f.turn.map_or(diagonal([1.0; 3]), |(a, t)| rotation(a, t));
        for i in 0..3 {
            for j in 0..3 {
                let dot: f64 = (0..3).map(|k| r[i][k] * r[j][k]).sum();
                assert!(
                    (dot - if i == j { 1.0 } else { 0.0 }).abs() < 1e-12,
                    "{}: a turn not orthonormal",
                    f.name
                );
            }
        }
        assert!(want.volume > 0.0, "{}", f.name);
        let e = estimated(&g, root, &common::settings(h)?)?;
        out.push((f, e, want));
    }
    Ok(out)
}

#[test]
fn shapes_without_thin_walls_are_within_the_bounds_at_a_fiftieth() -> Result<(), BoxError> {
    for (f, e, want) in measured()? {
        if f.plate.is_some() {
            continue;
        }
        let [dv, dc, di] = absolute(&e.properties, &want);
        let rel = [dv / want.volume, dc / f.size, di / norm(&want.inertia)];
        assert!(rel[0] <= VOLUME, "{}: volume off by {:e}", f.name, rel[0]);
        assert!(rel[1] <= CENTROID, "{}: centroid off by {:e} of the size", f.name, rel[1]);
        assert!(rel[2] <= INERTIA, "{}: inertia off by {:e}", f.name, rel[2]);
    }
    Ok(())
}

#[test]
fn the_estimate_is_at_least_the_error() -> Result<(), BoxError> {
    let mut under = Vec::new();
    for (f, e, want) in measured()? {
        let err = absolute(&e.properties, &want);
        let est = [e.volume, e.centroid, e.inertia];
        for (q, name) in ["volume", "centroid", "inertia"].iter().enumerate() {
            if est[q] < err[q] {
                under.push(format!(
                    "{} {name}: estimate {:e} under the error {:e}",
                    f.name, est[q], err[q]
                ));
            }
        }
    }
    assert!(under.is_empty(), "{}", under.join("\n"));
    Ok(())
}

/// M1's impeller against arris's mass properties over its fused B-rep
/// (`spikes/q22c-m1-reference`, OUTPUT.txt's `M1 fused` line, 2026-11-29): its error there
/// bounded by 1.4·10⁻⁶ in volume, 1.2·10⁻⁶ of the size in the centroid, 1.5·10⁻⁵ in inertia.
#[test]
fn m1_is_within_the_bounds_at_a_millimetre_against_arris() -> Result<(), BoxError> {
    const SIZE: f64 = 80.0;
    let want = Part {
        volume: 20448.460309024,
        centroid: [0.0, 0.0, -0.091202698],
        inertia: diagonal([7390948.849038, 7390948.849038, 14471881.842411]),
    };
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/m1_radial_impeller.json");
    let (g, root) = stampino_param::read(&std::fs::read(path)?)?;
    let e = estimated(&g, root, &common::settings(1.0)?)?;
    let [dv, dc, di] = absolute(&e.properties, &want);
    assert!(dv / want.volume <= VOLUME, "volume off by {:e}", dv / want.volume);
    assert!(dc / SIZE <= CENTROID, "centroid off by {:e}", dc / SIZE);
    assert!(di / norm(&want.inertia) <= INERTIA, "inertia off by {:e}", di / norm(&want.inertia));
    assert!(
        e.volume >= dv && e.centroid >= dc && e.inertia >= di,
        "estimate {e:?} under the errors {dv:e} {dc:e} {di:e}"
    );
    Ok(())
}

/// The box along the axes, its faces on the lattice at a voxel of 1/25 of its size: there its
/// volume at h and at 2h agree to within 10⁻⁹ of the error, which the solid moved by half a
/// voxel shows (`spikes/q22d-estimate`, `fit E1 box 1/25 at [0.0, 0.0, 0.0]`).
#[test]
fn the_estimate_holds_on_the_lattice() -> Result<(), BoxError> {
    let h: f64 = 1.0 / 25.0;
    let mut g = Graph::new(Unit::Millimetre);
    let root = cuboid(&mut g, [1.0, 0.8, 0.6])?;
    let want = block([-0.5, -0.4, -0.3], [0.5, 0.4, 0.3]);
    // The fixture: its faces at ±12.5, ±10 and ±7.5 voxels, a voxel's centre or its edge.
    for half in [0.5_f64, 0.4, 0.3] {
        let at = half / h;
        assert!((at * 2.0 - (at * 2.0).round()).abs() < 1e-9, "a face at {at} voxels");
    }
    let e = estimated(&g, root, &common::settings(h)?)?;
    let [dv, ..] = absolute(&e.properties, &want);
    assert!(dv > 0.0, "the volume is exact here, and the test shows nothing");
    assert!(e.volume >= dv, "estimate {:e} under the error {dv:e} on the lattice", e.volume);
    Ok(())
}

/// The sphere at a voxel of 1/25 of its size, off the lattice: its centroid's error 3.5556
/// times the larger spread, the largest ratio Q22d measured (`spikes/q22d-estimate`, `E2
/// centroid`), which the factor covers.
#[test]
fn the_estimate_holds_on_a_coarse_sphere() -> Result<(), BoxError> {
    let h = 2.0 / 25.0;
    let mut g = Graph::new(Unit::Millimetre);
    let ball = sphere(&mut g, 1.0)?;
    let m = OFF.map(|o| o * h);
    let root = g.add(Node::Transform(Transform::new(ball).moved(m)))?;
    let e = estimated(&g, root, &common::settings(h)?)?;
    let dc = (0..3).map(|i| (e.properties.centroid[i] - m[i]).powi(2)).sum::<f64>().sqrt();
    assert!(
        e.centroid >= dc,
        "estimate {:e} under the error {dc:e} on the coarse sphere",
        e.centroid
    );
    Ok(())
}

#[test]
fn the_estimate_s_properties_are_the_sdf_s() -> Result<(), BoxError> {
    let f = &fixtures()[4];
    let (g, root, _, h) = graph(f)?;
    let settings = common::settings(h)?;
    let e = estimated(&g, root, &settings)?;
    assert_eq!(e.properties, mass_properties(&evaluate(&g, root, &settings)?)?);
    Ok(())
}

#[test]
fn a_solid_holding_nothing_is_refused() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let a = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let b = g.add(Node::Cylinder(Cylinder::new(1.0, 5.0, 6.0)))?;
    let root = g.add(Node::Intersection(Intersection::new(a, b)))?;
    let sdf = evaluate(&g, root, &common::settings(0.1)?)?;
    assert!(matches!(mass_properties(&sdf), Err(EvalError::NoVolume)));
    Ok(())
}

/// Closed-form surface area for each of the eight non-plate Q22 fixtures (TESTING.md T8).
fn closed_form_area(name: &str) -> f64 {
    match name {
        "cylinder" => 6.0 * PI,
        "sphere" => 4.0 * PI,
        "torus" => 4.0 * PI * PI * 1.5 * 0.5,
        "hollow cylinder" => 2.0 * PI * (1.0 - 0.25) + 2.0 * PI * 2.0 * (0.5 + 1.0),
        "boss" => 120.0 + 9.0 * PI,
        "L" => 56.0,
        "box" | "box turned" => 2.0 * (0.8 + 0.6 * 0.8 + 0.6),
        other => panic!("unexpected fixture {other}"),
    }
}

/// ADR-0047's surface-area bound (1 % at 1/50) across all eight non-plate Q22 references
/// placed off the lattice (`spikes/q22b-area`, 2026-11-30).
#[test]
fn surface_area_matches_closed_forms() -> Result<(), BoxError> {
    for f in fixtures().into_iter().filter(|f| f.plate.is_none()) {
        let (g, root, _, h) = graph(&f)?;
        let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &settings)?;
        let got = surface_area(&sdf)?;
        let want = closed_form_area(&f.name);
        let rel = (got - want).abs() / want;
        assert!(rel <= 0.01, "{}: surface_area got {got:.6}, want {want:.6}, rel {rel:e}", f.name);
    }
    Ok(())
}

/// Thin plates of thickness `t/h = 2` (axis-aligned and turned) stay within 1 % of their
/// closed-form area (`spikes/q22b-area`, 2026-11-30).
#[test]
fn surface_area_holds_on_thin_plates() -> Result<(), BoxError> {
    for f in fixtures().into_iter().filter(|f| f.plate.is_some_and(|k| (k - 2.0).abs() < 1e-12)) {
        let (g, root, _, h) = graph(&f)?;
        let t = 2.0 / ACROSS;
        let want = 2.0 * (1.0 + 2.0 * t);
        let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &settings)?;
        let got = surface_area(&sdf)?;
        let rel = (got - want).abs() / want;
        assert!(rel <= 0.01, "{}: surface_area got {got:.6}, want {want:.6}, rel {rel:e}", f.name);
    }
    Ok(())
}

/// An `SdfOnly` hollowed cube (`Node::Shell` of a 2 × 2 × 2 box, wall 0.25) has closed-form
/// area `6 · 2² + 6 · 1.5² = 37.5`; `surface_area` matches within 1 % at `1/50`.
#[test]
fn surface_area_of_a_shell() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let outer = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let root = g.add(Node::Shell(Shell::new(outer, 0.25)))?;
    let h = 2.0 / ACROSS;
    let m = OFF.map(|o| o * h);
    let root = g.add(Node::Transform(Transform::new(root).moved(m)))?;
    let settings = common::settings(h)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    let got = surface_area(&sdf)?;
    let want = 6.0 * 4.0 + 6.0 * 2.25;
    let rel = (got - want).abs() / want;
    assert!(rel <= 0.01, "shell surface_area got {got:.6}, want {want:.6}, rel {rel:e}");
    Ok(())
}

/// `surface_area` refuses an SDF evaluated without Hermite data (`EvalError::NoHermite`) and
/// an empty solid (`EvalError::NoVolume`).
#[test]
fn surface_area_refuses_missing_hermite_and_empty_solid() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let box_node = cuboid(&mut g, [1.0, 1.0, 1.0])?;
    let no_hermite = evaluate(&g, box_node, &common::settings(0.1)?)?;
    assert!(matches!(surface_area(&no_hermite), Err(EvalError::NoHermite)));

    let a = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
    let b = g.add(Node::Cylinder(Cylinder::new(1.0, 5.0, 6.0)))?;
    let empty_root = g.add(Node::Intersection(Intersection::new(a, b)))?;
    let with_hermite = common::settings(0.1)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let empty = evaluate(&g, empty_root, &with_hermite)?;
    assert!(matches!(surface_area(&empty), Err(EvalError::NoVolume)));
    Ok(())
}
