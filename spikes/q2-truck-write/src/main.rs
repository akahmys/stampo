//! Q2's spike, writing (ROADMAP.md M2): can truck hold a thickened blade as a B-rep, its
//! surfaces where stampino's SDF has them, and write it as STEP that reads back?
//!
//! Step 1: the blade's sides, as four bicubic patches fitted through points of its zero
//! set, its two sheets S ± (τ/2)·n and the half-tubes rounding its edges s = 0 and 1; the
//! ends t = 0 and 1 left open. Measured: |φ| on the patches between the fitted points, and
//! the shell written and read back.

mod fit;

use std::error::Error;
use std::f64::consts::PI;

use stampino::curve::Search;
use stampino::surface::Ruled;
use stampino_param::{Curve, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled as RuledNode};
use truck_modeling::{
    BSplineSurface, Curve as TCurve, Edge, Face, ParametricSurface, Point3, Shell, Surface,
    Vertex, Wire,
};

type BoxError = Box<dyn Error>;

const LENGTH: f64 = 1.386_294_361_119_890_6;

/// A blade: the surface between θ = k·m′ on discs at z = 0 and 3, ρ from 1.5 to 6.
fn blade(k: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new();
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, k * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(RuledNode::new(paths[0], paths[1])))?;
    Ok((graph, surface))
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    a.map(|c| c / l)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn along(p: [f64; 3], d: [f64; 3], by: f64) -> [f64; 3] {
    [p[0] + by * d[0], p[1] + by * d[1], p[2] + by * d[2]]
}

/// The blade's surface and thickness, sampled.
struct Blade<'g> {
    surface: Ruled<'g>,
    law: Law,
}

impl Blade<'_> {
    /// The unit normal S_s × S_t at (s, t), S_t by central differences.
    fn normal(&self, s: f64, t: f64) -> Result<[f64; 3], BoxError> {
        let e = 1e-6;
        let (t0, t1) = ((t - e).max(0.0), (t + e).min(1.0));
        let s_s = sub(self.surface.point(1.0, t)?, self.surface.point(0.0, t)?);
        let s_t = sub(self.surface.point(s, t1)?, self.surface.point(s, t0)?).map(|c| c / (t1 - t0));
        Ok(unit(cross(s_s, s_t)))
    }

    /// The point of patch `k`, at its parameter `a` across and `t` along: k = 0 the sheet
    /// S + r·n, s = a; 1 the half-tube at s = 1; 2 the sheet S − r·n, s = 1 − a; 3 the
    /// half-tube at s = 0.
    fn point(&self, k: usize, a: f64, t: f64) -> Result<[f64; 3], BoxError> {
        let r = 0.5 * stampino::law::value::<f64>(&self.law, t)?;
        let e = unit(sub(self.surface.point(1.0, t)?, self.surface.point(0.0, t)?));
        Ok(match k {
            0 => along(self.surface.point(a, t)?, self.normal(a, t)?, r),
            2 => along(self.surface.point(1.0 - a, t)?, self.normal(1.0 - a, t)?, -r),
            1 => {
                let (n, c) = (self.normal(1.0, t)?, (PI * a).cos());
                let d = [0, 1, 2].map(|i| c * n[i] + (PI * a).sin() * e[i]);
                along(self.surface.point(1.0, t)?, d, r)
            }
            _ => {
                let (n, c) = (self.normal(0.0, t)?, (PI * a).cos());
                let d = [0, 1, 2].map(|i| -c * n[i] - (PI * a).sin() * e[i]);
                along(self.surface.point(0.0, t)?, d, r)
            }
        })
    }

    /// The field at `p`, d − τ(t*)/2, as stampino's thickening has it.
    fn phi(&self, p: [f64; 3]) -> Result<f64, BoxError> {
        let near = self.surface.nearest(p, &Search::DEFAULT)?;
        Ok(near.distance - 0.5 * stampino::law::value::<f64>(&self.law, near.t)?)
    }
}

fn point3(p: [f64; 3]) -> Point3 {
    Point3::new(p[0], p[1], p[2])
}

/// The four side patches, fitted through `na` × `nt` points each, and the largest |φ| on
/// them at the middles between the fitted points.
fn sides(blade: &Blade<'_>, na: usize, nt: usize) -> Result<(Vec<BSplineSurface<Point3>>, f64), BoxError> {
    let mut patches = Vec::new();
    let mut worst: f64 = 0.0;
    for k in 0..4 {
        let mut grid = Vec::new();
        for i in 0..na {
            let a = i as f64 / (na - 1) as f64;
            let row: Result<Vec<Point3>, BoxError> = (0..nt)
                .map(|j| Ok(point3(blade.point(k, a, j as f64 / (nt - 1) as f64)?)))
                .collect();
            grid.push(row?);
        }
        let patch = fit::surface(&grid);
        for i in 0..(na - 1) * 2 {
            for j in 0..(nt - 1) * 2 {
                let (u, v) = ((i as f64 + 0.5) / (2 * (na - 1)) as f64, (j as f64 + 0.5) / (2 * (nt - 1)) as f64);
                let p = patch.subs(u, v);
                worst = worst.max(blade.phi([p.x, p.y, p.z])?.abs());
            }
        }
        patches.push(patch);
    }
    Ok((patches, worst))
}

/// The open shell of the four patches, edges shared: the boundaries along t between
/// neighbours, and each patch's arcs at t = 0 and 1.
fn shell(blade: &Blade<'_>, patches: Vec<BSplineSurface<Point3>>, na: usize, nt: usize) -> Result<Shell, BoxError> {
    let sample = |k: usize, a: f64, t: f64| -> Result<Point3, BoxError> { Ok(point3(blade.point(k, a, t)?)) };
    // Vertices at a = 0 of each patch, at t = 0 and 1.
    let mut v0 = Vec::new();
    let mut v1 = Vec::new();
    for k in 0..4 {
        v0.push(Vertex::new(sample(k, 0.0, 0.0)?));
        v1.push(Vertex::new(sample(k, 0.0, 1.0)?));
    }
    // The boundary along t at a = 0 of patch k, the curve through its points.
    let mut along = Vec::new();
    for k in 0..4 {
        let pts: Result<Vec<Point3>, BoxError> = (0..nt).map(|j| sample(k, 0.0, j as f64 / (nt - 1) as f64)).collect();
        along.push(Edge::new(&v0[k], &v1[k], TCurve::BSplineCurve(fit::curve(&pts?))));
    }
    let mut faces = Vec::new();
    for (k, patch) in patches.into_iter().enumerate() {
        let next = (k + 1) % 4;
        let arc = |t: f64, from: &Vertex, to: &Vertex| -> Result<Edge, BoxError> {
            let pts: Result<Vec<Point3>, BoxError> = (0..na).map(|i| sample(k, i as f64 / (na - 1) as f64, t)).collect();
            Ok(Edge::new(from, to, TCurve::BSplineCurve(fit::curve(&pts?))))
        };
        let (a0, a1) = (arc(0.0, &v0[k], &v0[next])?, arc(1.0, &v1[k], &v1[next])?);
        // u = a, v = t: round the patch's parameter square anticlockwise.
        let wire: Wire = vec![a0, along[next].clone(), a1.inverse(), along[k].inverse()].into();
        faces.push(Face::new(vec![wire], Surface::BSplineSurface(patch)));
    }
    Ok(faces.into())
}

fn main() -> Result<(), BoxError> {
    for (name, k, law) in [("plate", 0.0, Law::constant(1.0)), ("blade", 0.7, Law::linear(0.4, 1.2))] {
        let (graph, surface) = blade(k)?;
        let blade = Blade { surface: Ruled::of(&graph, surface)?, law };
        for (na, nt) in [(5, 9), (9, 17), (17, 33)] {
            let started = std::time::Instant::now();
            let (patches, worst) = sides(&blade, na, nt)?;
            let shell = shell(&blade, patches, na, nt)?;
            let step = truck_stepio::out::CompleteStepDisplay::new(
                truck_stepio::out::StepModel::from(&shell.compress()),
                Default::default(),
            )
            .to_string();
            let exchange = ruststep::parser::parse(&step)?;
            let table = truck_stepio::r#in::Table::from_data_section(&exchange.data[0]);
            let read: Vec<usize> = table
                .shell
                .values()
                .map(|s| table.to_compressed_shell(s).map(|c| c.faces.len()))
                .collect::<Result<_, _>>()?;
            println!(
                "{name} {na}x{nt}: max |phi| {worst:.3e}, condition {:?}, {} bytes, read back faces {read:?}, {:.2} s",
                shell.shell_condition(),
                step.len(),
                started.elapsed().as_secs_f64()
            );
        }
    }
    Ok(())
}
