//! The surfaces and paths asked, each kind named by the property it is chosen for.

use crate::Fails;
use stampo::map::Meridional;
use stampo::path::Path;
use stampo::surface::Ruled;
use stampo_param::{Curve, Curve3d};

/// A generator of numbers, the same on every run.
pub struct Random(u64);
impl Random {
    pub fn new(seed: u64) -> Self { Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    pub fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / (1_u64 << 31) as f64
    }
    pub fn from(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.unit() }
}

pub fn clamped(degree: usize, inner: &[f64]) -> Vec<f64> {
    let mut k = vec![0.0; degree + 1]; k.extend(inner); k.extend(vec![1.0; degree + 1]); k
}
fn even(degree: usize, n: usize) -> Vec<f64> { let s = n - degree; clamped(degree, &(1..s).map(|i| i as f64 / s as f64).collect::<Vec<_>>()) }

/// One path: a curve in space, or one in (m′, θ) and its meridian.
pub enum Way { Space(Curve3d), Map(Curve, Curve) }
impl Way {
    pub fn path(&self) -> Result<Path<'_>, Fails> { Ok(match self { Self::Space(c) => Path::from_curve3d(c), Self::Map(m, c) => Path::new(m, c)? }) }
}

/// A fixture: one path, or two with the surface between them.
pub struct Shape { pub name: String, pub a: Way, pub b: Option<Way> }
impl Shape {
    pub fn ruled(&self) -> Result<Option<Ruled<'_>>, Fails> { Ok(match &self.b { Some(b) => Some(Ruled::new(self.a.path()?, b.path()?)), None => None }) }
}

/// Between two curves in space: `alike`, on the same knots; `apart`, on knots and of degrees
/// unlike; `twisted`, the second turned the other way; `touching`, meeting at an end, where
/// the rulings shrink to a point; `closed`; `short`, spans down to a millionth; `many`, 300
/// points. On a map: `straight`, a meridian of one line; `curved`, a cubic; `cornered`, three lines;
/// `cusped`, a cubic whose first two points are 0.02 apart, where it all but stands still and turns sharply (one that stands still the map refuses); `past`, a path
/// that runs past both the map's ends; `hub`, a meridian along the axis's direction.
pub const PAIRS: [&str; 13] = ["alike", "apart", "twisted", "touching", "closed", "short", "many", "straight", "curved", "cornered", "cusped", "past", "hub"];
/// One path on a map.
pub const SINGLES: [&str; 6] = ["straight", "curved", "cornered", "cusped", "past", "hub"];

fn meridian(kind: &str, z: f64) -> Curve {
    match kind {
        "curved" => Curve::new(3, clamped(3, &[0.4]), vec![[1.53, z + 2.0], [1.9, z - 0.3], [4.0, z - 0.7], [6.5, z + 0.4], [9.03, z]], vec![1.0, 0.8, 1.0, 1.3, 1.0]),
        "cornered" => Curve::polyline(vec![[1.53, z], [4.0, z + 1.7], [6.1, z - 0.9], [9.03, z]]),
        "cusped" => Curve::new(3, clamped(3, &[]), vec![[1.53, z], [1.5301, z - 0.02], [6.0, z + 2.4], [9.03, z]], vec![1.0; 4]),
        "hub" => Curve::polyline(vec![[2.17, z], [2.17, z + 2.3]]),
        _ => Curve::polyline(vec![[1.53, z], [9.03, z]]),
    }
}

fn weights(n: usize, w: f64, r: &mut Random) -> Vec<f64> { (0..n).map(|_| w.powf(2.0 * r.unit() - 1.0)).collect() }

pub fn made(kind: &str, single: bool, degree: usize, w: f64, seed: u64) -> Result<Shape, Fails> {
    let mut r = Random::new(seed * 7919 + degree as u64 * 31 + w as u64 + kind.len() as u64 * 77);
    let name = format!("{}{kind}", if single { "path " } else { "" });
    let n = if kind == "many" { 300 } else { degree.max(7) + 2 };
    let along = |k: usize, n: usize| k as f64 / (n - 1) as f64;
    let side: Vec<f64> = (0..n).map(|_| r.from(-1.0, 1.0)).collect();
    let on = weights(n, w, &mut r);
    if SINGLES.contains(&kind) {
        let one = |z: f64, side: &[f64], on: &[f64]| -> Result<Way, Fails> {
            let m = meridian(kind, z);
            let length = Meridional::new(&m)?.length();
            let (from, to) = if kind == "past" { (-0.2, 1.2) } else { (0.0, 1.0) };
            let p = (0..n).map(|k| [length * (from + (to - from) * along(k, n)), if kind == "hub" { 2.6 * (along(k, n) - 0.5) + 0.4 * side[k] } else { 0.9 * side[k] }]).collect();
            Ok(Way::Map(m, Curve::new(degree as u32, even(degree, n), p, on.to_vec())))
        };
        let b = if single { None } else {
            // The second path a little unlike the first.
            let other: Vec<f64> = side.iter().map(|s| s + r.from(-0.2, 0.2)).collect();
            let own = weights(n, w, &mut r);
            Some(one(-0.07, &other, &own)?)
        };
        return Ok(Shape { name, a: one(-3.03, &side, &on)?, b });
    }
    let across = if kind == "many" { 0.7 } else { 4.0 };
    let line = |z: f64, side: &[f64]| -> Vec<[f64; 3]> { (0..n).map(|k| [-7.03 + 14.0 * along(k, n), across * side[k], z + 0.3 * side[n - 1 - k]]).collect() };
    let mut knots = even(degree, n);
    if kind == "short" && n > degree + 1 {
        let mut u = 0.0; let inner: Vec<f64> = (0..n - degree - 1).map(|_| { u += 10_f64.powf(r.from(-6.0, -1.1)); u }).collect(); knots = clamped(degree, &inner);
    }
    let curve = |p: Vec<[f64; 3]>, on: Vec<f64>| Way::Space(Curve3d::new(degree as u32, knots.clone(), p, on));
    let mut first = line(-3.03, &side);
    let mut second = line(-0.07, &side);
    let mut own = on.clone();
    match kind {
        "twisted" => second = line(-0.07, &side.iter().map(|s| -s).collect::<Vec<_>>()),
        "touching" => second[0] = first[0],
        "closed" => for (z, p) in [(-3.03, &mut first), (-0.07, &mut second)] {
            for k in 0..n { let a = std::f64::consts::TAU * along(k, n); let q = 3.5 + 2.5 * side[k]; p[k] = [q * a.cos() + 0.03, q * a.sin() + 0.07, z]; }
            p[n - 1] = p[0]; own[n - 1] = own[0];
        },
        "apart" => {
            let d = if degree > 3 { degree - 2 } else { degree + 1 };
            let m = d + 4; let mut u = 0.0;
            let steps: Vec<f64> = (0..m - d).map(|_| { u += r.from(0.2, 1.0); u }).collect();
            let inner: Vec<f64> = steps[..m - d - 1].iter().map(|k| k / u).collect();
            let p = (0..m).map(|k| [-7.03 + 14.0 * along(k, m), r.from(-4.0, 4.0), r.from(-0.4, 0.4)]).collect();
            let own = weights(m, w, &mut r);
            return Ok(Shape { name, a: curve(first, on), b: Some(Way::Space(Curve3d::new(d as u32, clamped(d, &inner), p, own))) });
        }
        _ => {}
    }
    let of_a = if kind == "closed" { own.clone() } else { on };
    Ok(Shape { name, a: curve(first, of_a), b: Some(curve(second, own)) })
}

/// A sector of a cone between two arcs about the axis, its distance known: the profile's segment
/// from (r0, z0) to (r1, z1), turned over |θ| ≤ `half`.
pub struct Cone { pub shape: Shape, r: [f64; 2], z: [f64; 2], pub half: f64 }
pub fn cone(r: &mut Random) -> Cone {
    let (rho, half) = ([r.from(1.0, 6.0), r.from(1.0, 6.0)], r.from(0.3, 1.4));
    let z = [r.from(-5.0, -1.0), r.from(1.0, 5.0)];
    // A path of constant m′, a third along a straight meridian: an arc of a circle.
    let arc = |k: usize| {
        let m = Curve::polyline(vec![[rho[k], z[k]], [rho[k], z[k] + 3.0 * rho[k]]]);
        Way::Map(m, Curve::new(3, clamped(3, &[]), vec![[1.0, -half], [1.0, -0.2 * half], [1.0, 0.3 * half], [1.0, half]], vec![1.0; 4]))
    };
    Cone { shape: Shape { name: "cone".into(), a: arc(0), b: Some(arc(1)) }, r: rho, z: [z[0] + rho[0], z[1] + rho[1]], half }
}
impl Cone {
    /// The distance from the point at (ρ, θ, z), θ within the sector.
    pub fn distance(&self, rho: f64, z: f64) -> f64 {
        let (d, e) = ([self.r[1] - self.r[0], self.z[1] - self.z[0]], [rho - self.r[0], z - self.z[0]]);
        let s = ((e[0] * d[0] + e[1] * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        (e[0] - s * d[0]).hypot(e[1] - s * d[1])
    }
}
