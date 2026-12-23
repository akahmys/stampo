//! Offsets and shells against closed forms: every voxel of the lattice around the solid, its
//! value against the exact distance to the solid's surface, worked out here and not by
//! stampo, less the offset, or the shell's max(d, −d − t), clamped to the band.

use stampo::q39::brodo::grid::Grid;
use stampo::q39::{colino, pentola};
use stampo::q39::{self, NEAR, OFFSET, REPAIRED};
use stampo::{Mesh, Unit, evaluate};
use stampo_param::primitives::{cuboid, sphere, torus};
use stampo_param::{
    Closing, Cylinder, Difference, Graph, Node, NodeId, Opening, Transform, Union,
};

use crate::mass::rotation;
use crate::{BoxError, PENTOLA, PENTOLA_REPAIRED, settings};

type Build = Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>;
type Exact = Box<dyn Fn([f64; 3]) -> f64>;

pub fn apart(p: [f64; 3], q: [f64; 3]) -> f64 {
    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt()
}

/// The distance to a box of half-extents `half` about the origin, exact in and out.
fn to_box(p: [f64; 3], half: [f64; 3]) -> f64 {
    let q = [0, 1, 2].map(|k| p[k].abs() - half[k]);
    let out = q.map(|x| x.max(0.0));
    (out[0].powi(2) + out[1].powi(2) + out[2].powi(2)).sqrt() + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The distance in the plane to a closed polygon, its corners anticlockwise.
fn to_polygon([x, y]: [f64; 2], corners: &[[f64; 2]]) -> f64 {
    let (mut least, mut inside) = (f64::INFINITY, false);
    for (a, b) in corners.iter().zip(corners.iter().cycle().skip(1)) {
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [x - a[0], y - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        least = least.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
        if (a[1] > y) != (b[1] > y) && x < a[0] + (y - a[1]) * e[0] / e[1] {
            inside = !inside;
        }
    }
    if inside { -least } else { least }
}

/// A plane region at distance `d`, extruded about z = 0 to half its height.
fn extruded(d: f64, z: f64, half: f64) -> f64 {
    let dz = z.abs() - half;
    d.max(0.0).hypot(dz.max(0.0)) + d.max(dz).min(0.0)
}

struct Solid {
    name: &'static str,
    build: Build,
    exact: Exact,
}

/// Solids each exercising a property an offset may depend on: sharp convex edges, a concave
/// edge and a union's seam, curved faces, a hole, a wall thinner than two voxels.
fn solids() -> Vec<Solid> {
    let ell = [[-10.0, -8.0], [10.0, -8.0], [10.0, 0.0], [-2.0, 0.0], [-2.0, 9.0], [-10.0, 9.0]];
    vec![
        Solid {
            name: "box",
            build: Box::new(|g| Ok(cuboid(g, [20.0, 16.0, 12.0])?)),
            exact: Box::new(|p| to_box(p, [10.0, 8.0, 6.0])),
        },
        Solid {
            name: "L",
            build: Box::new(|g| {
                let mut both = Vec::new();
                for (size, at) in
                    [([20.0, 8.0, 14.0], [0.0, -4.0, 0.0]), ([8.0, 17.0, 14.0], [-6.0, 0.5, 0.0])]
                {
                    let b = cuboid(g, size)?;
                    both.push(g.add(Node::Transform(Transform::new(b).moved(at)))?);
                }
                Ok(g.add(Node::Union(Union::new(both)))?)
            }),
            exact: Box::new(move |[x, y, z]| extruded(to_polygon([x, y], &ell), z, 7.0)),
        },
        Solid {
            name: "cylinder",
            build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(9.0, -7.0, 7.0)))?)),
            exact: Box::new(|[x, y, z]| extruded(x.hypot(y) - 9.0, z, 7.0)),
        },
        Solid {
            name: "sphere",
            build: Box::new(|g| Ok(sphere(g, 9.0)?)),
            exact: Box::new(|p| apart(p, [0.0; 3]) - 9.0),
        },
        Solid {
            name: "torus",
            build: Box::new(|g| Ok(torus(g, 10.0, 4.0)?)),
            exact: Box::new(|[x, y, z]| (x.hypot(y) - 10.0).hypot(z) - 4.0),
        },
        Solid {
            name: "tube",
            build: Box::new(|g| {
                let a = g.add(Node::Cylinder(Cylinder::new(11.0, -7.0, 7.0)))?;
                let b = g.add(Node::Cylinder(Cylinder::new(5.0, -9.0, 9.0)))?;
                Ok(g.add(Node::Difference(Difference::new(a, b)))?)
            }),
            exact: Box::new(|[x, y, z]| extruded((x.hypot(y) - 8.0).abs() - 3.0, z, 7.0)),
        },
        Solid {
            name: "plate 1.5",
            build: Box::new(|g| Ok(cuboid(g, [20.0, 20.0, 1.5])?)),
            exact: Box::new(|p| to_box(p, [10.0, 10.0, 0.75])),
        },
    ]
}

/// How the solid lies on the lattice: a turn, and a move.
const PLACES: [(&str, Option<([f64; 3], f64)>, [f64; 3]); 3] = [
    ("off the lattice", None, [0.137, 0.271, 0.311]),
    ("a quarter off", None, [0.25, 0.25, 0.25]),
    ("turned", Some(([1.0, 2.0, 3.0], 0.7)), [0.0371, 0.0529, 0.0613]),
];

/// The means measured: stampo's, stampo's on the repaired mesh, pentola's on the unrepaired
/// and on the repaired.
const MODES: [(&str, u32); 4] = [
    ("stampo", 0),
    ("stampo repaired", REPAIRED),
    ("pentola", PENTOLA),
    ("pentola repaired", PENTOLA_REPAIRED),
];

/// The largest error in voxels, the mean, and the voxels on the wrong side with the farthest
/// true value among them, in voxels.
#[derive(Clone, Copy, Default)]
struct Error {
    worst: f64,
    sum: f64,
    count: u64,
    wrong: u64,
    farthest: f64,
}

impl Error {
    fn add(&mut self, got: f64, want: f64, h: f64) {
        let e = (got - want).abs() / h;
        self.worst = self.worst.max(e);
        self.sum += e;
        self.count += 1;
        // The f32's own rounding aside.
        if (got < 0.0) != (want < 0.0) && want.abs() > 1e-6 * h {
            self.wrong += 1;
            self.farthest = self.farthest.max(want.abs() / h);
        }
    }

    fn with(&mut self, o: &Self) {
        self.worst = self.worst.max(o.worst);
        self.sum += o.sum;
        self.count += o.count;
        self.wrong += o.wrong;
        self.farthest = self.farthest.max(o.farthest);
    }
}

/// `grid` against `want` at every voxel within `reach` of the origin.
fn against(
    grid: &Grid<f32>,
    h: f64,
    reach: f64,
    want: impl Fn([f64; 3]) -> f64,
) -> Result<Error, BoxError> {
    let band = f64::from(grid.field().background());
    let n = (reach / h).ceil() as i32;
    let mut e = Error::default();
    for z in -n..n {
        for y in -n..n {
            for x in -n..n {
                let p = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                let got = f64::from(grid.value_at([x, y, z])?);
                e.add(got, want(p).clamp(-band, band), h);
            }
        }
    }
    Ok(e)
}

/// `p` taken back to the solid's own place.
fn back(p: [f64; 3], turn: Option<([f64; 3], f64)>, by: [f64; 3]) -> [f64; 3] {
    let q = [0, 1, 2].map(|k| p[k] - by[k]);
    match turn {
        None => q,
        Some((axis, angle)) => {
            let r = rotation(axis, angle);
            [0, 1, 2].map(|i| r[0][i] * q[0] + r[1][i] * q[1] + r[2][i] * q[2])
        }
    }
}

enum Op {
    Offset(f64),
    Shell(f64),
}

pub fn closed_forms() -> Result<(), BoxError> {
    let ops = [
        ("offset 4.3", Op::Offset(4.3)),
        ("offset 0.4", Op::Offset(0.4)),
        ("offset -0.4", Op::Offset(-0.4)),
        ("offset -2.7", Op::Offset(-2.7)),
        ("shell 2.3", Op::Shell(2.3)),
        ("shell 0.6", Op::Shell(0.6)),
    ];
    // Over every solid and operation, by placement.
    let mut total = [[Error::default(); 4]; 3];
    let (mut cases, mut worse) = (0, [0; 4]);
    for h in [1.0, 0.5] {
        for s in solids() {
            for (k, (place, turn, by)) in PLACES.into_iter().enumerate() {
                let by = by.map(|x| x * h);
                let mut g = Graph::new(Unit::Millimetre);
                let mut t = Transform::new((s.build)(&mut g)?).moved(by);
                if let Some((axis, angle)) = turn {
                    t = t.turned(axis, angle);
                }
                let root = g.add(Node::Transform(t))?;
                let sdf = evaluate(&g, root, &settings(h)?)?;
                for (name, op) in &ops {
                    let mut line = Vec::new();
                    let mut ours = 0.0;
                    cases += 1;
                    for (m, (mode, flags)) in MODES.into_iter().enumerate() {
                        q39::set(flags);
                        let grid = match op {
                            Op::Offset(r) => q39::shifted(&sdf, *r)?,
                            Op::Shell(t) => q39::hollowed(&sdf, *t)?,
                        };
                        q39::set(0);
                        let e = against(&grid, h, 26.0, |p| {
                            let d = (s.exact)(back(p, turn, by));
                            match op {
                                Op::Offset(r) => d - r,
                                Op::Shell(t) => d.max(-d - t),
                            }
                        })?;
                        if m == 0 {
                            ours = e.worst;
                        }
                        worse[m] += usize::from(e.worst > ours + 1e-6);
                        total[k][m].with(&e);
                        line.push(format!("{mode} {:.3e} ({} wrong)", e.worst, e.wrong));
                    }
                    println!("offset {} {place} h {h} {name}: {}", s.name, line.join(", "));
                }
            }
        }
    }
    for (k, (place, ..)) in PLACES.iter().enumerate() {
        for (m, (mode, _)) in MODES.iter().enumerate() {
            let e = total[k][m];
            println!(
                "RESULT offset {place} {mode}: worst {:.4e} voxels, mean {:.4e}, {} of {} voxels on the wrong side, the farthest {:.4e} from the surface",
                e.worst, e.sum / e.count as f64, e.wrong, e.count, e.farthest
            );
        }
    }
    for (m, (mode, _)) in MODES.iter().enumerate().skip(1) {
        println!("RESULT offset {mode}: worse than stampo by 1e-6 voxels in {} of {cases} cases", worse[m]);
    }
    Ok(())
}

/// A box opened by 3, its edges rounded, and closed by 3, itself: each by stampo's two steps
/// with its own Hermite data between, on either's grids, and by pentola's alone.
pub fn opened() -> Result<(), BoxError> {
    let r = 3.0;
    for (place, turn, by) in PLACES {
        for h in [1.0, 0.5] {
            for closing in [false, true] {
                let by = by.map(|x| x * h);
                let mut g = Graph::new(Unit::Millimetre);
                let b = cuboid(&mut g, [20.0, 16.0, 12.0])?;
                let mut t = Transform::new(b).moved(by);
                if let Some((axis, angle)) = turn {
                    t = t.turned(axis, angle);
                }
                let b = g.add(Node::Transform(t))?;
                let node = if closing {
                    Node::Closing(Closing::new(b, r))
                } else {
                    Node::Opening(Opening::new(b, r))
                };
                let root = g.add(node)?;
                let want = |p: [f64; 3]| {
                    let q = back(p, turn, by);
                    if closing {
                        to_box(q, [10.0, 8.0, 6.0])
                    } else {
                        to_box(q, [7.0, 5.0, 3.0]) - r
                    }
                };
                let mut line = Vec::new();
                for (mode, flags) in MODES {
                    q39::set(flags);
                    let sdf = evaluate(&g, root, &settings(h)?)?;
                    q39::set(0);
                    let e = against(&sdf.grid, h, 20.0, want)?;
                    line.push(format!("{mode} {:.4e} ({} wrong)", e.worst, e.wrong));
                }
                let solid = evaluate(&g, b, &settings(h)?)?;
                let set = solid.hermite.as_ref();
                let theirs = pentola::sdf::Sdf::from_parts(solid.grid.clone(), q39::meta(h))?;
                let options = pentola::offset::Options::new();
                let alone = if closing {
                    pentola::offset::closing(theirs, set, r, &options)?
                } else {
                    pentola::offset::opening(theirs, set, r, &options)?
                };
                let e = against(alone.grid(), h, 20.0, want)?;
                line.push(format!("pentola alone {:.4e} ({} wrong)", e.worst, e.wrong));
                let name = if closing { "closing" } else { "opening" };
                println!("RESULT {name} box {place} h {h}: {}", line.join(", "));
            }
        }
    }
    Ok(())
}

/// A voxel's centre on the mesh itself, its solid's value just below zero: the sign an offset
/// by zero, a blend's operand redistanced, gives it.
pub fn sign() -> Result<(), BoxError> {
    let h = 1.0;
    // A box whose top lies on the centres of a layer of voxels, z = 4.5, but for a part in
    // 10⁷ the f32 of the crossing's fraction may drop.
    for past in [0.0, 1e-9, 1e-8, 1e-7] {
        let mut g = Graph::new(Unit::Millimetre);
        let b = cuboid(&mut g, [12.0, 12.0, 9.0])?;
        let b = g.add(Node::Transform(Transform::new(b).moved([0.2, 0.3, past])))?;
        let sdf = evaluate(&g, b, &settings(h)?)?;
        let v = [0, 0, 4];
        let phi = sdf.grid.value_at(v)?;
        let mut line = Vec::new();
        for (mode, flags) in [("stampo", 0), ("pentola", PENTOLA)] {
            q39::set(flags);
            let out = q39::shifted(&sdf, 0.0)?.value_at(v)?;
            line.push(format!("{mode} {out:e}, inside {}", out < 0.0));
        }
        q39::set(0);
        println!("sign a face {past:e} past a centre: φ {phi:e}, inside {}; {}", phi < 0.0, line.join("; "));
    }
    // The same by hand: one triangle through the centre of voxel (0, 0, 0), its value −10⁻⁶.
    let mesh = || Mesh {
        vertices: vec![[-9.0, -9.0, 0.5], [9.0, -9.0, 0.5], [0.5, 9.0, 0.5]],
        triangles: vec![[0, 1, 2]],
    };
    for (mode, flags) in [("stampo", 0), ("pentola", NEAR | OFFSET)] {
        q39::set(flags);
        let (d, _) = q39::Search::new(mesh(), h).nearest([0.5; 3], 3.0);
        q39::set(0);
        println!("sign the search alone, {mode}: distance {d:e}");
    }
    let given = mesh();
    let near = pentola::offset::Near::new(&colino::mesh::Mesh::new(given.vertices, given.triangles))?;
    let mut grid = Grid::new(3.0_f32);
    grid.edit(|e| e.activate([0, 0, 0]).map(|_| ()))?;
    grid.par_update_leaves(|_, _, out| -> Result<(), BoxError> {
        out.fill(-1e-6);
        Ok(())
    })?;
    let one = pentola::sdf::Sdf::from_parts(grid, q39::meta(h))?;
    let out = pentola::offset::offset_from(one, &near, 0.0, &pentola::offset::Options::new())?;
    let got = out.grid().value_at([0, 0, 0])?;
    println!("RESULT sign: φ −1e-6 at distance 0, pentola's offset by 0 gives {got:?}, inside {}", got < 0.0);
    Ok(())
}
