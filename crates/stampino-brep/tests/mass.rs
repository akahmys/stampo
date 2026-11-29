//! B-rep mass properties and surface area (`stampino_brep::Brep`) against closed forms
//! (TESTING.md T8) and against `stampino::{mass_properties, surface_area}` within ADR-0047's
//! bounds.

use std::f64::consts::PI;

use stampino::mass::Matrix3;
use stampino::{MassProperties, Settings, Unit, evaluate, mass_properties, surface_area};
use stampino_brep::brep;
use stampino_param::primitives::{cuboid, sphere, torus};
use stampino_param::{Cylinder, Graph, Node, NodeId, Representation, Revolution, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Build = Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>;

const OFF: [f64; 3] = [0.0371, 0.0529, 0.0613];
const TURN: ([f64; 3], f64) = ([1.0, 2.0, 3.0], 0.7);
const ACROSS: f64 = 50.0;

#[derive(Clone, Copy)]
struct Ref {
    volume: f64,
    area: f64,
    centroid: [f64; 3],
    inertia: Matrix3,
}

struct Fixture {
    name: &'static str,
    build: Build,
    size: f64,
    want: Ref,
    turn: Option<([f64; 3], f64)>,
}

fn diag(d: [f64; 3]) -> Matrix3 {
    [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]
}

fn box_ref(lo: [f64; 3], hi: [f64; 3]) -> Ref {
    let [a, b, c] = [0, 1, 2].map(|i| hi[i] - lo[i]);
    let v = a * b * c;
    Ref {
        volume: v,
        area: 2.0 * (a * b + b * c + c * a),
        centroid: [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i])),
        inertia: diag([b * b + c * c, a * a + c * c, a * a + b * b].map(|s| v * s / 12.0)),
    }
}

fn tube_ref(r1: f64, r2: f64, z1: f64, z2: f64) -> Ref {
    let h = z2 - z1;
    let v = PI * (r2 * r2 - r1 * r1) * h;
    let s = r1 * r1 + r2 * r2;
    let across = v * (3.0 * s + h * h) / 12.0;
    let area = 2.0 * PI * (r2 * r2 - r1 * r1) + 2.0 * PI * h * (r1 + r2);
    Ref {
        volume: v,
        area,
        centroid: [0.0, 0.0, 0.5 * (z1 + z2)],
        inertia: diag([across, across, 0.5 * v * s]),
    }
}

fn combine_refs(parts: &[(f64, Ref)], area: f64) -> Ref {
    let volume: f64 = parts.iter().map(|(s, p)| s * p.volume).sum();
    let centroid = [0, 1, 2]
        .map(|i| parts.iter().map(|(s, p)| s * p.volume * p.centroid[i]).sum::<f64>() / volume);
    let mut inertia = [[0.0; 3]; 3];
    for &(sign, p) in parts {
        let d = [0, 1, 2].map(|i| p.centroid[i] - centroid[i]);
        let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        for i in 0..3 {
            for j in 0..3 {
                let shift = if i == j { d2 } else { 0.0 } - d[i] * d[j];
                inertia[i][j] += sign * (p.inertia[i][j] + p.volume * shift);
            }
        }
    }
    Ref { volume, area, centroid, inertia }
}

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

fn placed(p: Ref, r: &Matrix3, m: [f64; 3]) -> Ref {
    let centroid = [0, 1, 2].map(|i| (0..3).map(|j| r[i][j] * p.centroid[j]).sum::<f64>() + m[i]);
    let mut inertia = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            inertia[i][j] = (0..3)
                .flat_map(|a| (0..3).map(move |b| (a, b)))
                .map(|(a, b)| r[i][a] * p.inertia[a][b] * r[j][b])
                .sum();
        }
    }
    Ref { centroid, inertia, ..p }
}

fn smooth_fixtures() -> Vec<Fixture> {
    let v_torus = 2.0 * PI * PI * 1.5 * 0.25;
    let across = v_torus * (1.5 * 1.5 / 2.0 + 5.0 * 0.25 / 8.0);
    vec![
        Fixture {
            name: "cylinder",
            build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)),
            size: 2.0,
            want: tube_ref(0.0, 1.0, 0.0, 2.0),
            turn: None,
        },
        Fixture {
            name: "sphere",
            build: Box::new(|g| Ok(sphere(g, 1.0)?)),
            size: 2.0,
            want: Ref {
                volume: 4.0 / 3.0 * PI,
                area: 4.0 * PI,
                centroid: [0.0; 3],
                inertia: diag([0.4 * 4.0 / 3.0 * PI; 3]),
            },
            turn: None,
        },
        Fixture {
            name: "torus",
            build: Box::new(|g| Ok(torus(g, 1.5, 0.5)?)),
            size: 4.0,
            want: Ref {
                volume: v_torus,
                area: 4.0 * PI * PI * 1.5 * 0.5,
                centroid: [0.0; 3],
                inertia: diag([across, across, v_torus * (1.5 * 1.5 + 0.75 * 0.25)]),
            },
            turn: None,
        },
        Fixture {
            name: "hollow cylinder",
            build: Box::new(|g| {
                Ok(g.add(Node::Revolution(Revolution::new(vec![
                    [0.5, 0.0],
                    [1.0, 0.0],
                    [1.0, 2.0],
                    [0.5, 2.0],
                ])))?)
            }),
            size: 2.0,
            want: tube_ref(0.5, 1.0, 0.0, 2.0),
            turn: None,
        },
    ]
}

fn union_fixtures() -> Vec<Fixture> {
    vec![
        Fixture {
            name: "boss",
            build: Box::new(|g| {
                let b = cuboid(g, [6.0, 6.0, 2.0])?;
                let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
                let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
                Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
            }),
            size: 6.0,
            want: combine_refs(
                &[
                    (1.0, box_ref([-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])),
                    (1.0, tube_ref(0.0, 1.5, 0.0, 3.0)),
                ],
                120.0 + 9.0 * PI,
            ),
            turn: None,
        },
        Fixture {
            name: "L",
            build: Box::new(|g| {
                let a = cuboid(g, [4.0, 2.0, 2.0])?;
                let a = g.add(Node::Transform(Transform::new(a).moved([2.0, 1.0, 1.0])))?;
                let b = cuboid(g, [2.0, 2.0, 4.0])?;
                let b = g.add(Node::Transform(Transform::new(b).moved([1.0, 1.0, 2.0])))?;
                Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
            }),
            size: 4.0,
            want: combine_refs(
                &[
                    (1.0, box_ref([0.0; 3], [4.0, 2.0, 2.0])),
                    (1.0, box_ref([0.0; 3], [2.0, 2.0, 4.0])),
                    (-1.0, box_ref([0.0; 3], [2.0, 2.0, 2.0])),
                ],
                56.0,
            ),
            turn: None,
        },
    ]
}

fn box_fixtures() -> Vec<Fixture> {
    let b_ref = box_ref([-0.5, -0.4, -0.3], [0.5, 0.4, 0.3]);
    vec![
        Fixture {
            name: "box",
            build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
            size: 1.0,
            want: b_ref,
            turn: None,
        },
        Fixture {
            name: "box turned",
            build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
            size: 1.0,
            want: b_ref,
            turn: Some(TURN),
        },
    ]
}

fn norm(m: &Matrix3) -> f64 {
    m.iter().flatten().map(|x| x * x).sum::<f64>().sqrt()
}

fn diff_inertia(a: &Matrix3, b: &Matrix3) -> f64 {
    (0..3).flat_map(|i| (0..3).map(move |j| (a[i][j] - b[i][j]).powi(2))).sum::<f64>().sqrt()
}

fn assert_close(
    label: &str,
    got: &MassProperties,
    got_area: f64,
    want: &Ref,
    size: f64,
    bounds: [f64; 4],
) {
    let dv = (got.volume - want.volume).abs() / want.volume;
    let dc =
        (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt() / size;
    let di = diff_inertia(&got.inertia, &want.inertia) / norm(&want.inertia);
    let da = (got_area - want.area).abs() / want.area;
    assert!(dv <= bounds[0], "{label}: volume rel err {dv:e} > {}", bounds[0]);
    assert!(dc <= bounds[1], "{label}: centroid rel err {dc:e} > {}", bounds[1]);
    assert!(di <= bounds[2], "{label}: inertia rel err {di:e} > {}", bounds[2]);
    assert!(da <= bounds[3], "{label}: area rel err {da:e} > {}", bounds[3]);
}

/// Across Q22's eight non-plate references, `Brep::mass_properties` and `Brep::surface_area`
/// match closed forms to machine precision and agree with the 1/50 SDF within ADR-0047's
/// bounds.
#[test]
fn brep_mass_and_area_match_closed_forms_and_sdf() -> Result<(), BoxError> {
    let mut all = smooth_fixtures();
    all.extend(union_fixtures());
    all.extend(box_fixtures());
    for f in all {
        let h = f.size / ACROSS;
        let mut g = Graph::new(Unit::Millimetre);
        let mut root = (f.build)(&mut g)?;
        let mut r = diag([1.0; 3]);
        if let Some((axis, angle)) = f.turn {
            root = g.add(Node::Transform(Transform::new(root).turned(axis, angle)))?;
            r = rotation(axis, angle);
        }
        let m = OFF.map(|o| o * h);
        root = g.add(Node::Transform(Transform::new(root).moved(m)))?;
        let want = placed(f.want, &r, m);

        let Representation::Brep(shape) = g.representation(root)? else {
            return Err(format!("{}: expected Brepable", f.name).into());
        };
        let b = brep(&shape)?;
        let b_props = b.mass_properties()?;
        let b_area = b.surface_area()?;
        assert_close(&format!("{} brep", f.name), &b_props, b_area, &want, f.size, [1e-12; 4]);

        let settings = Settings::new(h, Settings::DEFAULT_BAND)?
            .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
        let sdf = evaluate(&g, root, &settings)?;
        let sdf_props = mass_properties(&sdf)?;
        let sdf_area = surface_area(&sdf)?;
        let brep_as_ref = Ref {
            volume: b_props.volume,
            area: b_area,
            centroid: b_props.centroid,
            inertia: b_props.inertia,
        };
        assert_close(
            &format!("{} sdf-vs-brep", f.name),
            &sdf_props,
            sdf_area,
            &brep_as_ref,
            f.size,
            [0.005, 0.005, 0.01, 0.01],
        );
    }
    Ok(())
}

/// Two disjoint boxes in a `Union` remain two lumps after `Brep::fused`; their combined
/// mass properties follow the parallel-axis theorem (including off-diagonal inertia terms)
/// and their surface areas add.
#[test]
fn disjoint_lumps_combine_by_parallel_axis() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let a = cuboid(&mut g, [2.0, 2.0, 2.0])?;
    let b = cuboid(&mut g, [2.0, 4.0, 2.0])?;
    let b = g.add(Node::Transform(Transform::new(b).moved([5.0, 1.0, -2.0])))?;
    let root = g.add(Node::Union(Union::new(vec![a, b])))?;

    let Representation::Brep(shape) = g.representation(root)? else {
        return Err("expected Brepable".into());
    };
    let built = brep(&shape)?;
    assert_eq!(built.bodies().len(), 2, "expected two unfused solids");
    assert_eq!(built.fused()?.bodies().len(), 1, "fused into one multi-lump body");

    let a_ref = box_ref([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0]);
    let b_ref = box_ref([4.0, -1.0, -3.0], [6.0, 3.0, -1.0]);
    let want = combine_refs(&[(1.0, a_ref), (1.0, b_ref)], a_ref.area + b_ref.area);
    let got = built.mass_properties()?;
    let got_area = built.surface_area()?;
    assert_close("disjoint lumps", &got, got_area, &want, 7.0, [1e-12; 4]);
    Ok(())
}

/// A graph in centimetres produces a B-rep in millimetres, so its volume scales by 10³,
/// area by 10², and inertia by 10⁵.
#[test]
fn non_millimetre_graph_is_measured_in_millimetres() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Centimetre);
    let root = cuboid(&mut g, [1.0, 2.0, 3.0])?;
    let Representation::Brep(shape) = g.representation(root)? else {
        return Err("expected Brepable".into());
    };
    let b = brep(&shape)?;
    let want = box_ref([-5.0, -10.0, -15.0], [5.0, 10.0, 15.0]);
    assert_close("cm->mm", &b.mass_properties()?, b.surface_area()?, &want, 30.0, [1e-12; 4]);
    Ok(())
}
