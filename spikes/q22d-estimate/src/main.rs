//! Q22d: the factor k by which an estimate of a solid's mass properties' error must be
//! taken to lie at or above the error, for three estimates: E1, the difference from the same
//! at twice the voxel (`stampino::mass::estimated` as `copy.patch` has it); E2, that or the
//! spread from the solid moved by half a voxel, the larger; E3, that or the spread from it
//! moved by (¼, ½, ¾) of one too. Measured on the fixtures of `crates/stampino/tests/mass.rs`
//! as `copy.patch`'s tree has them, copied whole (closed forms by the parallel-axis theorem),
//! at three placements and voxels of 1/25, 1/50 and 1/100 of the largest dimension: k the
//! largest ratio of error to estimate times 1.5, up to the next half; then checked at a
//! fourth placement, not measured.

use stampino::mass::{Matrix3, estimated};
use stampino::{MassProperties, Unit, evaluate, mass_properties};
use stampino_param::primitives::{cuboid, sphere, torus};
use stampino_param::{Cylinder, Graph, Node, NodeId, Revolution, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// The plates' thicknesses are in voxels of 1/50.
const ACROSS: f64 = 50.0;
/// The placements k is measured at, in fractions of a voxel.
const FIT: [[f64; 3]; 3] = [[0.0, 0.0, 0.0], [0.5, 0.5, 0.5], [0.0371, 0.0529, 0.0613]];
/// The one it is checked at.
const CHECK: [f64; 3] = [0.2718, 0.6180, 0.4142];
const SIZES: [f64; 3] = [25.0, 50.0, 100.0];
/// k's margin over the largest ratio measured.
const MARGIN: f64 = 1.5;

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
    Part { volume: v, centroid: [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i])), inertia: diagonal([b * b + c * c, a * a + c * c, a * a + b * b].map(|s| v * s / 12.0)) }
}

/// A tube about z of radii `r1` to `r2` from `z1` to `z2`: about z V(r1² + r2²)/2, across
/// V(3(r1² + r2²) + h²)/12.
fn tube(r1: f64, r2: f64, z1: f64, z2: f64) -> Part {
    let h = z2 - z1;
    let v = PI * (r2 * r2 - r1 * r1) * h;
    let s = r1 * r1 + r2 * r2;
    let across = v * (3.0 * s + h * h) / 12.0;
    Part { volume: v, centroid: [0.0, 0.0, 0.5 * (z1 + z2)], inertia: diagonal([across, across, v * s / 2.0]) }
}

/// Parts added (`sign` 1) or taken away (−1), by the parallel-axis theorem about the whole's
/// centroid.
fn combined(parts: &[(f64, Part)]) -> Part {
    let volume: f64 = parts.iter().map(|(s, p)| s * p.volume).sum();
    let centroid = [0, 1, 2].map(|i| parts.iter().map(|(s, p)| s * p.volume * p.centroid[i]).sum::<f64>() / volume);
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
    #[allow(dead_code)]
    plate: Option<f64>,
}

const TURN: ([f64; 3], f64) = ([1.0, 2.0, 3.0], 0.7);

fn fixtures() -> Vec<Fixture> {
    let mut out = vec![
        Fixture { name: "cylinder".into(), build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)), size: 2.0, part: tube(0.0, 1.0, 0.0, 2.0), turn: None, plate: None },
        Fixture {
            name: "sphere".into(),
            build: Box::new(|g| Ok(sphere(g, 1.0)?)),
            size: 2.0,
            // 2/5 m r².
            part: Part { volume: 4.0 / 3.0 * PI, centroid: [0.0; 3], inertia: diagonal([0.4 * 4.0 / 3.0 * PI; 3]) },
            turn: None,
            plate: None,
        },
        Fixture {
            name: "torus".into(),
            build: Box::new(|g| Ok(torus(g, 1.5, 0.5)?)),
            size: 4.0,
            // V = 2π²Ra²; about z V(R² + 3a²/4), across V(R²/2 + 5a²/8).
            part: {
                let (r, a) = (1.5_f64, 0.5_f64);
                let v = 2.0 * PI * PI * r * a * a;
                Part { volume: v, centroid: [0.0; 3], inertia: diagonal([v * (r * r / 2.0 + 5.0 * a * a / 8.0), v * (r * r / 2.0 + 5.0 * a * a / 8.0), v * (r * r + 0.75 * a * a)]) }
            },
            turn: None,
            plate: None,
        },
        Fixture {
            name: "hollow cylinder".into(),
            build: Box::new(|g| Ok(g.add(Node::Revolution(Revolution::new(vec![[0.5, 0.0], [1.0, 0.0], [1.0, 2.0], [0.5, 2.0]])))?)),
            size: 2.0,
            part: tube(0.5, 1.0, 0.0, 2.0),
            turn: None,
            plate: None,
        },
        Fixture {
            name: "boss".into(),
            build: Box::new(|g| {
                let b = cuboid(g, [6.0, 6.0, 2.0])?;
                let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
                let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
                Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
            }),
            size: 6.0,
            part: combined(&[(1.0, block([-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])), (1.0, tube(0.0, 1.5, 0.0, 3.0))]),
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
            part: combined(&[(1.0, block([0.0; 3], [4.0, 2.0, 2.0])), (1.0, block([0.0; 3], [2.0, 2.0, 4.0])), (-1.0, block([0.0; 3], [2.0, 2.0, 2.0]))]),
            turn: None,
            plate: None,
        },
    ];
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

/// A fixture at `n` voxels across, moved by `off` voxels: its graph, root, closed form, voxel.
fn graph(f: &Fixture, n: f64, off: [f64; 3]) -> Result<(Graph, NodeId, Part, f64), BoxError> {
    let h = f.size / n;
    let mut g = Graph::new(Unit::Millimetre);
    let mut root = (f.build)(&mut g)?;
    let mut r = diagonal([1.0; 3]);
    if let Some((axis, angle)) = f.turn {
        root = g.add(Node::Transform(Transform::new(root).turned(axis, angle)))?;
        r = rotation(axis, angle);
    }
    let m = off.map(|o| o * h);
    root = g.add(Node::Transform(Transform::new(root).moved(m)))?;
    Ok((g, root, placed(f.part, &r, m), h))
}

fn absolute(got: &MassProperties, want: &Part) -> [f64; 3] {
    let dc = (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt();
    let di = (0..3).flat_map(|i| (0..3).map(move |j| (i, j))).map(|(i, j)| (got.inertia[i][j] - want.inertia[i][j]).powi(2)).sum::<f64>().sqrt();
    [(got.volume - want.volume).abs(), dc, di]
}

const QUANTITIES: [&str; 3] = ["volume", "centroid", "inertia"];
/// The estimates set against each other: E1 the difference at 2h alone; E2 that or the
/// spread over the solid moved by half a voxel, the larger; E3 that or the spread over it
/// moved by (¼, ½, ¾) of one too.
const ESTIMATES: [&str; 3] = ["E1", "E2", "E3"];
const PHASES: [[f64; 3]; 2] = [[0.5, 0.5, 0.5], [0.25, 0.5, 0.75]];

/// |ΔV|, |Δc|, ‖ΔI‖ between two properties, `b`'s centroid moved back by `shift`.
fn apart(a: &MassProperties, b: &MassProperties, shift: [f64; 3]) -> [f64; 3] {
    let dc = (0..3).map(|i| (a.centroid[i] - (b.centroid[i] - shift[i])).powi(2)).sum::<f64>().sqrt();
    let di = (0..3).flat_map(|i| (0..3).map(move |j| (i, j))).map(|(i, j)| (a.inertia[i][j] - b.inertia[i][j]).powi(2)).sum::<f64>().sqrt();
    [(a.volume - b.volume).abs(), dc, di]
}

/// Each run's error over each estimate, per quantity: [estimate][quantity].
fn ratios(f: &Fixture, n: f64, off: [f64; 3]) -> Result<[[f64; 3]; 3], BoxError> {
    let (g, root, want, h) = graph(f, n, off)?;
    let settings = stampino::Settings::new(h, stampino::Settings::DEFAULT_BAND)?;
    let e = estimated(&g, root, &settings)?;
    let err = absolute(&e.properties, &want);
    let mut est = [[e.volume, e.centroid, e.inertia]; 3];
    for (p, phase) in PHASES.iter().enumerate() {
        let shift = phase.map(|x| x * h);
        let mut g2 = g.clone();
        let moved = g2.add(Node::Transform(Transform::new(root).moved(shift)))?;
        let m = mass_properties(&evaluate(&g2, moved, &settings)?)?;
        let spread = apart(&e.properties, &m, shift);
        for k in (p + 1)..3 {
            for q in 0..3 {
                est[k][q] = est[k][q].max(spread[q]);
            }
        }
    }
    Ok([0, 1, 2].map(|k| [0, 1, 2].map(|q| err[q] / est[k][q])))
}

fn main() -> Result<(), BoxError> {
    let mut worst: [[(f64, String); 3]; 3] = std::array::from_fn(|_| std::array::from_fn(|_| (0.0, String::new())));
    for f in fixtures() {
        for &n in &SIZES {
            for off in FIT {
                let r = ratios(&f, n, off)?;
                for k in 0..3 {
                    println!("fit {} {} 1/{n} at {off:?}: error over estimate {:.4} {:.4} {:.4}", ESTIMATES[k], f.name, r[k][0], r[k][1], r[k][2]);
                    for q in 0..3 {
                        if r[k][q] > worst[k][q].0 {
                            worst[k][q] = (r[k][q], format!("{} 1/{n} at {off:?}", f.name));
                        }
                    }
                }
            }
        }
    }
    let mut kk = [0.0_f64; 3];
    for k in 0..3 {
        for q in 0..3 {
            // The largest ratio times the margin, up to the next half.
            let factor = (worst[k][q].0 * MARGIN * 2.0).ceil() / 2.0;
            kk[k] = kk[k].max(factor);
            println!("{} {}: the largest error over estimate {:.4}, at {}; k {:.1}", ESTIMATES[k], QUANTITIES[q], worst[k][q].0, worst[k][q].1, factor);
        }
        println!("{} k for every quantity: {:.1}", ESTIMATES[k], kk[k]);
    }
    let mut past = [0; 3];
    let mut most = [[0.0_f64; 3]; 3];
    for f in fixtures() {
        for &n in &SIZES {
            let r = ratios(&f, n, CHECK)?;
            for k in 0..3 {
                println!("check {} {} 1/{n}: error over estimate {:.4} {:.4} {:.4}", ESTIMATES[k], f.name, r[k][0], r[k][1], r[k][2]);
                for q in 0..3 {
                    most[k][q] = most[k][q].max(r[k][q]);
                    if r[k][q] > kk[k] {
                        past[k] += 1;
                        println!("check {} {} 1/{n}: {} past k, {:.4}", ESTIMATES[k], f.name, QUANTITIES[q], r[k][q]);
                    }
                }
            }
        }
    }
    for k in 0..3 {
        println!("check {}: the largest error over estimate {:.4} {:.4} {:.4}; {} past k {:.1}", ESTIMATES[k], most[k][0], most[k][1], most[k][2], past[k], kk[k]);
    }
    Ok(())
}
