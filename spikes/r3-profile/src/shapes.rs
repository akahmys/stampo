//! The profiles and the solids made of them.

use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use stampo_param::*;

pub type Fails = Box<dyn std::error::Error>;
pub type P2 = [f64; 2];

/// A profile in either form.
#[derive(Clone)]
pub enum Form {
    Polygon(Vec<P2>),
    Curve(Curve),
}

pub fn closed(p: &[P2]) -> Vec<P2> {
    let mut c = p.to_vec();
    c.push(p[0]);
    c
}

/// A polygon of `n` vertices about `centre`, every other one drawn in, off the lattice.
pub fn star(n: usize, [cx, cy]: P2, r: f64, inner: f64) -> Vec<P2> {
    (0..n)
        .map(|k| {
            let a = TAU * (k as f64 + 0.3) / n as f64;
            let s = if k % 2 == 0 { r } else { inner * r };
            [cx + s * a.cos(), cy + s * a.sin()]
        })
        .collect()
}

/// A stadium about the origin, its two straight sides `2 a` long and its ends half circles
/// of `r`, in one quadratic curve: two straight spans and four curved.
pub fn stadium(a: f64, r: f64) -> Curve {
    let w = FRAC_1_SQRT_2;
    let points = vec![
        [-a, -r], [0.0, -r], [a, -r], [a + r, -r], [a + r, 0.0], [a + r, r], [a, r],
        [0.0, r], [-a, r], [-a - r, r], [-a - r, 0.0], [-a - r, -r], [-a, -r],
    ];
    let weights = vec![1.0, 1.0, 1.0, w, 1.0, w, 1.0, 1.0, 1.0, w, 1.0, w, 1.0];
    let mut knots = vec![0.0; 3];
    for k in 1..6 {
        knots.extend([f64::from(k); 2]);
    }
    knots.extend([6.0; 3]);
    Curve::new(2, knots, points, weights)
}

/// A closed cubic through `n` spans about a wavy ring, smooth but at its seam.
pub fn cubic(n: usize, r: f64) -> Curve {
    let count = n + 3;
    let mut points: Vec<P2> = (0..count - 1)
        .map(|k| {
            let a = TAU * k as f64 / (count - 1) as f64;
            let s = r * (1.0 + 0.15 * (3.0 * a).cos());
            [s * a.cos() + 0.03, s * a.sin() + 0.07]
        })
        .collect();
    points.push(points[0]);
    let mut knots = vec![0.0; 4];
    knots.extend((1..n).map(|k| k as f64));
    knots.extend([n as f64; 4]);
    Curve::new(3, knots, points, vec![1.0; count])
}

/// A curve moved by (`x`, `y`) and scaled by `s`.
pub fn moved(c: &Curve, s: f64, [x, y]: P2) -> Curve {
    let points = c.points().iter().map(|p| [s * p[0] + x, s * p[1] + y]).collect();
    Curve::new(c.degree(), c.knots().to_vec(), points, c.weights().to_vec())
}

fn reversed(c: &Curve) -> Curve {
    let last = c.knots().last().copied().unwrap_or(0.0) + c.knots()[0];
    let knots = c.knots().iter().rev().map(|k| last - k).collect();
    let (mut p, mut w) = (c.points().to_vec(), c.weights().to_vec());
    p.reverse();
    w.reverse();
    Curve::new(c.degree(), knots, p, w)
}

/// Every profile, about the origin, within 5 of it, by name, each also run the other way.
pub fn profiles() -> Vec<(String, Form)> {
    let square = vec![[-2.03, -1.57], [2.11, -1.57], [2.11, 1.63], [-2.03, 1.63]];
    // An angle of 17 degrees at (4.1, 0.07).
    let acute = vec![[4.1, 0.07], [-2.3, 1.03], [-2.3, -0.89]];
    let on = vec![[-2.0, -1.5], [2.0, -1.5], [2.0, 1.5], [-2.0, 1.5]];
    let diamond = vec![[2.5, 0.0], [0.0, 2.5], [-2.5, 0.0], [0.0, -2.5]];
    // Edges of slopes 1/2 and 3 whose lines pass through lattice points, inexact in f64.
    let slanted = vec![[-2.0, -1.0], [2.0, 1.0], [1.5, 2.5], [-2.5, 0.5]];
    let polygons = [
        ("square", square),
        ("acute", acute),
        ("star", star(10, [0.03, 0.07], 4.0, 0.5)),
        ("gon of 64", star(64, [0.03, 0.07], 3.0, 1.0)),
        ("square on the lattice", on),
        ("diamond on the lattice", diamond),
        ("slanted on the lattice", slanted),
    ];
    let mut wavy = cubic(9, 3.0);
    let weights = (0..wavy.points().len())
        .map(|k| if k == 0 || k + 1 == wavy.points().len() { 1.0 } else { 0.6 + 0.2 * (k % 4) as f64 })
        .collect();
    let weighted = Curve::new(3, wavy.knots().to_vec(), wavy.points().to_vec(), weights);
    wavy = cubic(9, 3.0);
    let mut out = Vec::new();
    for (name, p) in polygons {
        let mut back = p.clone();
        back.reverse();
        out.push((format!("{name} polygon"), Form::Polygon(p.clone())));
        out.push((format!("{name} polygon reversed"), Form::Polygon(back)));
        out.push((format!("{name} polyline"), Form::Curve(Curve::polyline(closed(&p)))));
    }
    for (name, c) in [
        ("circle", Curve::circle([0.03, 0.07], 2.9)),
        ("stadium", moved(&stadium(1.53, 1.61), 1.0, [0.03, 0.07])),
        ("cubic", wavy),
        ("weighted cubic", weighted),
    ] {
        out.push((format!("{name} curve"), Form::Curve(c.clone())));
        out.push((format!("{name} curve reversed"), Form::Curve(reversed(&c))));
    }
    out
}

impl Form {
    pub fn placed(&self, s: f64, by: P2) -> Self {
        match self {
            Self::Polygon(p) => {
                Self::Polygon(p.iter().map(|q| [s * q[0] + by[0], s * q[1] + by[1]]).collect())
            }
            Self::Curve(c) => Self::Curve(moved(c, s, by)),
        }
    }
    pub fn profile(&self, g: &mut Graph) -> Result<Profile, GraphError> {
        Ok(match self {
            Self::Polygon(p) => Profile::Polygon(p.clone()),
            Self::Curve(c) => Profile::Curve(g.add(Node::Curve(c.clone()))?),
        })
    }
    pub fn is_polygon(&self) -> bool {
        matches!(self, Self::Polygon(_))
    }
}

pub const USES: [&str; 8] =
    ["extruded", "turned", "scroll", "swept", "loft", "cut", "hollowed", "pattern"];

/// The solid of `form` by `how`, that solid moved along x by a parameter, and the parameter.
pub fn solid(
    g: &mut Graph,
    form: &Form,
    how: &str,
) -> Result<(NodeId, NodeId, NodeId), GraphError> {
    let by = g.add(Node::Parameter(Parameter::new("p", 0.37)))?;
    let bent = |g: &mut Graph| {
        g.add(Node::Curve3d(Curve3d::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![[9.03, -9.07, -3.03], [9.97, 1.03, -0.97], [-1.03, 9.03, 2.03]],
            vec![1.0, 0.83, 1.0],
        )))
    };
    let body = match how {
        "extruded" => {
            let p = form.profile(g)?;
            g.add(Node::Extrusion(Extrusion::of(p, -2.03, 3.11)))?
        }
        "turned" => {
            let p = form.placed(1.0, [6.5, 0.0]).profile(g)?;
            g.add(Node::Revolution(Revolution::of(p)))?
        }
        "scroll" => {
            let p = form.placed(0.4, [0.0, 0.0]).profile(g)?;
            let laws = [Law::linear(6.03, 8.07), Law::linear(1.0, 1.5)];
            let [rho, scale] = laws.map(|l| g.add(Node::Law(l)));
            let ends = [Value::Number(0.1), Value::Number(4.0)];
            g.add(Node::Scroll(Scroll::new(p, [rho?, scale?], 0.03, ends, 1.6)))?
        }
        "swept" => {
            let p = form.placed(0.4, [0.0, 0.0]).profile(g)?;
            let path = bent(g)?;
            let laws = [Law::linear(1.0, 0.61), Law::linear(0.0, 1.57)];
            let [scale, twist] = laws.map(|l| g.add(Node::Law(l)));
            g.add(Node::Sweep(Sweep::new(p, path, 2.03).scaled(scale?).twisted(twist?)))?
        }
        "loft" => {
            let path = bent(g)?;
            let mut sections = Vec::new();
            for (at, s) in [(0.0, 0.3), (0.37, 0.5), (1.0, 0.25)] {
                let p = form.placed(s, [0.0, 0.0]).profile(g)?;
                sections.push(Section::new(at, p));
            }
            g.add(Node::Loft(Loft::new(path, sections, 2.03)))?
        }
        "cut" => {
            let p = form.profile(g)?;
            let a = g.add(Node::Extrusion(Extrusion::of(p, -2.03, 3.11)))?;
            let b = g.add(Node::Cylinder(Cylinder::new(1.03, -5.0, 5.0)))?;
            let b = g.add(Node::Transform(Transform::new(b).moved([1.07, 0.93, 0.0])))?;
            g.add(Node::Difference(Difference::new(a, b)))?
        }
        "hollowed" => {
            let p = form.profile(g)?;
            let a = g.add(Node::Extrusion(Extrusion::of(p, -2.03, 3.11)))?;
            g.add(Node::Shell(Shell::new(a, 0.57)))?
        }
        _ => {
            let p = form.placed(0.4, [6.5, 0.0]).profile(g)?;
            let a = g.add(Node::Extrusion(Extrusion::of(p, -2.03, 3.11)))?;
            g.add(Node::CircularPattern(CircularPattern::new(a, 5)))?
        }
    };
    let zero = Value::Number(0.0);
    let x = Value::from(by);
    let moved = g.add(Node::Transform(Transform::new(body).moved([x, zero, zero])))?;
    Ok((body, moved, by))
}
