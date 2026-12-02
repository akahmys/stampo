//! Q35, part 1: a chamfer's field under three meanings of its distance `c`, measured on
//! analytic operands (spikes/q35-chamfer/REPORT.md).
//!
//! Every chamfer here is written in the union's form, the others by negation:
//! union(a, b) = min(a, b, (a + b − c·k(n_a·n_b)) / √2), intersection(a, b) =
//! −union(−a, −b), difference(a, b) = intersection(a, −b). `n_a·n_b` is the dot product of
//! the operands' unit gradients, `−cos α` for an empty wedge of angle α between two planes,
//! and `k` the meaning's factor:
//!
//! - `distance`: k = 1, the bevel meets each face at a distance `c` from the other face;
//! - `setback`:  k = sin α = √(1 − (n_a·n_b)²), at a length `c` along each face from the edge;
//! - `offset`:   k = 1 + cos α = 1 − n_a·n_b, where the faces offset by `c` meet, feet dropped.

mod part2;

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

type V = [f64; 3];

fn add(p: V, q: V) -> V {
    [p[0] + q[0], p[1] + q[1], p[2] + q[2]]
}
fn sub(p: V, q: V) -> V {
    [p[0] - q[0], p[1] - q[1], p[2] - q[2]]
}
fn mul(p: V, s: f64) -> V {
    [p[0] * s, p[1] * s, p[2] * s]
}
fn dot(p: V, q: V) -> f64 {
    p[0] * q[0] + p[1] * q[1] + p[2] * q[2]
}
fn norm(p: V) -> f64 {
    dot(p, p).sqrt()
}
fn unit(p: V) -> V {
    mul(p, 1.0 / norm(p))
}

#[derive(Clone, Copy, Debug)]
enum Def {
    Distance,
    Setback,
    Offset,
}
const DEFS: [Def; 3] = [Def::Distance, Def::Setback, Def::Offset];

impl Def {
    fn k(self, dot_ab: f64) -> f64 {
        match self {
            Def::Distance => 1.0,
            Def::Setback => (1.0 - dot_ab * dot_ab).max(0.0).sqrt(),
            Def::Offset => 1.0 - dot_ab,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Union,
    Intersection,
}

/// The chamfer of values `a`, `b` whose unit gradients have dot product `d`.
fn chamfer(op: Op, def: Def, c: f64, a: f64, b: f64, d: f64) -> f64 {
    let k = def.k(d);
    match op {
        Op::Union => a.min(b).min((a + b - c * k) * FRAC_1_SQRT_2),
        Op::Intersection => a.max(b).max((a + b + c * k) * FRAC_1_SQRT_2),
    }
}

/// The smallest band, as a multiple of `c` by steps of 0.01 up to 8, at and past which
/// clamping the operands `a`, `b` to it leaves the chamfer clamped to it unchanged: the
/// band a grid's operands must be evaluated at. 8 means none up to there.
fn needed_band(op: Op, def: Def, c: f64, a: f64, b: f64, d: f64) -> f64 {
    let exact = chamfer(op, def, c, a, b, d);
    let mut need = 0.0;
    for m in 1..=800 {
        let band = f64::from(m) * 0.01 * c;
        let clamped = chamfer(op, def, c, a.clamp(-band, band), b.clamp(-band, band), d);
        if (clamped.clamp(-band, band) - exact.clamp(-band, band)).abs() > 1e-12 {
            need = f64::from(m + 1) * 0.01;
        }
    }
    need
}

// ---------------------------------------------------------------- planes (2D, z = 0)

struct Planes {
    e: V,
    alpha: f64,
    na: V,
    nb: V,
    da: V,
    db: V,
}

impl Planes {
    /// Two half-planes whose union leaves an empty wedge of angle `alpha` at `e`.
    fn new(alpha: f64) -> Self {
        let (s, c) = alpha.sin_cos();
        Planes {
            e: [0.13, 0.07, 0.0],
            alpha,
            na: [0.0, 1.0, 0.0],
            nb: [s, -c, 0.0],
            da: [1.0, 0.0, 0.0],
            db: [c, s, 0.0],
        }
    }
    fn ab(&self, p: V) -> (f64, f64) {
        let q = sub(p, self.e);
        (dot(self.na, q), dot(self.nb, q))
    }
    /// The union-form field: for an intersection the operands are negated, the dot the same.
    fn field(&self, op: Op, def: Def, c: f64, p: V) -> f64 {
        let (a, b) = self.ab(p);
        let d = dot(self.na, self.nb);
        match op {
            Op::Union => chamfer(op, def, c, a, b, d),
            Op::Intersection => chamfer(op, def, c, -a, -b, d),
        }
    }
    /// Exact signed distance to the union of the two half-planes with its empty wedge's
    /// corner cut by the bevel of `def`: positive in the cut wedge `C`, a convex region.
    fn reference(&self, def: Def, c: f64, p: V) -> f64 {
        let (a, b) = self.ab(p);
        let k = def.k(dot(self.na, self.nb));
        let t = c * k / self.alpha.sin();
        let fa = add(self.e, mul(self.da, t));
        let fb = add(self.e, mul(self.db, t));
        let gn = norm(add(self.na, self.nb));
        let g = (a + b - c * k) / gn;
        if a >= 0.0 && b >= 0.0 && g >= 0.0 {
            return a.min(b).min(g);
        }
        let d = ray(p, fa, self.da).min(segment(p, fa, fb)).min(ray(p, fb, self.db));
        -d
    }
    fn boundary(&self, def: Def, c: f64) -> Vec<V> {
        let k = def.k(dot(self.na, self.nb));
        let t = c * k / self.alpha.sin();
        let fa = add(self.e, mul(self.da, t));
        let fb = add(self.e, mul(self.db, t));
        let mut out = Vec::new();
        for i in 0..=200 {
            let s = f64::from(i) / 200.0;
            out.push(add(fa, mul(sub(fb, fa), s)));
            out.push(add(fa, mul(self.da, 3.0 * s)));
            out.push(add(fb, mul(self.db, 3.0 * s)));
        }
        out
    }
}

fn ray(p: V, o: V, d: V) -> f64 {
    let s = dot(sub(p, o), d).max(0.0);
    norm(sub(p, add(o, mul(d, s))))
}
fn segment(p: V, a: V, b: V) -> f64 {
    let ab = sub(b, a);
    let s = (dot(sub(p, a), ab) / dot(ab, ab)).clamp(0.0, 1.0);
    norm(sub(p, add(a, mul(ab, s))))
}

fn gradient(f: impl Fn(V) -> f64, p: V, step: f64) -> V {
    let mut g = [0.0; 3];
    for (i, gi) in g.iter_mut().enumerate() {
        let (mut q, mut r) = (p, p);
        q[i] += step;
        r[i] -= step;
        *gi = (f(q) - f(r)) / (2.0 * step);
    }
    g
}

fn planes() {
    println!("## Part 1a: two half-planes, c = 0.7, edge at (0.13, 0.07)");
    let c = 0.7;
    for deg in [60.0_f64, 90.0, 120.0] {
        let pl = Planes::new(deg.to_radians());
        let dot_ab = dot(pl.na, pl.nb);
        println!(
            "fixture alpha {deg:.0} deg: n_a.n_b {dot_ab:.6}, |n_a+n_b| {:.6}",
            norm(add(pl.na, pl.nb))
        );
        for op in [Op::Union, Op::Intersection] {
            for def in DEFS {
                let k = def.k(dot_ab);
                let sign = match op {
                    Op::Union => 1.0,
                    Op::Intersection => -1.0,
                };
                let reference = |p: V| sign * pl.reference(def, c, p);
                // The zero set: the field on the reference's boundary.
                let zero = pl
                    .boundary(def, c)
                    .iter()
                    .map(|&p| pl.field(op, def, c, p).abs())
                    .fold(0.0, f64::max);
                // Signs, Lipschitz constant and band on a lattice of step 0.05 over [-3, 3]^2.
                let (mut judged, mut wrong, mut lip, mut band, mut ratio) =
                    (0, 0, 0.0_f64, 0.0_f64, 0.0_f64);
                for i in -60..=60 {
                    for j in -60..=60 {
                        let p = [f64::from(i) * 0.05, f64::from(j) * 0.05, 0.0];
                        let f = pl.field(op, def, c, p);
                        let r = reference(p);
                        if r.abs() > 1e-3 {
                            judged += 1;
                            if f.signum() != r.signum() {
                                wrong += 1;
                            }
                        }
                        let g = norm(gradient(|q| pl.field(op, def, c, q), p, 1e-6));
                        lip = lip.max(g);
                        let (a, b) = pl.ab(p);
                        let (a, b) = match op {
                            Op::Union => (a, b),
                            Op::Intersection => (-a, -b),
                        };
                        band = band.max(needed_band(op, def, c, a, b, dot_ab));
                        if r.abs() > 1e-3 && (sign * r) > 0.0 {
                            ratio = ratio.max(f.abs() / r.abs());
                        }
                    }
                }
                println!(
                    "  {op:?} {def:?}: k {k:.6}, setback/c {:.6}, zero-set |phi| max {zero:.3e}, \
                     sign errors {wrong} of {judged}, |grad| max {lip:.6}, band/c {:.6} \
                     (derived k/(2-sqrt2) {:.6}), |phi|/|ref| in C max {ratio:.6}",
                    k / pl.alpha.sin(),
                    band,
                    k / (2.0 - SQRT_2)
                );
            }
        }
    }
}

// ------------------------------------------------- a cylinder cut by a tilted plane (3D)

const R: f64 = 2.0;
const TILT: f64 = PI / 6.0;
const Z0: f64 = 0.37;

fn cyl(p: V) -> f64 {
    stampino::sdf::cylinder(p, R, -50.0, 50.0)
}
fn cyl_grad(p: V) -> V {
    unit([p[0], p[1], 0.0])
}
fn plane_normal() -> V {
    let (s, c) = TILT.sin_cos();
    [-s, 0.0, c]
}
fn pl(p: V) -> f64 {
    dot(plane_normal(), p) - Z0 * TILT.cos()
}

/// The intersection's chamfer with the operands' gradients exact.
fn curved_exact(def: Def, c: f64, p: V) -> f64 {
    chamfer(Op::Intersection, def, c, cyl(p), pl(p), dot(cyl_grad(p), plane_normal()))
}

/// The same with the operands' values rounded to f32 and their gradients by central
/// differences of step `h` of those values, as a grid of spacing `h` would give them.
fn curved_grid(def: Def, c: f64, h: f64, p: V) -> f64 {
    let a32 = |q: V| f64::from(cyl(q) as f32);
    let b32 = |q: V| f64::from(pl(q) as f32);
    let ga = unit(gradient(a32, p, h));
    let gb = unit(gradient(b32, p, h));
    chamfer(Op::Intersection, def, c, a32(p), b32(p), dot(ga, gb))
}

fn edge(phi: f64) -> V {
    let (s, co) = phi.sin_cos();
    let x = R * co;
    [x, R * s, x * TILT.tan() + Z0]
}

fn bisect(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let flo = f(lo);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if (f(mid) > 0.0) == (flo > 0.0) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The realized setback along the plane face from the edge at `phi`: the length to where
/// the bevel leaves the face, `a + c·k = 0` on it.
fn setback_plane(def: Def, c: f64, phi: f64) -> f64 {
    let e = edge(phi);
    let nb = plane_normal();
    let ga = cyl_grad(e);
    let u = mul(unit(sub(ga, mul(nb, dot(ga, nb)))), -1.0);
    bisect(
        |t| {
            let x = add(e, mul(u, t));
            cyl(x) + c * def.k(dot(cyl_grad(x), nb))
        },
        0.0,
        5.0 * c,
    )
}

/// The realized setback along the cylinder from the edge at `phi`, marching on its
/// surface by steps `step` away from the plane to where `b + c·k = 0`.
fn setback_cylinder(def: Def, c: f64, phi: f64, step: f64) -> f64 {
    let nb = plane_normal();
    let mut x = edge(phi);
    let mut s = 0.0;
    let g = |x: V| pl(x) + c * def.k(dot(cyl_grad(x), nb));
    let mut prev = g(x);
    loop {
        let na = cyl_grad(x);
        let v = mul(unit(sub(nb, mul(na, dot(nb, na)))), -1.0);
        let mut y = add(x, mul(v, step));
        let rho = (y[0] * y[0] + y[1] * y[1]).sqrt();
        y[0] *= R / rho;
        y[1] *= R / rho;
        let ds = norm(sub(y, x));
        let now = g(y);
        if now <= 0.0 {
            return s + ds * prev / (prev - now);
        }
        s += ds;
        x = y;
        prev = now;
        if s > 10.0 * c {
            return f64::NAN;
        }
    }
}

fn curved() {
    let c = 0.45;
    println!("## Part 1b: cylinder R = 2 cut by a plane tilted 30 deg, intersection, c = {c}");
    let n = 64;
    let phis: Vec<f64> = (0..n).map(|i| 2.0 * PI * f64::from(i) / f64::from(n)).collect();
    let betas: Vec<f64> =
        phis.iter().map(|&f| PI - dot(cyl_grad(edge(f)), plane_normal()).acos()).collect();
    let (bmin, bmax) =
        betas.iter().fold((f64::MAX, f64::MIN), |(lo, hi), &b| (lo.min(b), hi.max(b)));
    println!(
        "fixture material angle along the edge: min {:.4} deg, max {:.4} deg",
        bmin.to_degrees(),
        bmax.to_degrees()
    );
    for def in DEFS {
        // Realized setbacks, the cylinder's by two march steps agreeing.
        let (mut pmin, mut pmax, mut cmin, mut cmax, mut cdiff) =
            (f64::MAX, f64::MIN, f64::MAX, f64::MIN, 0.0_f64);
        let (mut emin, mut emax) = (f64::MAX, f64::MIN);
        for (&phi, &beta) in phis.iter().zip(&betas) {
            let sp = setback_plane(def, c, phi) / c;
            let sc = setback_cylinder(def, c, phi, 1e-4) / c;
            let sc2 = setback_cylinder(def, c, phi, 5e-5) / c;
            cdiff = cdiff.max((sc - sc2).abs());
            pmin = pmin.min(sp);
            pmax = pmax.max(sp);
            cmin = cmin.min(sc);
            cmax = cmax.max(sc);
            // What the planes' formula gives at the edge's own angle.
            let k = def.k(-beta.cos());
            let planar = k / beta.sin();
            emin = emin.min(planar);
            emax = emax.max(planar);
        }
        println!(
            "  {def:?}: setback/c on the plane face min {pmin:.6} max {pmax:.6}, on the cylinder \
             min {cmin:.6} max {cmax:.6} (two steps differ by {cdiff:.3e}), planar formula at \
             the edge's angle min {emin:.6} max {emax:.6}"
        );
        // The zero set's shift with gradients from a grid, against exact gradients.
        for h in [0.25, 0.125] {
            let mut shift = 0.0_f64;
            let mut zeros = 0;
            for &phi in &phis {
                let e = edge(phi);
                let w = mul(unit(add(cyl_grad(e), plane_normal())), -1.0);
                let s = bisect(|s| curved_exact(def, c, add(e, mul(w, s))), 0.0, 3.0 * c);
                let z = add(e, mul(w, s));
                let g = norm(gradient(|q| curved_exact(def, c, q), z, 1e-6));
                shift = shift.max((curved_grid(def, c, h, z) / g).abs());
                zeros += 1;
            }
            println!(
                "    h {h}: bevel zero set shift by grid gradients max {shift:.3e} over {zeros} points"
            );
        }
        // Lipschitz and band on a lattice of step 0.1 about the edge.
        let (mut lip, mut band) = (0.0_f64, 0.0_f64);
        for i in -30..=30 {
            for j in -30..=30 {
                for l in -25..=25 {
                    let p = [f64::from(i) * 0.1, f64::from(j) * 0.1, f64::from(l) * 0.1 + 0.0173];
                    let (a, b) = (cyl(p), pl(p));
                    let d = dot(cyl_grad(p), plane_normal());
                    band = band.max(needed_band(Op::Intersection, def, c, a, b, d));
                    lip = lip.max(norm(gradient(|q| curved_exact(def, c, q), p, 1e-6)));
                }
            }
        }
        println!("    |grad| max {lip:.6}, band/c {band:.2}");
    }
}

// ------------------------------------------- a box cut by a tilted plane, past its corner

fn boxed(p: V) -> f64 {
    let square = [[-1.03, -1.03], [0.97, -1.03], [0.97, 0.97], [-1.03, 0.97]];
    stampino::sdf::extrusion(p, &square, -2.0, 2.0)
}
fn cut_normal() -> V {
    unit([-0.3, 0.0, 1.0])
}
fn cut(p: V) -> f64 {
    dot(cut_normal(), sub(p, [0.0, 0.0, 0.6]))
}

/// The intersection's chamfer, the box's gradient by central differences of step 1e-7.
fn cornered(def: Def, c: f64, p: V) -> f64 {
    let ga = unit(gradient(boxed, p, 1e-7));
    chamfer(Op::Intersection, def, c, boxed(p), cut(p), dot(ga, cut_normal()))
}

fn corner() {
    let c = 0.45;
    println!(
        "## Part 1c: box [-1.03, 0.97]^2 x [-2, 2] cut by z <= 0.6 + 0.3x, intersection, c = {c}, \
         past its vertical edge at x = y = 0.97"
    );
    let side = |n: V| PI - dot(n, cut_normal()).acos();
    println!(
        "fixture material angle on the face x = 0.97: {:.4} deg, on the face y = 0.97: {:.4} deg",
        side([1.0, 0.0, 0.0]).to_degrees(),
        side([0.0, 1.0, 0.0]).to_degrees()
    );
    for def in DEFS {
        // The zero set's step across the box's medial plane x = y: the bevel's height found
        // from either side, along z on the plane, from the box's edge inward.
        let (mut step, mut at) = (0.0_f64, 0.0);
        for i in 1..=200 {
            let x0 = 0.97 - f64::from(i) * 0.002;
            let e = 1e-9;
            let top = 0.6 + 0.3 * x0 + 0.1;
            let low = top - 3.0 * c - 0.2;
            let zp = bisect(|z| cornered(def, c, [x0 + e, x0 - e, z]), low, top);
            let zm = bisect(|z| cornered(def, c, [x0 - e, x0 + e, z]), low, top);
            if (zp - zm).abs() > step {
                step = (zp - zm).abs();
                at = x0;
            }
        }
        println!(
            "  {def:?}: zero set's step across x = y max {step:.6e} (step/c {:.6}) at x = y = {at:.3}",
            step / c
        );
    }
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "planes" => planes(),
        "part2" => {
            if let Err(e) = part2::run() {
                println!("part 2 failed: {e}");
                std::process::exit(1);
            }
        }
        "curved" => curved(),
        "corner" => corner(),
        _ => {
            planes();
            curved();
            corner();
        }
    }
}
