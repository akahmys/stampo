//! Faces on NURBS surfaces joined at shared edges, and planes bounded by their edges
//! (ARCHITECTURE.md §6). Each edge of a NURBS face is one of its surface's boundary rows or
//! columns, its control points and weights the row's, so that its pcurve is exact: the line
//! in (u, v) along that side, by the edge's own parameter. An edge on a plane is drawn there
//! by its control points projected on the plane, exact for a curve in it.

use std::collections::BTreeMap;

use arris::geom::{Curve, Curve2, NurbsCurve, NurbsCurve2, NurbsSurface, Surface};
use arris::math::{Frame, Interval, Point2, Point3, UnitVec2, Vec2};
use arris::topo::Orientation;
use stampo_param::NodeId;

use crate::error::BrepError;
use crate::kernel::{self, Edge, Face, Spec, Use};

/// Two points closer than this, in the sum of their coordinates' differences in millimetres,
/// are one: a patch's corners, a full turn's ends and a closed path's.
pub(crate) const SAME_POINT: f64 = 1e-9;

/// Two knots, or two weights, closer than this are one.
const SAME_KNOT: f64 = 1e-12;

/// A NURBS curve's degree, knots, control points and weights.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub(crate) degree: usize,
    pub(crate) knots: Vec<f64>,
    pub(crate) points: Vec<Point3>,
    pub(crate) weights: Vec<f64>,
}

/// A NURBS surface's degrees, knots, and control points and weights, `points[i][j]` with i
/// along u.
#[derive(Debug, Clone)]
pub(crate) struct Patch {
    pub(crate) degrees: [usize; 2],
    pub(crate) knots: [Vec<f64>; 2],
    pub(crate) points: Vec<Vec<Point3>>,
    pub(crate) weights: Vec<Vec<f64>>,
}

impl Patch {
    /// The patch of arris's surface `s`.
    pub(crate) fn of(s: &NurbsSurface) -> Self {
        let [nu, nv] = s.counts();
        let (points, weights) = (s.control_points(), s.weights());
        Patch {
            degrees: s.degree(),
            knots: s.knots().map(<[f64]>::to_vec),
            points: points.chunks(nv.max(1)).take(nu).map(<[Point3]>::to_vec).collect(),
            weights: weights.chunks(nv.max(1)).take(nu).map(<[f64]>::to_vec).collect(),
        }
    }

    fn surface(&self, node: NodeId) -> Result<NurbsSurface, BrepError> {
        NurbsSurface::new(
            self.degrees,
            self.knots.clone(),
            self.points.iter().flatten().copied().collect(),
            self.weights.iter().flatten().copied().collect(),
        )
        .map_err(|e| kernel::refused(node, e))
    }

    /// The row along u at the first v, or the last, and the column along v at the first u,
    /// or the last.
    fn side(&self, along_u: bool, last: bool) -> Option<Row> {
        if along_u {
            Some(Row {
                degree: self.degrees[0],
                knots: self.knots[0].clone(),
                points: self.points.iter().map(|r| either(r, last)).collect::<Option<_>>()?,
                weights: self.weights.iter().map(|r| either(r, last)).collect::<Option<_>>()?,
            })
        } else {
            Some(Row {
                degree: self.degrees[1],
                knots: self.knots[1].clone(),
                points: either(&self.points, last)?,
                weights: either(&self.weights, last)?,
            })
        }
    }
}

/// The last of `items`, or the first.
fn either<T: Clone>(items: &[T], last: bool) -> Option<T> {
    if last { items.last().cloned() } else { items.first().cloned() }
}

fn near(a: Point3, b: Point3) -> bool {
    (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() < SAME_POINT
}

/// A row's knot range.
fn range(knots: &[f64]) -> Option<(f64, f64)> {
    Some((*knots.first()?, *knots.last()?))
}

/// Whether two rows are one curve, run the same way: the same degree and knots, their points
/// and weights one.
fn same(a: &Row, b: &Row) -> bool {
    a.degree == b.degree
        && a.knots.len() == b.knots.len()
        && a.points.len() == b.points.len()
        && a.knots.iter().zip(&b.knots).all(|(x, y)| (x - y).abs() <= SAME_KNOT)
        && a.points.iter().zip(&b.points).all(|(p, q)| near(*p, *q))
        && a.weights.iter().zip(&b.weights).all(|(x, y)| (x - y).abs() <= SAME_KNOT)
}

/// The row run backwards: its knots `a + b − k` in reverse, its points and weights reversed.
pub(crate) fn reversed(row: &Row) -> Option<Row> {
    let (a, b) = range(&row.knots)?;
    Some(Row {
        degree: row.degree,
        knots: row.knots.iter().rev().map(|k| a + b - k).collect(),
        points: row.points.iter().rev().copied().collect(),
        weights: row.weights.iter().rev().copied().collect(),
    })
}

/// The side of the cells vertices are filed by, far above [`SAME_POINT`], so that two points
/// that are one lie in the same cell or neighbouring ones.
const CELL: f64 = 1e-6;

/// The cell a point is filed in.
fn cell(p: Point3) -> [i64; 3] {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a finite coordinate over 1e-6 is far inside i64; one not finite saturates"
    )]
    [p.x, p.y, p.z].map(|c| (c / CELL).floor() as i64)
}

/// A solid's faces made one at a time, each edge and vertex made once and found again by its
/// points: a vertex by the cells about it, an edge by its two vertices.
#[derive(Debug, Default)]
pub(crate) struct Net {
    spec: Spec,
    rows: Vec<Row>,
    cells: BTreeMap<[i64; 3], Vec<usize>>,
    ends: BTreeMap<(usize, usize), Vec<usize>>,
}

impl Net {
    fn vertex(&mut self, p: Point3) -> usize {
        let [x, y, z] = cell(p);
        for key in (-1..=1)
            .flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| [x + i, y + j, z + k])))
        {
            let found = self.cells.get(&key).into_iter().flatten();
            let vertices = &self.spec.vertices;
            let one = |k: &&usize| vertices.get(**k).is_some_and(|(q, _)| near(*q, p));
            if let Some(&k) = found.into_iter().find(one) {
                return k;
            }
        }
        self.spec.vertices.push((p, 0.0));
        let k = self.spec.vertices.len() - 1;
        self.cells.entry([x, y, z]).or_default().push(k);
        k
    }

    /// The edge along `row`, made or found: its index, and whether it runs the row's way.
    pub(crate) fn edge(&mut self, node: NodeId, row: &Row) -> Result<(usize, bool), BrepError> {
        let back = reversed(row).ok_or_else(|| kernel::refused(node, "an edge of no knots"))?;
        let (first, last) = (row.points.first(), row.points.last());
        let (Some(first), Some(last)) = (first.copied(), last.copied()) else {
            return Err(kernel::refused(node, "an edge of no points"));
        };
        let (start, end) = (self.vertex(first), self.vertex(last));
        let (a, b) = range(&row.knots).ok_or_else(|| kernel::refused(node, "no knots"))?;
        // A side whose points are one, a surface's pole on the axis, is a degenerate edge,
        // one face's alone, as a cone's apex is (ADR-0012, amended 2026-11-09).
        if row.points.iter().all(|p| near(*p, first)) {
            self.spec.edges.push(Edge {
                curve: None,
                range: Interval::new(a, b).map_err(|e| kernel::refused(node, e))?,
                start,
                end: start,
                tolerance: 0.0,
            });
            self.rows.push(row.clone());
            return Ok((self.spec.edges.len() - 1, true));
        }
        let key = (start.min(end), start.max(end));
        for &k in self.ends.get(&key).into_iter().flatten() {
            let Some(made) = self.rows.get(k) else { continue };
            if same(made, row) {
                return Ok((k, true));
            }
            if same(made, &back) {
                return Ok((k, false));
            }
        }
        self.ends.entry(key).or_default().push(self.rows.len());
        let curve =
            NurbsCurve::new(row.degree, row.knots.clone(), row.points.clone(), row.weights.clone())
                .map_err(|e| kernel::refused(node, e))?;
        self.spec.edges.push(Edge {
            curve: Some(Curve::Nurbs(curve)),
            range: Interval::new(a, b).map_err(|e| kernel::refused(node, e))?,
            start,
            end,
            tolerance: 0.0,
        });
        self.rows.push(row.clone());
        Ok((self.spec.edges.len() - 1, true))
    }

    /// The face on `patch`, its normal the surface's or, if `outward` is false, against it,
    /// bounded by its four sides walked anticlockwise in (u, v): the first v, the last u, the
    /// last v backwards and the first u backwards. The sides' edges, each with whether it
    /// runs the side's own way, in that order.
    pub(crate) fn patch(
        &mut self,
        node: NodeId,
        patch: &Patch,
        outward: bool,
    ) -> Result<[(usize, bool); 4], BrepError> {
        let no_side = || kernel::refused(node, "a patch without four sides");
        let ([u0, u1], [v0, v1]) = (
            range(&patch.knots[0]).map(|(a, b)| [a, b]).ok_or_else(no_side)?,
            range(&patch.knots[1]).map(|(a, b)| [a, b]).ok_or_else(no_side)?,
        );
        // Each side: along u or v, at the first or last of the other, walked forwards or not.
        let sides =
            [(true, false, true), (false, true, true), (true, true, false), (false, false, false)];
        let mut uses = Vec::with_capacity(4);
        let mut edges = [(0, true); 4];
        for (k, (along_u, last, forwards)) in sides.into_iter().enumerate() {
            let row = patch.side(along_u, last).ok_or_else(no_side)?;
            let (edge, runs) = self.edge(node, &row)?;
            let (a, b) = if along_u { (u0, u1) } else { (v0, v1) };
            let at = match (along_u, last) {
                (true, false) => v0,
                (true, true) => v1,
                (false, false) => u0,
                (false, true) => u1,
            };
            // The edge's parameter t is the row's, or runs it backwards from a + b.
            let (start, step) = if runs { (0.0, 1.0) } else { (a + b, -1.0) };
            let (origin, direction) = if along_u {
                (Point2::new(start, at), Vec2::new(step, 0.0))
            } else {
                (Point2::new(at, start), Vec2::new(0.0, step))
            };
            let pcurve = Curve2::Line { origin, direction: UnitVec2::new_normalize(direction) };
            let orientation =
                if runs == forwards { Orientation::Forward } else { Orientation::Reversed };
            uses.push(Use { edge, orientation, pcurve });
            if let Some(slot) = edges.get_mut(k) {
                *slot = (edge, runs);
            }
        }
        self.spec.faces.push(Face {
            surface: Surface::Nurbs(patch.surface(node)?),
            orientation: if outward { Orientation::Forward } else { Orientation::Reversed },
            loops: vec![uses],
            tolerance: 0.0,
        });
        Ok(edges)
    }

    /// The face on the plane of `frame`, its normal the frame's z, bounded by `boundary`, its
    /// edges walked anticlockwise about z: each edge with whether it is walked its own way.
    /// Each edge is drawn on the plane by its control points projected on it, and its
    /// face's tolerance, and its edges' and their vertices' with it, are raised to twice the
    /// farthest of them from the plane, which a curve fitted through points of the plane may
    /// not lie in exactly.
    pub(crate) fn plane(
        &mut self,
        node: NodeId,
        frame: Frame,
        boundary: &[(usize, bool)],
    ) -> Result<(), BrepError> {
        let (o, x, y, z) = (frame.origin(), frame.x(), frame.y(), frame.z());
        let mut uses = Vec::with_capacity(boundary.len());
        let mut off: f64 = 0.0;
        for &(edge, forwards) in boundary {
            let row = self.rows.get(edge).ok_or_else(|| kernel::refused(node, "no edge"))?;
            let points: Vec<Point2> =
                row.points.iter().map(|p| Point2::new((p - o).dot(&x), (p - o).dot(&y))).collect();
            let far = row.points.iter().map(|p| (p - o).dot(&z).abs()).fold(0.0, f64::max);
            off = off.max(far);
            let pcurve =
                NurbsCurve2::new(row.degree, row.knots.clone(), points, row.weights.clone())
                    .map_err(|e| kernel::refused(node, e))?;
            let orientation = if forwards { Orientation::Forward } else { Orientation::Reversed };
            uses.push(Use { edge, orientation, pcurve: Curve2::Nurbs(pcurve) });
        }
        // A face's tolerance is no more than its edges', and theirs no more than their
        // vertices'.
        for &(edge, _) in boundary {
            if let Some(e) = self.spec.edges.get_mut(edge) {
                e.tolerance = e.tolerance.max(2.0 * off);
                for v in [e.start, e.end] {
                    if let Some((_, t)) = self.spec.vertices.get_mut(v) {
                        *t = t.max(2.0 * off);
                    }
                }
            }
        }
        self.spec.faces.push(Face {
            surface: Surface::Plane { frame },
            orientation: Orientation::Forward,
            loops: vec![uses],
            tolerance: 2.0 * off,
        });
        Ok(())
    }

    /// The solid's vertices, edges and faces, in the order made.
    pub(crate) fn finish(self) -> Spec {
        self.spec
    }
}
