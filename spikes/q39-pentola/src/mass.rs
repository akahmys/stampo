//! Mass properties by three means against Q22's closed forms (`spikes/q22-mass`) and
//! arris's integral over M1's B-rep: the voxels' shares as stampo takes them (`share`), pentola's integral over its
//! repaired Dual Contouring mesh (`repaired`), and the same integral over the mesh stampo
//! measures distances and area on (`unrepaired`). pentola's own shares, which it takes given
//! no Hermite data, are set against stampo's case by case (`apart`).

use std::f64::consts::PI;

use stampo::q39::brodo::grid::Grid;
use stampo::{MassProperties, Mesh, Sdf, Unit, evaluate, mass_properties, q39, surface_area};
use stampo_param::primitives::{cuboid, sphere, torus};
use stampo_param::{Cylinder, Graph, Node, NodeId, Revolution, Transform, Union};

use crate::{BoxError, settings, stem};

type M3 = [[f64; 3]; 3];
/// A volume, its first moment and its second moment matrix about the origin.
type Moments = (f64, [f64; 3], M3);
type Build = Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>;

#[derive(Clone, Copy)]
struct Props {
    volume: f64,
    area: f64,
    centroid: [f64; 3],
    inertia: M3,
}

fn props((v, first, second): Moments, area: f64) -> Props {
    let c = first.map(|f| f / v);
    let trace = second[0][0] + second[1][1] + second[2][2];
    let square = c[0] * c[0] + c[1] * c[1] + c[2] * c[2];
    let mut inertia = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let on = if i == j { 1.0 } else { 0.0 };
            inertia[i][j] = on * trace - second[i][j] - v * (on * square - c[i] * c[j]);
        }
    }
    Props { volume: v, area, centroid: c, inertia }
}

fn box_moments(lo: [f64; 3], hi: [f64; 3]) -> Moments {
    let d = [0, 1, 2].map(|a| hi[a] - lo[a]);
    let c = [0, 1, 2].map(|a| 0.5 * (lo[a] + hi[a]));
    let v = d[0] * d[1] * d[2];
    let mut m = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = v * c[i] * c[j] + if i == j { v * d[i] * d[i] / 12.0 } else { 0.0 };
        }
    }
    (v, c.map(|x| v * x), m)
}

/// The turn about z of a radius from `r1` to `r2`, z from `z1` to `z2`.
fn tube_moments(r1: f64, r2: f64, z1: f64, z2: f64) -> Moments {
    let v = PI * (r2 * r2 - r1 * r1) * (z2 - z1);
    let across = PI * (z2 - z1) * (r2.powi(4) - r1.powi(4)) / 4.0;
    let along = PI * (r2 * r2 - r1 * r1) * (z2.powi(3) - z1.powi(3)) / 3.0;
    let m = [[across, 0.0, 0.0], [0.0, across, 0.0], [0.0, 0.0, along]];
    (v, [0.0, 0.0, v * 0.5 * (z1 + z2)], m)
}

fn combine(parts: &[(f64, Moments)]) -> Moments {
    let (mut v, mut f, mut m) = (0.0, [0.0; 3], [[0.0; 3]; 3]);
    for (sign, (pv, pf, pm)) in parts {
        v += sign * pv;
        for i in 0..3 {
            f[i] += sign * pf[i];
            for j in 0..3 {
                m[i][j] += sign * pm[i][j];
            }
        }
    }
    (v, f, m)
}

/// The rotation by `angle` about `axis`, Rodrigues' formula.
pub fn rotation(axis: [f64; 3], angle: f64) -> M3 {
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

fn placed(p: Props, r: M3, m: [f64; 3]) -> Props {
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
    Props { centroid, inertia, ..p }
}

struct Solid {
    name: String,
    build: Build,
    size: f64,
    props: Props,
    turned: bool,
    /// The thickness of a plate.
    plate: Option<f64>,
}

const TURN: ([f64; 3], f64) = ([1.0, 2.0, 3.0], 0.7);

fn at(g: &mut Graph, id: NodeId, by: [f64; 3]) -> Result<NodeId, BoxError> {
    Ok(g.add(Node::Transform(Transform::new(id).moved(by)))?)
}

/// Q22's references.
fn solids() -> Vec<Solid> {
    let mut out = Vec::new();
    let mut add = |name: &str, size: f64, props: Props, plate, turned, build: Build| {
        out.push(Solid { name: name.to_owned(), build, size, props, turned, plate });
    };
    add(
        "cylinder", 2.0, props(tube_moments(0.0, 1.0, 0.0, 2.0), 6.0 * PI), None, false,
        Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)),
    );
    let k = 4.0 * PI / 15.0;
    let ball = (4.0 / 3.0 * PI, [0.0; 3], [[k, 0.0, 0.0], [0.0, k, 0.0], [0.0, 0.0, k]]);
    add("sphere", 2.0, props(ball, 4.0 * PI), None, false, Box::new(|g| Ok(sphere(g, 1.0)?)));
    let (r, a) = (1.5, 0.5);
    let v = 2.0 * PI * PI * r * a * a;
    let x = 0.5 * v * (r * r + 0.75 * a * a);
    let m = [[x, 0.0, 0.0], [0.0, x, 0.0], [0.0, 0.0, v * a * a / 4.0]];
    add(
        "torus", 4.0, props((v, [0.0; 3], m), 4.0 * PI * PI * r * a), None, false,
        Box::new(move |g| Ok(torus(g, r, a)?)),
    );
    add(
        "hollow cylinder", 2.0,
        props(tube_moments(0.5, 1.0, 0.0, 2.0), 1.5 * PI + 6.0 * PI), None, false,
        Box::new(|g| {
            let p = vec![[0.5, 0.0], [1.0, 0.0], [1.0, 2.0], [0.5, 2.0]];
            Ok(g.add(Node::Revolution(Revolution::new(p)))?)
        }),
    );
    let boss = combine(&[
        (1.0, box_moments([-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])),
        (1.0, tube_moments(0.0, 1.5, 0.0, 3.0)),
    ]);
    add(
        "boss", 6.0, props(boss, 120.0 + 9.0 * PI), None, false,
        Box::new(|g| {
            let b = cuboid(g, [6.0, 6.0, 2.0])?;
            let b = at(g, b, [0.0, 0.0, -1.0])?;
            let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
            Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
        }),
    );
    let ell = combine(&[
        (1.0, box_moments([0.0; 3], [4.0, 2.0, 2.0])),
        (1.0, box_moments([0.0; 3], [2.0, 2.0, 4.0])),
        (-1.0, box_moments([0.0; 3], [2.0; 3])),
    ]);
    add(
        "L", 4.0, props(ell, 56.0), None, false,
        Box::new(|g| {
            let a = cuboid(g, [4.0, 2.0, 2.0])?;
            let a = at(g, a, [2.0, 1.0, 1.0])?;
            let b = cuboid(g, [2.0, 2.0, 4.0])?;
            let b = at(g, b, [1.0, 1.0, 2.0])?;
            Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
        }),
    );
    for turned in [false, true] {
        let name = |s: &str| if turned { format!("{s} turned") } else { s.to_owned() };
        let b = box_moments([-0.5, -0.4, -0.3], [0.5, 0.4, 0.3]);
        add(
            &name("box"), 1.0, props(b, 2.0 * (0.8 + 0.48 + 0.6)), None, turned,
            Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
        );
        for k in [0.5, 1.0, 2.0, 4.0, 8.0] {
            let t = k / 50.0;
            let b = box_moments([-0.5, -0.5, -0.5 * t], [0.5, 0.5, 0.5 * t]);
            add(
                &name(&format!("plate {k}")), 1.0, props(b, 2.0 + 4.0 * t), Some(t), turned,
                Box::new(move |g| Ok(cuboid(g, [1.0, 1.0, t])?)),
            );
        }
    }
    out
}

/// The moments of the closed `mesh` by the divergence theorem, a signed tetrahedron from its
/// first vertex to each triangle.
fn by_mesh(mesh: &Mesh) -> Option<Props> {
    let o = *mesh.vertices.first()?;
    let (mut v, mut f, mut m) = (0.0, [0.0; 3], [[0.0; 3]; 3]);
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| {
            let p = mesh.vertices[i as usize];
            [p[0] - o[0], p[1] - o[1], p[2] - o[2]]
        });
        let x = [
            b[1] * c[2] - b[2] * c[1],
            b[2] * c[0] - b[0] * c[2],
            b[0] * c[1] - b[1] * c[0],
        ];
        let w = (a[0] * x[0] + a[1] * x[1] + a[2] * x[2]) / 6.0;
        let s = [0, 1, 2].map(|i| a[i] + b[i] + c[i]);
        v += w;
        for i in 0..3 {
            f[i] += w * s[i] / 4.0;
            for j in 0..3 {
                m[i][j] += w * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + s[i] * s[j]) / 20.0;
            }
        }
    }
    let p = props((v, f, m), 0.0);
    (v > 0.0).then_some(Props { centroid: [0, 1, 2].map(|i| p.centroid[i] + o[i]), ..p })
}

fn of(p: &MassProperties, area: f64) -> Props {
    Props { volume: p.volume, area, centroid: p.centroid, inertia: p.inertia }
}

/// The mass properties over Dual Contouring's mesh, `mode` "repaired" by pentola's own.
pub fn integrated(sdf: &Sdf, mode: &str) -> Result<f64, BoxError> {
    let got = if mode == "repaired" { repaired(sdf)? } else { unrepaired(sdf)? };
    Ok(got.map_or(0.0, |p| p.volume))
}

fn repaired(sdf: &Sdf) -> Result<Option<Props>, BoxError> {
    let h = sdf.meta.transform[0][0];
    use stampo::q39::pentola;
    let theirs = pentola::sdf::Sdf::from_parts(sdf.grid.clone(), q39::meta(h))?;
    let set = sdf.hermite.as_ref();
    match pentola::mass::mass_properties(&theirs, set) {
        Ok(p) => {
            let area = pentola::mass::surface_area(&theirs, set)?;
            Ok(Some(Props {
                volume: p.volume,
                area,
                centroid: p.centroid,
                inertia: p.inertia,
            }))
        }
        Err(pentola::error::SdfError::Empty) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn unrepaired(sdf: &Sdf) -> Result<Option<Props>, BoxError> {
    q39::set(0);
    let Some(p) = by_mesh(&q39::dc_mesh(sdf)?) else { return Ok(None) };
    Ok(Some(Props { area: surface_area(sdf)?, ..p }))
}

/// The errors of `got`: volume and area relative, the centroid's distance over the size, the
/// inertia in the Frobenius norm relative; all of it lost where nothing was found.
fn errors(got: Option<Props>, want: &Props, size: f64) -> [f64; 4] {
    let Some(got) = got else { return [1.0; 4] };
    let c = (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt();
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..3 {
        for j in 0..3 {
            num += (got.inertia[i][j] - want.inertia[i][j]).powi(2);
            den += want.inertia[i][j].powi(2);
        }
    }
    [
        (got.volume - want.volume).abs() / want.volume,
        c / size,
        (num / den).sqrt(),
        (got.area - want.area).abs() / want.area,
    ]
}

/// `grid` at a voxel of `h` as pentola holds it, checked.
pub fn theirs(grid: Grid<f32>, h: f64) -> Result<q39::pentola::sdf::Sdf, BoxError> {
    Ok(q39::pentola::sdf::Sdf::from_parts(grid, q39::meta(h))?)
}

/// How far pentola's shares, taken without Hermite data, lie from stampo's: the volume
/// relative, the centroid by coordinate over the volume's cube root, the inertia by entry over
/// its trace. Nothing where both find no volume; an error where one alone does.
fn apart(sdf: &Sdf) -> Result<Option<[f64; 3]>, BoxError> {
    use stampo::q39::pentola;
    let theirs = theirs(sdf.grid.clone(), sdf.meta.transform[0][0])?;
    let theirs = match pentola::mass::mass_properties(&theirs, None) {
        Ok(p) => Some(p),
        Err(pentola::error::SdfError::Empty) => None,
        Err(e) => return Err(e.into()),
    };
    let ours = match mass_properties(sdf) {
        Ok(p) => Some(p),
        Err(stampo::EvalError::NoVolume) => None,
        Err(e) => return Err(e.into()),
    };
    let (p, q) = match (ours, theirs) {
        (Some(p), Some(q)) => (p, q),
        (None, None) => return Ok(None),
        _ => return Err("one of the two finds no volume".into()),
    };
    let size = p.volume.cbrt();
    let trace = p.inertia[0][0] + p.inertia[1][1] + p.inertia[2][2];
    let worst = |far: &[f64]| far.iter().copied().fold(0.0, f64::max);
    let centroid = [0, 1, 2].map(|k| (p.centroid[k] - q.centroid[k]).abs() / size);
    let mut inertia = [0.0; 9];
    for (k, x) in inertia.iter_mut().enumerate() {
        *x = (p.inertia[k / 3][k % 3] - q.inertia[k / 3][k % 3]).abs() / trace;
    }
    Ok(Some([(p.volume - q.volume).abs() / p.volume, worst(&centroid), worst(&inertia)]))
}

const MEANS: [&str; 3] = ["share", "repaired", "unrepaired"];
const QUANTITIES: [&str; 4] = ["volume", "centroid", "inertia", "area"];

fn means(sdf: &Sdf) -> Result<[Option<Props>; 3], BoxError> {
    q39::set(0);
    let share = match mass_properties(sdf) {
        Ok(p) => Some(of(&p, f64::NAN)),
        Err(stampo::EvalError::NoVolume) => None,
        Err(e) => return Err(e.into()),
    };
    Ok([share, repaired(sdf)?, unrepaired(sdf)?])
}

pub fn closed_forms() -> Result<(), BoxError> {
    let sizes = [12.5, 25.0, 50.0, 100.0];
    let placements = [[0.0; 3], [0.5; 3], [0.0371, 0.0529, 0.0613]];
    // By class of solid, a plate's by its thickness over the voxel, by mean and quantity: the
    // worst, and how often the mesh's error passes the share's on the same solid, placement
    // and size.
    let mut worst = [[[0.0_f64; 4]; 3]; 5];
    let mut worse = [[[0_u32; 3]; 2]; 5];
    let mut runs = [0_u32; 5];
    // pentola's shares against stampo's: the cases, those both refuse, and the worst apart.
    let (mut cases, mut refused, mut far) = (0_u32, 0_u32, [0.0_f64; 3]);
    for s in solids() {
        for n in sizes {
            let h = s.size / n;
            let class = match s.plate.map(|t| t / h + 1e-9) {
                None if n < 50.0 => 1,
                None => 0,
                Some(k) if k >= 2.0 => 2,
                Some(k) if k >= 1.0 => 3,
                Some(_) => 4,
            };
            let mut here = [[0.0_f64; 4]; 3];
            for frac in placements {
                let m = frac.map(|f| f * h);
                let mut g = Graph::new(Unit::Millimetre);
                let mut root = (s.build)(&mut g)?;
                let mut r = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                if s.turned {
                    root = g.add(Node::Transform(Transform::new(root).turned(TURN.0, TURN.1)))?;
                    r = rotation(TURN.0, TURN.1);
                }
                root = at(&mut g, root, m)?;
                let want = placed(s.props, r, m);
                let sdf = evaluate(&g, root, &settings(h)?)?;
                let e = means(&sdf)?.map(|got| errors(got, &want, s.size));
                runs[class] += 1;
                cases += 1;
                match apart(&sdf)? {
                    Some(d) => far = [0, 1, 2].map(|k| far[k].max(d[k])),
                    None => refused += 1,
                }
                for k in 0..3 {
                    for q in 0..4 {
                        here[k][q] = here[k][q].max(e[k][q]);
                        if k > 0 && q < 3 && e[k][q] > e[0][q] + 1e-9 {
                            worse[class][k - 1][q] += 1;
                        }
                    }
                }
            }
            for (k, mean) in MEANS.iter().enumerate() {
                let line: Vec<String> = (0..4)
                    .filter(|q| k > 0 || *q < 3)
                    .map(|q| format!("{} {:.4e}", QUANTITIES[q], here[k][q]))
                    .collect();
                println!("mass {} 1/{n} {mean}: {}", s.name, line.join(", "));
                for q in 0..4 {
                    worst[class][k][q] = worst[class][k][q].max(here[k][q]);
                }
            }
        }
    }
    let classes = [
        "solids at 1/50 and 1/100",
        "solids at 1/12.5 and 1/25",
        "plates of 2 voxels and more",
        "plates of 1 voxel to 2",
        "plates under 1 voxel",
    ];
    for (class, name) in classes.iter().enumerate() {
        for (k, mean) in MEANS.iter().enumerate() {
            let w = worst[class][k];
            println!(
                "RESULT mass {name}, worst {mean}: volume {:.4e}, centroid {:.4e}, inertia {:.4e}{}",
                w[0],
                w[1],
                w[2],
                if k > 0 { format!(", area {:.4e}", w[3]) } else { String::new() }
            );
            if k > 0 {
                let [v, c, i] = worse[class][k - 1];
                println!(
                    "RESULT mass {name}, {mean} worse than share in {v} volumes, {c} centroids, {i} inertias of {} runs",
                    runs[class]
                );
            }
        }
    }
    println!(
        "RESULT mass, pentola's shares against stampo's: {cases} cases, {refused} refused by both, worst apart volume {:.1e}, centroid {:.1e}, inertia {:.1e}",
        far[0], far[1], far[2]
    );
    Ok(())
}

/// M1's impeller against arris's integral over its fused B-rep, as Q22c printed it
/// (`spikes/q22c-m1-reference/OUTPUT.txt`, "M1 fused").
pub fn m1(path: &str, h: f64) -> Result<(), BoxError> {
    let (g, root) = crate::read(path)?;
    let (across, along) = (7390948.849038, 14471881.842411);
    let want = Props {
        volume: 20448.460309024,
        area: 15494.669580159,
        centroid: [0.0, 0.0, -0.091202698],
        inertia: [[across, 0.0, 0.0], [0.0, across, 0.0], [0.0, 0.0, along]],
    };
    let sdf = evaluate(&g, root, &settings(h)?)?;
    let got = means(&sdf)?;
    let [v, c, i] = apart(&sdf)?.ok_or("no volume")?;
    println!(
        "RESULT mass {} h {h}, pentola's shares against stampo's: apart volume {v:.1e}, centroid {c:.1e}, inertia {i:.1e}",
        stem(path)
    );
    for (mean, p) in MEANS.iter().zip(got) {
        let [v, c, i, a] = errors(p, &want, 80.0);
        println!(
            "mass {} h {h} {mean}: volume {v:.4e}, centroid {c:.4e}, inertia {i:.4e}{}",
            stem(path),
            if a.is_nan() { String::new() } else { format!(", area {a:.4e}") }
        );
    }
    Ok(())
}
