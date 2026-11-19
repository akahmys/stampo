//! A mesh named by faces: how is a triangle named where faces meet, and how do the names
//! match the B-rep's? The plan approved 2026-11-19 set the rules, the reference and the
//! measure before this was run (REPORT.md).
//!
//! A: surface nets' triangles named by three rules, each by stampino's own deciding face
//! (probe.rs): R1 the crossing on the quad's edge, R2 the triangle's centroid, R3 its
//! vertices' majority. Each is set against the face of the exact solid nearest the
//! triangle's centroid, worked out here in closed form.
//! B: each face of a B-rep written as STEP and read back by DRAWEXE, its triangles' centroids
//! named by stampino's deciding face, counted by the B-rep's name.
//! C: R1's time against the mesh's size.

use std::collections::BTreeMap;
use std::f64::consts::PI;
use std::path::Path;
use std::time::Instant;

use stampino::probe::{Probe, edges, probe};
use stampino::{Settings, Unit, evaluate, surface_nets};
use stampino_param::primitives::{cuboid, sphere};
use stampino_param::{
    CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph, Intersection, Law,
    LinearPattern, MeridionalMap, Node, NodeId, OnMap, Profile, Representation, Revolution,
    Ruled, Scroll, Thickening, Transform, Value,
};

/// Bisection's most steps, Hermite data's default.
const STEPS: usize = 160;

/// A fixture of part A: its graph and root, its faces' names with their exact areas, the
/// distance from a point to each face (in the same order) and to the nearest edge.
struct Exact {
    name: &'static str,
    graph: Graph,
    root: NodeId,
    faces: Vec<(&'static str, f64)>,
    distance: fn([f64; 3]) -> Vec<f64>,
    edge: fn([f64; 3]) -> f64,
}

/// How far `x` lies outside [lo, hi].
fn out(x: f64, lo: f64, hi: f64) -> f64 {
    (lo - x).max(x - hi).max(0.0)
}

fn rho(p: [f64; 3]) -> f64 {
    p[0].hypot(p[1])
}

/// Distances to a cylinder of radius 5 from z = 0 to 10: side, bottom, top.
fn cylinder_faces(p: [f64; 3]) -> Vec<f64> {
    let (r, z) = (rho(p), p[2]);
    vec![
        (r - 5.0).hypot(out(z, 0.0, 10.0)),
        z.hypot((r - 5.0).max(0.0)),
        (z - 10.0).hypot((r - 5.0).max(0.0)),
    ]
}

fn cylinder_edge(p: [f64; 3]) -> f64 {
    let (r, z) = (rho(p), p[2]);
    [0.0, 10.0].iter().map(|z0| (r - 5.0).hypot(z - z0)).fold(f64::INFINITY, f64::min)
}

/// Distances to the box 8 × 6 × 4 about the origin: sides 0 to 3 from the rectangle's
/// vertices (−4, −3), (4, −3), (4, 3), (−4, 3), then bottom and top.
fn box_faces([x, y, z]: [f64; 3]) -> Vec<f64> {
    let (a, b, c) = (4.0, 3.0, 2.0);
    let h3 = |u: f64, v: f64, w: f64| u.hypot(v).hypot(w);
    vec![
        h3(y + b, out(x, -a, a), out(z, -c, c)),
        h3(x - a, out(y, -b, b), out(z, -c, c)),
        h3(y - b, out(x, -a, a), out(z, -c, c)),
        h3(x + a, out(y, -b, b), out(z, -c, c)),
        h3(z + c, out(x, -a, a), out(y, -b, b)),
        h3(z - c, out(x, -a, a), out(y, -b, b)),
    ]
}

fn box_edge(p: [f64; 3]) -> f64 {
    let e = [p[0].abs() - 4.0, p[1].abs() - 3.0, p[2].abs() - 2.0];
    [(0, 1), (1, 2), (0, 2)].iter().map(|&(i, j)| e[i].hypot(e[j])).fold(f64::INFINITY, f64::min)
}

/// Distances to the tube, radius 5 less radius 3, from z = 0 to 10: outer side, bottom,
/// top, inner side.
fn tube_faces(p: [f64; 3]) -> Vec<f64> {
    let (r, z) = (rho(p), p[2]);
    let across = if r < 3.0 { 3.0 - r } else { (r - 5.0).max(0.0) };
    vec![
        (r - 5.0).hypot(out(z, 0.0, 10.0)),
        z.hypot(across),
        (z - 10.0).hypot(across),
        (r - 3.0).hypot(out(z, 0.0, 10.0)),
    ]
}

fn tube_edge(p: [f64; 3]) -> f64 {
    let (r, z) = (rho(p), p[2]);
    let mut d = f64::INFINITY;
    for r0 in [5.0, 3.0] {
        for z0 in [0.0, 10.0] {
            d = d.min((r - r0).hypot(z - z0));
        }
    }
    d
}

fn exact_fixtures() -> Vec<Exact> {
    let mut out = Vec::new();
    let mut g = Graph::new();
    let root = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
    out.push(Exact {
        name: "cylinder",
        graph: g,
        root,
        faces: vec![
            ("cylinder#0:side", 100.0 * PI),
            ("cylinder#0:bottom", 25.0 * PI),
            ("cylinder#0:top", 25.0 * PI),
        ],
        distance: cylinder_faces,
        edge: cylinder_edge,
    });
    let mut g = Graph::new();
    let root = cuboid(&mut g, [8.0, 6.0, 4.0]).unwrap();
    out.push(Exact {
        name: "box",
        graph: g,
        root,
        faces: vec![
            ("extrusion#0:side 0", 32.0),
            ("extrusion#0:side 1", 24.0),
            ("extrusion#0:side 2", 32.0),
            ("extrusion#0:side 3", 24.0),
            ("extrusion#0:bottom", 48.0),
            ("extrusion#0:top", 48.0),
        ],
        distance: box_faces,
        edge: box_edge,
    });
    let mut g = Graph::new();
    let a = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
    let b = g.add(Node::Cylinder(Cylinder::new(3.0, -1.0, 11.0))).unwrap();
    let root = g.add(Node::Difference(Difference::new(a, b))).unwrap();
    out.push(Exact {
        name: "tube",
        graph: g,
        root,
        faces: vec![
            ("cylinder#0:side", 100.0 * PI),
            ("cylinder#0:bottom", 16.0 * PI),
            ("cylinder#0:top", 16.0 * PI),
            ("cylinder#1:side", 60.0 * PI),
        ],
        distance: tube_faces,
        edge: tube_edge,
    });
    out
}

fn settings(h: f64) -> Settings {
    Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre).unwrap()
}

/// The world point of voxel index `i` under the grid's transform (mesh.rs, `world`).
fn world(t: &[[f64; 4]; 3], i: [f64; 3]) -> [f64; 3] {
    t.map(|[a, b, c, d]| a * i[0] + b * i[1] + c * i[2] + d)
}

/// The face deciding the crossing between `p` and `q`, found by bisection as Hermite data
/// finds it.
fn crossing(field: &Probe<'_>, p: [f64; 3], q: [f64; 3]) -> String {
    let at = |f: f64| [0, 1, 2].map(|k| p[k] + f * (q[k] - p[k]));
    let inside = field.phi(p).unwrap() < 0.0;
    let narrow = |lo: f64, hi: f64| {
        let f = lo as f32;
        hi - lo <= f64::from(f.next_up() - f)
    };
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    for _ in 0..STEPS {
        if narrow(lo, hi) {
            break;
        }
        let mid = 0.5 * (lo + hi);
        if (field.phi(at(mid)).unwrap() < 0.0) == inside {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    assert!(narrow(lo, hi), "bisection not converged");
    field.face(at(0.5 * (lo + hi))).unwrap().2
}

fn centroid(v: &[[f64; 3]], t: &[u32; 3]) -> [f64; 3] {
    [0, 1, 2].map(|k| t.iter().map(|&i| v[i as usize][k]).sum::<f64>() / 3.0)
}

fn area(v: &[[f64; 3]], t: &[u32; 3]) -> f64 {
    let [a, b, c] = t.map(|i| v[i as usize]);
    let (u, w) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
    let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
    0.5 * n[0].hypot(n[1]).hypot(n[2])
}

/// Each triangle's name by R1, R2 and R3, and each rule's time in milliseconds.
fn named(graph: &Graph, root: NodeId, h: f64) -> (stampino::Mesh, [Vec<String>; 3], [f64; 3]) {
    let s = settings(h);
    let sdf = evaluate(graph, root, &s).unwrap();
    let mesh = surface_nets(&sdf).unwrap();
    let field = probe(graph, root, &s).unwrap();
    let t = sdf.meta.transform;
    let start = Instant::now();
    let quads = edges(&sdf).unwrap();
    assert_eq!(2 * quads.len(), mesh.triangles.len(), "a quad per edge");
    let mut r1 = Vec::with_capacity(mesh.triangles.len());
    for (v, axis) in &quads {
        let c = v.map(|c| f64::from(c) + 0.5);
        let mut d = c;
        d[*axis] += 1.0;
        let name = crossing(&field, world(&t, c), world(&t, d));
        r1.push(name.clone());
        r1.push(name);
    }
    let t1 = start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    let r2: Vec<String> = mesh
        .triangles
        .iter()
        .map(|tri| field.face(centroid(&mesh.vertices, tri)).unwrap().2)
        .collect();
    let t2 = start.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    let r3: Vec<String> = mesh
        .triangles
        .iter()
        .map(|tri| {
            let f = tri.map(|i| field.face(mesh.vertices[i as usize]).unwrap());
            let key = |k: usize| (f[k].0, f[k].1);
            if key(0) == key(1) || key(0) == key(2) {
                f[0].2.clone()
            } else if key(1) == key(2) {
                f[1].2.clone()
            } else {
                f.iter().min_by_key(|x| (x.0, x.1)).unwrap().2.clone()
            }
        })
        .collect();
    let t3 = start.elapsed().as_secs_f64() * 1e3;
    (mesh, [r1, r2, r3], [t1, t2, t3])
}

fn part_a() {
    println!("== A: rules against the exact solid");
    let mut worst = [[0.0_f64; 3]; 2];
    for (hk, h) in [0.5, 0.25].into_iter().enumerate() {
        for fx in exact_fixtures() {
            let (mesh, rules, times) = named(&fx.graph, fx.root, h);
            let (v, tris) = (&mesh.vertices, &mesh.triangles);
            let reference: Vec<&str> = tris
                .iter()
                .map(|t| {
                    let d = (fx.distance)(centroid(v, t));
                    let k = (0..d.len()).min_by(|&a, &b| d[a].total_cmp(&d[b])).unwrap();
                    fx.faces[k].0
                })
                .collect();
            let near: Vec<bool> = tris.iter().map(|t| (fx.edge)(centroid(v, t)) <= h).collect();
            let total: f64 = tris.iter().map(|t| area(v, t)).sum();
            let exact: f64 = fx.faces.iter().map(|f| f.1).sum();
            println!(
                "{} h={h}: triangles {} near-edge {} mesh-area {total:.6} exact {exact:.6} rel {:.4e}",
                fx.name,
                tris.len(),
                near.iter().filter(|n| **n).count(),
                (total - exact) / exact
            );
            for (r, names) in rules.iter().enumerate() {
                let mut by: BTreeMap<&str, f64> = BTreeMap::new();
                for (t, n) in tris.iter().zip(names) {
                    *by.entry(n.as_str()).or_default() += area(v, t);
                }
                let far_wrong = (0..tris.len())
                    .filter(|&k| !near[k] && names[k] != reference[k])
                    .count();
                let near_wrong =
                    (0..tris.len()).filter(|&k| near[k] && names[k] != reference[k]).count();
                let mut max_rel = 0.0_f64;
                let mut line = String::new();
                for (face, a) in &fx.faces {
                    let got = by.get(face).copied().unwrap_or(0.0);
                    let rel = (got - a).abs() / a;
                    max_rel = max_rel.max(rel);
                    line.push_str(&format!(" [{face} {got:.4}/{a:.4} {rel:.4e}]"));
                }
                let unknown: Vec<_> =
                    by.keys().filter(|k| !fx.faces.iter().any(|f| f.0 == **k)).collect();
                worst[hk][r] = worst[hk][r].max(max_rel);
                println!(
                    "  R{} far-wrong {far_wrong} near-wrong {near_wrong} max-rel {max_rel:.4e} \
                     time-ms {:.3} unknown {unknown:?}{line}",
                    r + 1,
                    times[r]
                );
            }
        }
    }
    for (hk, h) in [0.5, 0.25].into_iter().enumerate() {
        println!(
            "worst max-rel h={h}: R1 {:.4e} R2 {:.4e} R3 {:.4e}",
            worst[hk][0], worst[hk][1], worst[hk][2]
        );
    }
}

/// occt.rs's plate: the rectangle 4.5 × 3 thickened to 1.
fn plate(g: &mut Graph) -> NodeId {
    const LENGTH: f64 = 1.386_294_361_119_890_6;
    let line = g.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.0]]))).unwrap();
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = g.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]]))).unwrap();
        let map = g.add(Node::MeridionalMap(MeridionalMap::new(disc))).unwrap();
        paths.push(g.add(Node::OnMap(OnMap::new(map, line))).unwrap());
    }
    let surface = g.add(Node::Ruled(Ruled::new(paths[0], paths[1]))).unwrap();
    let law = g.add(Node::Law(Law::constant(1.0))).unwrap();
    g.add(Node::Thickening(Thickening::new(surface, law, 1.0))).unwrap()
}

/// Part B's fixtures: a name, the graph and root, the voxel the field is set up at, and the
/// deflection DRAWEXE triangulates to.
fn brep_fixtures() -> Vec<(&'static str, Graph, NodeId, f64, f64)> {
    let mut out = Vec::new();
    let mut add = |name, build: &dyn Fn(&mut Graph) -> NodeId, h, deflection| {
        let mut g = Graph::new();
        let root = build(&mut g);
        out.push((name, g, root, h, deflection));
    };
    add("cylinder", &|g| g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap(), 0.25, 0.02);
    add("box", &|g| cuboid(g, [8.0, 6.0, 4.0]).unwrap(), 0.25, 0.02);
    add(
        "box-clockwise",
        &|g| {
            let cw = vec![[-4.0, -3.0], [-4.0, 3.0], [4.0, 3.0], [4.0, -3.0]];
            g.add(Node::Extrusion(Extrusion::new(cw, -2.0, 2.0))).unwrap()
        },
        0.25,
        0.02,
    );
    add(
        "ring",
        &|g| {
            let ring = vec![[1.0, 0.0], [3.0, 0.0], [3.0, 2.0], [1.0, 2.0]];
            g.add(Node::Revolution(Revolution::new(ring))).unwrap()
        },
        0.125,
        0.02,
    );
    add(
        "curve-extrusion",
        &|g| {
            let disc = g.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0))).unwrap();
            g.add(Node::Extrusion(Extrusion::of(Profile::Curve(disc), 0.0, 1.0))).unwrap()
        },
        0.0625,
        0.005,
    );
    add("sphere", &|g| sphere(g, 5.0).unwrap(), 0.25, 0.02);
    add(
        "tube",
        &|g| {
            let a = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
            let b = g.add(Node::Cylinder(Cylinder::new(3.0, -1.0, 11.0))).unwrap();
            g.add(Node::Difference(Difference::new(a, b))).unwrap()
        },
        0.25,
        0.02,
    );
    add(
        "common",
        &|g| {
            let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
            let cube = g.add(Node::Extrusion(Extrusion::new(square, -5.0, 5.0))).unwrap();
            let c = g.add(Node::Cylinder(Cylinder::new(3.0, -10.0, 10.0))).unwrap();
            g.add(Node::Intersection(Intersection::new(cube, c))).unwrap()
        },
        0.25,
        0.02,
    );
    add(
        "circular-pattern",
        &|g| {
            let square = vec![[5.0, -1.0], [7.0, -1.0], [7.0, 1.0], [5.0, 1.0]];
            let e = g.add(Node::Extrusion(Extrusion::new(square, 0.0, 1.0))).unwrap();
            g.add(Node::CircularPattern(CircularPattern::new(e, 3))).unwrap()
        },
        0.125,
        0.02,
    );
    add(
        "grid",
        &|g| {
            let c = g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0))).unwrap();
            let row = g.add(Node::LinearPattern(LinearPattern::new(c, [4.0, 0.0, 0.0], 2.0))).unwrap();
            g.add(Node::LinearPattern(LinearPattern::new(row, [0.0, 4.0, 0.0], 2.0))).unwrap()
        },
        0.125,
        0.01,
    );
    add(
        "transform",
        &|g| {
            let ell = vec![[0.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 2.0], [0.0, 2.0]];
            let e = g.add(Node::Extrusion(Extrusion::new(ell, 0.0, 1.0))).unwrap();
            let t = Transform::new(e)
                .mirrored([1.0, 1.0, 0.0])
                .turned([1.0, 2.0, 3.0], 0.7)
                .moved([3.0, -2.0, 5.0]);
            g.add(Node::Transform(t)).unwrap()
        },
        0.0625,
        0.01,
    );
    add("plate", &plate, 0.125, 0.02);
    add(
        "scroll",
        &|g| {
            let gon: Vec<[f64; 2]> = (0..24_u32)
                .map(|k| f64::from(k) * PI / 12.0)
                .map(|a| [a.cos(), a.sin()])
                .collect();
            let laws = [Law::linear(46.0, 54.0), Law::linear(7.0, 12.0)]
                .map(|law| g.add(Node::Law(law)).unwrap());
            let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
            let scroll = Scroll::new(Profile::Polygon(gon), laws, 4.0, angles, 1.5);
            g.add(Node::Scroll(scroll)).unwrap()
        },
        1.0,
        0.2,
    );
    add(
        "scroll-knotted",
        &|g| {
            let gon: Vec<[f64; 2]> = (0..8_u32)
                .map(|k| f64::from(k) * PI / 4.0)
                .map(|a| [a.cos(), a.sin()])
                .collect();
            // Five values: a cubic with knots inside, where the B-rep cuts its turn.
            let rho = Law::through(&[[0.0, 46.0], [0.25, 48.0], [0.5, 51.0], [0.75, 52.0], [1.0, 54.0]])
                .unwrap();
            let laws = [rho, Law::linear(7.0, 12.0)].map(|law| g.add(Node::Law(law)).unwrap());
            let angles = [Value::Number(0.0), Value::Number(1.9 * PI)];
            let scroll = Scroll::new(Profile::Polygon(gon), laws, 4.0, angles, 1.5);
            g.add(Node::Scroll(scroll)).unwrap()
        },
        1.0,
        0.2,
    );
    out
}

fn part_b(dir: &Path) {
    println!("== B: B-rep faces read back by DRAWEXE, named by the deciding face");
    for (name, graph, root, h, deflection) in brep_fixtures() {
        let Representation::Brep(shape) = graph.representation(root).unwrap() else {
            panic!("{name} has no B-rep")
        };
        let brep = stampino_brep::brep(&shape, Unit::Millimetre).unwrap();
        let file = dir.join(format!("{name}.stp"));
        std::fs::write(&file, brep.step().unwrap()).unwrap();
        let tri = stampino_brep::read(&file, Unit::Millimetre, deflection).unwrap();
        let stampino_brep::Names::Named(names) = tri.names() else { panic!("{name} unnamed") };
        let field = probe(&graph, root, &settings(h)).unwrap();
        let mut tally: BTreeMap<&str, BTreeMap<String, usize>> = BTreeMap::new();
        for (t, &f) in tri.triangles().iter().zip(tri.faces()) {
            let c = centroid(tri.positions(), t);
            let sdf = field.face(c).unwrap().2;
            *tally.entry(names[f as usize].as_str()).or_default().entry(sdf).or_default() += 1;
        }
        let one_to_one = tally.values().all(|m| m.len() == 1)
            && tally.values().map(|m| m.keys().next().unwrap()).collect::<std::collections::BTreeSet<_>>().len()
                == tally.len();
        println!(
            "{name}: brep faces {} read faces {} triangles {} one-to-one {one_to_one}",
            brep.face_names().len(),
            tri.face_count(),
            tri.triangles().len()
        );
        for (b, m) in &tally {
            let total: usize = m.values().sum();
            let list: Vec<String> = m.iter().map(|(s, n)| format!("{s} x{n}")).collect();
            println!("  {b} ({total}): {}", list.join(", "));
        }
    }
}

fn part_c() {
    println!("== C: R1's time against the mesh");
    for h in [0.5, 0.25, 0.125, 0.0625] {
        let mut g = Graph::new();
        let root = g.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0))).unwrap();
        let s = settings(h);
        let start = Instant::now();
        let sdf = evaluate(&g, root, &s).unwrap();
        let mesh = surface_nets(&sdf).unwrap();
        let t_mesh = start.elapsed().as_secs_f64() * 1e3;
        let (_, _, times) = named(&g, root, h);
        println!(
            "cylinder h={h}: triangles {} evaluate+mesh-ms {t_mesh:.3} R1-ms {:.3} R1-us-per-quad {:.4}",
            mesh.triangles.len(),
            times[0],
            times[0] * 1e3 / (mesh.triangles.len() as f64 / 2.0)
        );
    }
}

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/named-faces/step");
    std::fs::create_dir_all(&dir).unwrap();
    let which: Vec<String> = std::env::args().skip(1).collect();
    let run = |p: &str| which.is_empty() || which.iter().any(|w| w == p);
    if run("a") {
        part_a();
    }
    if run("b") {
        part_b(&dir);
    }
    if run("c") {
        part_c();
    }
}
