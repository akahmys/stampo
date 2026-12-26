//! Offsets and shells against closed forms: every voxel of the lattice around the solid, its
//! value against the exact distance to the solid's surface, worked out here and not by
//! stampo, less the offset, or the shell's max(d, −d − t), clamped to the band.

use stampo::brodo::grid::Grid;

use stampo_param::primitives::{cuboid, sphere, torus};
use stampo_param::{Cylinder, Difference, Graph, Node, NodeId, Transform, Union};

use crate::{BoxError, rotation};

type Build = Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError> + Sync>;
type Exact = Box<dyn Fn([f64; 3]) -> f64 + Sync>;

pub fn apart(p: [f64; 3], q: [f64; 3]) -> f64 {
    (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>().sqrt()
}

/// The distance to a box of half-extents `half` about the origin, exact in and out.
pub fn to_box(p: [f64; 3], half: [f64; 3]) -> f64 {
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

pub struct Solid {
    pub name: &'static str,
    pub build: Build,
    pub exact: Exact,
}

/// Solids each exercising a property an offset may depend on: sharp convex edges, a concave
/// edge and a union's seam, curved faces, a hole, a wall thinner than two voxels.
pub fn solids() -> Vec<Solid> {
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
pub const PLACES: [(&str, Option<([f64; 3], f64)>, [f64; 3]); 3] = [
    ("off the lattice", None, [0.137, 0.271, 0.311]),
    ("a quarter off", None, [0.25, 0.25, 0.25]),
    ("turned", Some(([1.0, 2.0, 3.0], 0.7)), [0.0371, 0.0529, 0.0613]),
];

/// The largest error in voxels, the mean, and the voxels on the wrong side with the farthest
/// true value among them, in voxels.
#[derive(Clone, Copy, Default)]
pub struct Error {
    pub worst: f64,
    pub sum: f64,
    pub count: u64,
    pub wrong: u64,
    pub farthest: f64,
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

    pub fn with(&mut self, o: &Self) {
        self.worst = self.worst.max(o.worst);
        self.sum += o.sum;
        self.count += o.count;
        self.wrong += o.wrong;
        self.farthest = self.farthest.max(o.farthest);
    }
}

/// `grid` against `want` at every voxel within `reach` of the origin.
pub fn against(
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
pub fn back(p: [f64; 3], turn: Option<([f64; 3], f64)>, by: [f64; 3]) -> [f64; 3] {
    let q = [0, 1, 2].map(|k| p[k] - by[k]);
    match turn {
        None => q,
        Some((axis, angle)) => {
            let r = rotation(axis, angle);
            [0, 1, 2].map(|i| r[0][i] * q[0] + r[1][i] * q[1] + r[2][i] * q[2])
        }
    }
}
