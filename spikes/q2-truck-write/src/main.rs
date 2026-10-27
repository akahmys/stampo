//! Q2's spike, writing (ROADMAP.md M2): can truck hold a thickened blade as a B-rep, its
//! surfaces where stampino's SDF has them, and write it as STEP that reads back?
//!
//! Steps 1 and 2: the blade's zero set as forty-two bicubic patches fitted through its
//! points, joined at shared edges into a closed shell and a solid: its two sheets
//! S ± (τ/2)·n, the half-tubes rounding its edges s = 0 and 1, and at each end t = 0 and 1
//! a half-cylinder about the end's ruling and a quarter sphere about each corner.
//! Measured: |φ| on the patches between the fitted points; the solid's triangulation
//! closed and oriented, by the spike's own check; the solid written and read back. The
//! STEP files go to `target/step/`, for `check.tcl` (step 3). Step 4: an impeller.

mod fit;

use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;

use stampino::curve::Search;
use stampino::surface::Ruled;
use stampino_param::{Curve, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled as RuledNode};
use truck_meshalgo::prelude::{MeshableShape, MeshedShape, OptimizingFilter, PolygonMesh};
use truck_modeling::{
    BSplineSurface, Curve as TCurve, Edge, Face, ParametricSurface, Point3, Shell, Solid, Surface,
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

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    a.map(|c| c / l)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn along(p: [f64; 3], d: [f64; 3], by: f64) -> [f64; 3] {
    [p[0] + by * d[0], p[1] + by * d[1], p[2] + by * d[2]]
}

/// The direction c·x + d·y.
fn blend(c: f64, x: [f64; 3], d: f64, y: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|i| c * x[i] + d * y[i])
}

/// The blade's surface and thickness, sampled.
struct Blade<'g> {
    surface: Ruled<'g>,
    law: Law,
}

/// The surface's frame at a point: the point, the unit normal n = S_s × S_t, the unit
/// ruling e along s, and the unit tangent w along t.
struct Frame {
    point: [f64; 3],
    n: [f64; 3],
    e: [f64; 3],
    w: [f64; 3],
}

impl Blade<'_> {
    /// The frame at (s, t), S_t by central differences.
    fn frame(&self, s: f64, t: f64) -> Result<Frame, BoxError> {
        let h = 1e-6;
        let (t0, t1) = ((t - h).max(0.0), (t + h).min(1.0));
        let s_s = sub(self.surface.point(1.0, t)?, self.surface.point(0.0, t)?);
        let s_t = sub(self.surface.point(s, t1)?, self.surface.point(s, t0)?);
        Ok(Frame {
            point: self.surface.point(s, t)?,
            n: unit(cross(s_s, s_t)),
            e: unit(s_s),
            w: unit(s_t),
        })
    }

    /// Half the thickness at t.
    fn radius(&self, t: f64) -> Result<f64, BoxError> {
        Ok(0.5 * stampino::law::value::<f64>(&self.law, t)?)
    }

    /// The field at `p`, d − τ(t*)/2, as stampino's thickening has it.
    fn phi(&self, p: [f64; 3]) -> Result<f64, BoxError> {
        let near = self.surface.nearest(p, &Search::DEFAULT)?;
        Ok(near.distance - 0.5 * stampino::law::value::<f64>(&self.law, near.t)?)
    }

    /// The field's gradient at `p`, by central differences: the outward direction.
    fn outward(&self, p: [f64; 3]) -> Result<[f64; 3], BoxError> {
        let h = 1e-5;
        let mut g = [0.0; 3];
        for (i, gi) in g.iter_mut().enumerate() {
            let (mut a, mut b) = (p, p);
            a[i] += h;
            b[i] -= h;
            *gi = (self.phi(a)? - self.phi(b)?) / (2.0 * h);
        }
        Ok(g)
    }
}

type Map<'a> = Box<dyn Fn(f64, f64) -> Result<[f64; 3], BoxError> + 'a>;

/// A patch to fit: its point at (u, v) in [0, 1]², and how many points across each.
struct Patch<'a> {
    name: String,
    map: Map<'a>,
    nu: usize,
    nv: usize,
}

/// The arc of the great circle from the unit `a` to the unit `b`, at `u` in [0, 1].
fn slerp(a: [f64; 3], b: [f64; 3], u: f64) -> [f64; 3] {
    let w = dot(a, b).clamp(-1.0, 1.0).acos();
    blend(((1.0 - u) * w).sin() / w.sin(), a, (u * w).sin() / w.sin(), b)
}

/// The direction at (u, v) on the spherical quadrilateral of unit corners c, at (0, 0),
/// (1, 0), (1, 1) and (0, 1): the Coons patch of its four arcs, made a unit.
fn coons(c: [[f64; 3]; 4], u: f64, v: f64) -> [f64; 3] {
    let (bottom, right, top, left) =
        (slerp(c[0], c[1], u), slerp(c[1], c[2], v), slerp(c[3], c[2], u), slerp(c[0], c[3], v));
    unit([0, 1, 2].map(|i| {
        (1.0 - v) * bottom[i] + v * top[i] + (1.0 - u) * left[i] + u * right[i]
            - ((1.0 - u) * (1.0 - v) * c[0][i]
                + u * (1.0 - v) * c[1][i]
                + u * v * c[2][i]
                + (1.0 - u) * v * c[3][i])
    }))
}

/// The patches of the blade's zero set, `na` points across a side's sheet or tube and `nt`
/// along t; na − 1 a multiple of 4, so that the quarters share their ends. Along t: the
/// sheets, s = u, and the tubes in quarters, a across the tube from +n. At each end: the
/// half-cylinder about the ruling in quarters, β from +n to −n through b = ∓w; and each
/// corner's quarter sphere as its two octants, each three quadrilaterals about its middle,
/// so that no corner of a patch is flat (a flat corner leaves the patch's Jacobian zero
/// there, and its triangulation folded).
fn patches<'a>(blade: &'a Blade<'_>, na: usize, nt: usize) -> Vec<Patch<'a>> {
    let quarter = (na - 1) / 4 + 1;
    let mut out: Vec<Patch<'a>> = Vec::new();
    for sign in [1.0, -1.0] {
        let map: Map<'a> = Box::new(move |u, v| {
            let s = if sign > 0.0 { u } else { 1.0 - u };
            let f = blade.frame(s, v)?;
            Ok(along(f.point, f.n, sign * blade.radius(v)?))
        });
        out.push(Patch { name: format!("sheet {sign:+}"), map, nu: na, nv: nt });
    }
    for (s, sign) in [(1.0, 1.0), (0.0, -1.0)] {
        for h in [0.0, 0.25, 0.5, 0.75] {
            let map: Map<'a> = Box::new(move |u, v| {
                let (a, f) = (h + 0.25 * u, blade.frame(s, v)?);
                let d = blend(sign * (PI * a).cos(), f.n, sign * (PI * a).sin(), f.e);
                Ok(along(f.point, d, blade.radius(v)?))
            });
            out.push(Patch { name: format!("tube s={s} from {h}"), map, nu: quarter, nv: nt });
        }
    }
    for te in [0.0, 1.0] {
        let away = if te == 0.0 { -1.0 } else { 1.0 };
        for h in [0.0, 0.25, 0.5, 0.75] {
            let map: Map<'a> = Box::new(move |u, v| {
                let (beta, f) = (PI * (h + 0.25 * v), blade.frame(u, te)?);
                let d = blend(beta.cos(), f.n, beta.sin(), f.w.map(|c| away * c));
                Ok(along(f.point, d, blade.radius(te)?))
            });
            out.push(Patch { name: format!("cylinder t={te} from {h}"), map, nu: na, nv: quarter });
        }
        for (s, sign) in [(1.0, 1.0), (0.0, -1.0)] {
            for pole in [1.0, -1.0] {
                for corner in 0..3 {
                    let map: Map<'a> = Box::new(move |u, v| {
                        let f = blade.frame(s, te)?;
                        let x =
                            [f.n.map(|c| pole * c), f.w.map(|c| away * c), f.e.map(|c| sign * c)];
                        let (a, b, c) = (x[corner], x[(corner + 1) % 3], x[(corner + 2) % 3]);
                        let middle = unit([0, 1, 2].map(|i| a[i] + b[i] + c[i]));
                        let quad = [
                            a,
                            unit([0, 1, 2].map(|i| a[i] + b[i])),
                            middle,
                            unit([0, 1, 2].map(|i| a[i] + c[i])),
                        ];
                        Ok(along(f.point, coons(quad, u, v), blade.radius(te)?))
                    });
                    let name = format!("corner s={s} t={te} octant {pole:+} piece {corner}");
                    out.push(Patch { name, map, nu: quarter, nv: quarter });
                }
            }
        }
    }
    out
}

/// The vertices and edges made so far, found again by their points.
#[derive(Default)]
struct Net {
    vertices: Vec<(Point3, Vertex)>,
    edges: Vec<(Vec<Point3>, Edge)>,
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() < 1e-9
}

impl Net {
    fn vertex(&mut self, p: Point3) -> (Point3, Vertex) {
        if let Some(found) = self.vertices.iter().find(|(q, _)| near(*q, p)) {
            return found.clone();
        }
        self.vertices.push((p, Vertex::new(p)));
        self.vertices[self.vertices.len() - 1].clone()
    }

    /// The edge through `points`, made or found forwards or backwards; `points` becomes
    /// the edge's own, so that the faces beside it are fitted through the same points.
    fn edge(&mut self, points: &mut [Point3]) -> Edge {
        let (first, middle, last) = (points[0], points[points.len() / 2], points[points.len() - 1]);
        for (q, edge) in &self.edges {
            if q.len() != points.len() {
                continue;
            }
            if near(q[0], first) && near(q[q.len() / 2], middle) && near(q[q.len() - 1], last) {
                points.copy_from_slice(q);
                return edge.clone();
            }
            if near(q[0], last) && near(q[q.len() / 2], middle) && near(q[q.len() - 1], first) {
                for (p, r) in points.iter_mut().zip(q.iter().rev()) {
                    *p = *r;
                }
                return edge.inverse();
            }
        }
        let (p0, v0) = self.vertex(first);
        let (p1, v1) = self.vertex(last);
        let end = points.len() - 1;
        points[0] = p0;
        points[end] = p1;
        let edge = Edge::new(&v0, &v1, TCurve::BSplineCurve(fit::curve(points)));
        self.edges.push((points.to_vec(), edge.clone()));
        edge
    }
}

fn point3(p: [f64; 3]) -> Point3 {
    Point3::new(p[0], p[1], p[2])
}

/// The patches fitted and joined into a shell, its faces outward, and the largest |φ| on
/// them at the middles between the fitted points.
fn shell(blade: &Blade<'_>, patches: &[Patch<'_>]) -> Result<(Vec<Face>, f64), BoxError> {
    let mut net = Net::default();
    let mut faces = Vec::new();
    let mut worst: f64 = 0.0;
    for patch in patches {
        // Outward when S_u × S_v points along the field's gradient at the middle.
        let at = |u: f64, v: f64| (patch.map)(u, v);
        let h = 1e-4;
        let (su, sv) =
            (sub(at(0.5 + h, 0.5)?, at(0.5 - h, 0.5)?), sub(at(0.5, 0.5 + h)?, at(0.5, 0.5 - h)?));
        let flip = dot(cross(su, sv), blade.outward(at(0.5, 0.5)?)?) < 0.0;
        let (nu, nv) = (patch.nu, patch.nv);
        let mut grid = vec![vec![Point3::new(0.0, 0.0, 0.0); nv]; nu];
        for (i, row) in grid.iter_mut().enumerate() {
            for (j, p) in row.iter_mut().enumerate() {
                let (u, v) = (i as f64 / (nu - 1) as f64, j as f64 / (nv - 1) as f64);
                *p = point3(at(if flip { 1.0 - u } else { u }, v)?);
            }
        }
        // The boundary anticlockwise in (u, v): v = 0, u = 1, v = 1 backwards, u = 0 backwards.
        let mut bottom: Vec<Point3> = (0..nu).map(|i| grid[i][0]).collect();
        let mut right: Vec<Point3> = grid[nu - 1].clone();
        let mut top: Vec<Point3> = (0..nu).rev().map(|i| grid[i][nv - 1]).collect();
        let mut left: Vec<Point3> = grid[0].iter().rev().copied().collect();
        let wire: Wire = vec![
            net.edge(&mut bottom),
            net.edge(&mut right),
            net.edge(&mut top),
            net.edge(&mut left),
        ]
        .into();
        for i in 0..nu {
            grid[i][0] = bottom[i];
            grid[nu - 1 - i][nv - 1] = top[i];
        }
        for j in 0..nv {
            grid[nu - 1][j] = right[j];
            grid[0][nv - 1 - j] = left[j];
        }
        let surface: BSplineSurface<Point3> = fit::surface(&grid);
        for i in 0..(nu - 1) * 2 {
            for j in 0..(nv - 1) * 2 {
                let (u, v) = (
                    (i as f64 + 0.5) / (2 * (nu - 1)) as f64,
                    (j as f64 + 0.5) / (2 * (nv - 1)) as f64,
                );
                let p = surface.subs(u, v);
                let deviation = blade.phi([p.x, p.y, p.z])?.abs();
                // A gross error (a patch built wrong) stops the run; the rest is measured.
                if deviation > 1e-1 {
                    return Err(
                        format!("{}: |phi| {deviation:.3e} at ({u}, {v})", patch.name).into()
                    );
                }
                worst = worst.max(deviation);
            }
        }
        if std::env::var_os("SPIKE_DEBUG").is_some() {
            let mut own: f64 = 0.0;
            for i in 0..(nu - 1) * 2 {
                for j in 0..(nv - 1) * 2 {
                    let p = surface.subs(
                        (i as f64 + 0.5) / (2 * (nu - 1)) as f64,
                        (j as f64 + 0.5) / (2 * (nv - 1)) as f64,
                    );
                    own = own.max(blade.phi([p.x, p.y, p.z])?.abs());
                }
            }
            let one: Shell =
                vec![Face::new(vec![wire.clone()], Surface::BSplineSurface(surface.clone()))]
                    .into();
            let m = one.triangulation(MESH_TOLERANCE).to_polygon();
            let (mut agree, mut against) = (0, 0);
            for tri in m.face_iter() {
                let q = [tri[0].pos, tri[1].pos, tri[2].pos].map(|k| m.positions()[k]);
                let c = [0, 1, 2].map(|i| (q[0][i] + q[1][i] + q[2][i]) / 3.0);
                let nrm = cross(
                    sub([q[1].x, q[1].y, q[1].z], [q[0].x, q[0].y, q[0].z]),
                    sub([q[2].x, q[2].y, q[2].z], [q[0].x, q[0].y, q[0].z]),
                );
                if dot(nrm, blade.outward(c)?) > 0.0 { agree += 1 } else { against += 1 }
            }
            eprintln!(
                "  {}: |phi| {own:.3e}, triangles outward {agree}, inward {against}",
                patch.name
            );
        }
        faces.push(Face::new(vec![wire], Surface::BSplineSurface(surface)));
    }
    Ok((faces, worst))
}

/// What the spike's own check finds in a triangulation: directed edges without their
/// reverse, directed edges more than once, and edges from a point to itself. Closed and
/// oriented when all three are none.
#[derive(Debug, PartialEq, Eq)]
struct Holes {
    unmatched: usize,
    repeated: usize,
    degenerate: usize,
}

fn holes(mesh: &PolygonMesh) -> Holes {
    let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut degenerate = 0;
    for face in mesh.face_iter() {
        for k in 0..face.len() {
            let (a, b) = (face[k].pos, face[(k + 1) % face.len()].pos);
            if a == b {
                degenerate += 1;
            } else {
                *count.entry((a, b)).or_default() += 1;
            }
        }
    }
    let unmatched = count.keys().filter(|(a, b)| !count.contains_key(&(*b, *a))).count();
    let repeated = count.values().filter(|n| **n > 1).count();
    Holes { unmatched, repeated, degenerate }
}

/// The enclosed volume, Σ a·(b × c)/6 over the triangles of a fan: positive when outward.
fn volume(mesh: &PolygonMesh) -> f64 {
    let p = mesh.positions();
    let mut sum = 0.0;
    for face in mesh.face_iter() {
        let a = p[face[0].pos];
        for k in 1..face.len() - 1 {
            let (b, c) = (p[face[k].pos], p[face[k + 1].pos]);
            sum += dot([a.x, a.y, a.z], cross([b.x, b.y, b.z], [c.x, c.y, c.z]));
        }
    }
    sum / 6.0
}

/// The triangulation of a shell at `tol`, its equal points put together.
fn mesh(shell: &Shell, tol: f64) -> PolygonMesh {
    let mut mesh = shell.triangulation(tol).to_polygon();
    mesh.put_together_same_attrs(truck_modeling::TOLERANCE);
    mesh
}

const MESH_TOLERANCE: f64 = 0.01;

/// The STEP text of a solid, as truck writes it.
fn step_of(solid: &Solid) -> String {
    truck_stepio::out::CompleteStepDisplay::new(
        truck_stepio::out::StepModel::from(&solid.compress()),
        Default::default(),
    )
    .to_string()
}

/// Writes `text` to `target/step/<name>.stp`, for an independent reader to check.
fn keep(name: &str, text: &str) -> Result<(), BoxError> {
    std::fs::create_dir_all("target/step")?;
    std::fs::write(format!("target/step/{name}.stp"), text)?;
    Ok(())
}

/// The STEP text with each face named `face k`, k in the order truck wrote them: truck
/// writes every face's name empty.
fn named(step: &str) -> String {
    let mut out = String::new();
    for (k, part) in step.split("FACE_SURFACE(''").enumerate() {
        if k > 0 {
            out.push_str(&format!("FACE_SURFACE('face {}'", k - 1));
        }
        out.push_str(part);
    }
    out
}

fn main() -> Result<(), BoxError> {
    for (name, k, law) in
        [("plate", 0.0, Law::constant(1.0)), ("blade", 0.7, Law::linear(0.4, 1.2))]
    {
        let (graph, surface) = blade(k)?;
        let blade = Blade { surface: Ruled::of(&graph, surface)?, law };
        for (na, nt) in [(9, 17), (17, 33), (33, 65)] {
            let started = std::time::Instant::now();
            let (faces, worst) = shell(&blade, &patches(&blade, na, nt))?;
            let shell: Shell = faces.clone().into();
            let condition = shell.shell_condition();
            let solid = Solid::try_new(vec![shell.clone()])?;
            let triangles = mesh(&shell, MESH_TOLERANCE);
            let found = holes(&triangles);
            let step = step_of(&solid);
            keep(&format!("{name}-{na}x{nt}"), &step)?;
            let exchange = ruststep::parser::parse(&step)?;
            let table = truck_stepio::r#in::Table::from_data_section(&exchange.data[0]);
            let mut read = Vec::new();
            for held in table.shell.values() {
                let back = truck_topology::Shell::extract(table.to_compressed_shell(held)?)?;
                let mut again = back.triangulation(MESH_TOLERANCE).to_polygon();
                again.put_together_same_attrs(truck_modeling::TOLERANCE);
                read.push((
                    back.len(),
                    format!("{:?}", back.shell_condition()),
                    holes(&again) == found,
                    volume(&again),
                ));
            }
            println!(
                "{name} {na}x{nt}: {} faces, max |phi| {worst:.3e}, shell {condition:?}, \
                 mesh {} triangles {found:?} volume {:.6}, truck's analyser {:?}, {} bytes, \
                 read back {read:?}, {:.2} s",
                faces.len(),
                triangles.tri_faces().len(),
                volume(&triangles),
                truck_meshalgo::analyzers::Topology::shell_condition(&triangles),
                step.len(),
                started.elapsed().as_secs_f64()
            );
            if (na, nt) == (17, 33) {
                // The check shown to fail: a face left out, and a face turned over.
                keep(&format!("{name}-{na}x{nt}-named"), &named(&step))?;
                let open: Shell = faces[1..].to_vec().into();
                // Written as solids, unchecked, for the independent reader to refuse.
                keep(
                    &format!("{name}-{na}x{nt}-open"),
                    &step_of(&Solid::new_unchecked(vec![open.clone()])),
                )?;
                println!(
                    "  a face left out: {:?}, truck's solid {:?}",
                    holes(&mesh(&open, MESH_TOLERANCE)),
                    Solid::try_new(vec![open]).err()
                );
                let mut turned = faces.clone();
                turned[0] = turned[0].inverse();
                let turned: Shell = turned.into();
                keep(
                    &format!("{name}-{na}x{nt}-turned"),
                    &step_of(&Solid::new_unchecked(vec![turned.clone()])),
                )?;
                println!(
                    "  a face turned over: {:?}, shell {:?}",
                    holes(&mesh(&turned, MESH_TOLERANCE)),
                    turned.shell_condition()
                );
            }
        }
    }
    impeller()
}

/// Step 4: an impeller, the blade at 17 × 33 turned to seven places about the axis and a
/// hub, the cylinder of radius 1.6 from z = −1 to 4 that the blades' roots enter, written as
/// eight solids apart in one STEP file. Measured: each solid's triangulation, the file's
/// size, and the time.
fn impeller() -> Result<(), BoxError> {
    use truck_modeling::{Rad, Vector3, builder};
    let started = std::time::Instant::now();
    let (graph, surface) = blade(0.7)?;
    let blade = Blade { surface: Ruled::of(&graph, surface)?, law: Law::linear(0.4, 1.2) };
    let (faces, _) = shell(&blade, &patches(&blade, 17, 33))?;
    let one = Solid::try_new(vec![faces.into()])?;
    let fitted = started.elapsed().as_secs_f64();
    let mut solids: Vec<Solid> = (0..7)
        .map(|j| {
            builder::rotated(
                &one,
                Point3::new(0.0, 0.0, 0.0),
                Vector3::unit_z(),
                Rad(2.0 * PI * j as f64 / 7.0),
            )
        })
        .collect();
    let rim = builder::vertex(Point3::new(1.6, 0.0, -1.0));
    let circle =
        builder::rsweep(&rim, Point3::new(0.0, 0.0, -1.0), Vector3::unit_z(), Rad(2.0 * PI));
    let disc = builder::try_attach_plane(&[circle])?;
    solids.push(builder::tsweep(&disc, Vector3::new(0.0, 0.0, 5.0)));
    let mut volumes = Vec::new();
    for solid in &solids {
        let triangles = mesh(&solid.boundaries()[0], MESH_TOLERANCE);
        volumes.push((
            holes(&triangles) == Holes { unmatched: 0, repeated: 0, degenerate: 0 },
            volume(&triangles),
        ));
    }
    let compressed: Vec<_> = solids.iter().map(Solid::compress).collect();
    let models: truck_stepio::out::StepModels<'_, _, _, _> = compressed.iter().collect();
    let step = truck_stepio::out::CompleteStepDisplay::new(models, Default::default()).to_string();
    keep("impeller", &step)?;
    let exchange = ruststep::parser::parse(&step)?;
    let table = truck_stepio::r#in::Table::from_data_section(&exchange.data[0]);
    println!(
        "impeller: {} solids, closed and their volumes {volumes:.4?}, {} bytes, read back {} shells, \
         {:.2} s ({fitted:.2} s fitting the blade)",
        solids.len(),
        step.len(),
        table.shell.len(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
