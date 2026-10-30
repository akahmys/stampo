//! A scroll as a solid (ARCHITECTURE.md §6): its profile, a polygon or a closed curve, run
//! clockwise in (ρ, z) and turned anticlockwise about z, so that its faces point out. Its
//! sides are bicubic patches fitted through their points, one for each of the profile's
//! edges or knot spans and each piece of the turn between its laws' knots, where a law may
//! bend; its ends are exact planes on the sides' edges there. A full turn whose ends meet
//! has no ends, its last sides sharing its first's edges. Each edge is made once, from where
//! it lies, a vertex of the profile along a piece or an edge of it at a piece's end, so that
//! the faces beside it share it without a search. The sides are numbered as the field's
//! (`stampino::scroll`), a curve of one span cut in two halves, truck having no edge from a
//! vertex to itself.

use std::f64::consts::{PI, TAU};

use stampino::curve::{orientation, point};
use stampino_param::{Graph, Law, Node, NodeId, Profile, Scroll};
use truck_modeling::{Edge, Face, Point3, Shell, Solid, Vertex, Wire, builder};

use crate::error::{BrepError, ProfileProblem};
use crate::fit::{self, Fits};
use crate::{curve, profile};

/// The faces of the scroll `node`: a side for each edge of its profile and each piece of
/// its turn, and two ends unless its ends meet, counted as two.
pub(crate) fn faces(graph: &Graph, node: NodeId, scroll: &Scroll) -> Result<usize, BrepError> {
    let edges = match scroll.profile() {
        Profile::Polygon(points) => points.len(),
        Profile::Curve(id) => curve::edge_count(graph, node, *id)?,
    };
    let pieces = Turn::new(graph, node, scroll, 1.0)?.pieces().len();
    Ok(edges.saturating_mul(pieces).saturating_add(2))
}

/// The most a step along the turn turns: M1's outer scroll, 1.9π in 122 steps, has its
/// sides within 1.07 × 10⁻⁵ mm of its zero set (2026-10-29), between 1.4 × 10⁻⁴ mm at 64
/// steps and 8.9 × 10⁻⁶ mm at 128 (2026-10-28).
const STEP: f64 = PI / 64.0;

/// The fewest points along a piece of the turn.
const ALONG: usize = 5;

/// Points across a knot span of a curve, as across a blade's side.
const ACROSS: usize = 17;

/// Two points of a full turn's ends closer than this, in the sum of the coordinates'
/// differences in millimetres, are one.
const SAME_POINT: f64 = 1e-9;

/// The scroll's laws, its centre's z in millimetres, the angle it turns from and how far,
/// and the factor taking the graph's unit to the millimetre.
struct Turn<'g> {
    centre_rho: &'g Law,
    scale: &'g Law,
    centre_z: f64,
    from: f64,
    range: f64,
    factor: f64,
}

/// A point along the turn: its angle's cosine and sine, and the centre's ρ and the scale
/// there, in millimetres.
#[derive(Clone, Copy)]
struct Station {
    cos: f64,
    sin: f64,
    rho: f64,
    scale: f64,
}

/// One of the profile's edges or knot spans in its local plane: its points, and the
/// numbers of the vertices it runs from and to.
struct Side {
    points: Vec<[f64; 2]>,
    front: usize,
    back: usize,
}

/// The profile run clockwise: its vertices, its sides as the field numbers them, and the
/// sides in the order they run.
struct Outline {
    vertices: Vec<[f64; 2]>,
    sides: Vec<Side>,
    order: Vec<usize>,
}

/// The law node `id`.
fn law(graph: &Graph, id: NodeId) -> Result<&Law, BrepError> {
    let Node::Law(law) = graph.get(id)? else {
        return Err(BrepError::Unsupported { node: id });
    };
    Ok(law)
}

/// The law's first and last knots, its domain, which t's [0, 1] is taken as.
fn domain(law: &Law) -> (f64, f64) {
    let knots = law.knots();
    (knots.first().copied().unwrap_or(0.0), knots.last().copied().unwrap_or(1.0))
}

impl<'g> Turn<'g> {
    fn new(
        graph: &'g Graph,
        node: NodeId,
        scroll: &Scroll,
        factor: f64,
    ) -> Result<Self, BrepError> {
        let [from, to] = scroll.angles().map(|v| graph.number(v));
        let (from, to) = (from?, to?);
        let [centre_z] = crate::lengths(graph, node, [scroll.centre_z()], factor)?;
        Ok(Self {
            centre_rho: law(graph, scroll.centre_rho())?,
            scale: law(graph, scroll.scale())?,
            centre_z,
            from,
            range: to - from,
            factor,
        })
    }

    /// Whether it turns a full turn, as the field takes one.
    fn full(&self) -> bool {
        self.range >= TAU
    }

    /// The pieces of the turn, between t = 0 and 1, t = 1/2 for a full turn, and each knot
    /// inside either law's domain, each with its number of points: a step of at most [`STEP`], and at least
    /// [`ALONG`] points.
    fn pieces(&self) -> Vec<(f64, f64, usize)> {
        // A full turn is cut at its middle too, truck having no edge from a vertex to itself.
        let mut breaks = if self.full() { vec![0.0, 0.5, 1.0] } else { vec![0.0, 1.0] };
        for law in [self.centre_rho, self.scale] {
            let (a, b) = domain(law);
            breaks.extend(
                law.knots().iter().filter(|k| a < **k && **k < b).map(|k| (k - a) / (b - a)),
            );
        }
        breaks.sort_by(f64::total_cmp);
        breaks.dedup();
        breaks
            .iter()
            .zip(breaks.iter().skip(1))
            .map(|(&t0, &t1)| {
                // At most a full turn, so at most 128 steps, and not below zero.
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a whole number from 0 to 129"
                )]
                let steps = ((t1 - t0) * self.range / STEP).ceil().clamp(0.0, 129.0) as usize;
                (t0, t1, (steps + 1).max(ALONG))
            })
            .collect()
    }

    /// The station at t.
    fn station(&self, node: NodeId, t: f64) -> Result<Station, BrepError> {
        let at = |law: &Law| -> Result<f64, BrepError> {
            let (a, b) = domain(law);
            Ok(stampino::law::value::<f64>(law, a + t * (b - a))? * self.factor)
        };
        let (sin, cos) = (self.from + t * self.range).sin_cos();
        let station = Station { cos, sin, rho: at(self.centre_rho)?, scale: at(self.scale)? };
        if !(station.rho.is_finite() && station.scale.is_finite()) {
            return Err(BrepError::NotFinite { node });
        }
        if station.scale <= 0.0 {
            return Err(BrepError::Profile { node, problem: ProfileProblem::Scale });
        }
        Ok(station)
    }

    /// The stations of each piece, `count` along it from `t0` to `t1`, each piece's ends at
    /// its breaks' own bits, which the pieces beside share.
    fn stations(&self, node: NodeId) -> Result<Vec<Vec<Station>>, BrepError> {
        self.pieces()
            .into_iter()
            .map(|(t0, t1, count)| {
                (0..count)
                    .map(|i| {
                        let t = match i {
                            0 => t0,
                            _ if i + 1 == count => t1,
                            _ => t0 + (t1 - t0) * fit::parameter(i, count),
                        };
                        self.station(node, t)
                    })
                    .collect()
            })
            .collect()
    }
}

impl Station {
    /// The point of the profile's local point (u, v) here, in millimetres.
    fn place(&self, node: NodeId, centre_z: f64, [u, v]: [f64; 2]) -> Result<Point3, BrepError> {
        let rho = self.rho + self.scale * u;
        if rho.is_nan() || rho <= 0.0 {
            return Err(BrepError::Profile { node, problem: ProfileProblem::Touch });
        }
        Ok(Point3::new(rho * self.cos, rho * self.sin, centre_z + self.scale * v))
    }
}

/// The profile of `node` run clockwise.
///
/// # Errors
///
/// [`ProfileProblem::Crossing`] for a profile crossing itself, a curve's as its samples'
/// polygon does, and the errors in evaluating a curve.
fn outline(graph: &Graph, node: NodeId, profile: &Profile) -> Result<Outline, BrepError> {
    let (Outline { vertices, mut sides, mut order }, anticlockwise) = match profile {
        Profile::Polygon(points) => {
            let count = points.len();
            let sides = points
                .iter()
                .zip(points.iter().cycle().skip(1))
                .enumerate()
                .map(|(k, (&a, &b))| Side { points: vec![a, b], front: k, back: (k + 1) % count })
                .collect();
            let order = (0..count).collect();
            let outline = Outline { vertices: points.clone(), sides, order };
            (outline, profile::turns_anticlockwise(node, points)?)
        }
        Profile::Curve(id) => curve_outline(graph, node, *id)?,
    };
    if anticlockwise {
        for side in &mut sides {
            side.points.reverse();
            std::mem::swap(&mut side.front, &mut side.back);
        }
        order.reverse();
    }
    Ok(Outline { vertices, sides, order })
}

/// The curve node `id`, the profile of `node`, as it runs: its vertices at the starts of
/// its knot spans, its sides, [`ACROSS`] points along each span; and whether it runs
/// anticlockwise.
fn curve_outline(graph: &Graph, node: NodeId, id: NodeId) -> Result<(Outline, bool), BrepError> {
    let Node::Curve(c) = graph.get(id)? else {
        return Err(BrepError::Unsupported { node });
    };
    if profile::crosses(&curve::samples(c)?) {
        return Err(BrepError::Profile { node, problem: ProfileProblem::Crossing });
    }
    let knots = c.knots();
    let mut starts: Vec<f64> = curve::spans(knots).map(|(a, _)| a).collect();
    let last = knots.last().copied().unwrap_or(0.0);
    if let [only] = starts.as_slice() {
        starts.push(0.5 * (only + last));
    }
    let vertices = starts.iter().map(|u| point::<f64>(c, *u)).collect::<Result<Vec<_>, _>>()?;
    let count = starts.len();
    let mut sides = Vec::with_capacity(count);
    let nexts = vertices.iter().cycle().skip(1);
    for (k, ((&a, &here), &next)) in starts.iter().zip(&vertices).zip(nexts).enumerate() {
        let b = starts.get(k + 1).copied().unwrap_or(last);
        let mut points = vec![here];
        for j in 1..ACROSS - 1 {
            points.push(point::<f64>(c, a + (b - a) * fit::parameter(j, ACROSS))?);
        }
        // The span's end is the next one's start, the last's the first's: the same bits.
        points.push(next);
        sides.push(Side { points, front: k, back: (k + 1) % count });
    }
    let outline = Outline { vertices, sides, order: (0..count).collect() };
    Ok((outline, orientation(c)? > 0.0))
}

/// The number of points the faces of the scroll `node` are fitted through, as
/// [`solid`] fits them, counted from its numbers alone.
pub(crate) fn points(graph: &Graph, node: NodeId, scroll: &Scroll) -> Result<usize, BrepError> {
    let across = match scroll.profile() {
        Profile::Polygon(points) => 2 * points.len(),
        Profile::Curve(id) => {
            let Node::Curve(c) = graph.get(*id)? else {
                return Err(BrepError::Unsupported { node });
            };
            let spans = curve::spans(c.knots()).count();
            ACROSS * spans.max(2)
        }
    };
    let along: usize = Turn::new(graph, node, scroll, 1.0)?.pieces().iter().map(|p| p.2).sum();
    Ok(across.saturating_mul(along))
}

/// The scroll laid out: its node, its profile run clockwise, the stations of each piece of
/// its turn, its centre's z, and whether it turns a full turn, its last station then made
/// its first.
struct Layout {
    node: NodeId,
    outline: Outline,
    stations: Vec<Vec<Station>>,
    centre_z: f64,
    seam: bool,
}

impl Layout {
    fn place(&self, station: &Station, p: [f64; 2]) -> Result<Point3, BrepError> {
        station.place(self.node, self.centre_z, p)
    }

    /// For a full turn, the last station made the first, so that the seam's points are the
    /// same bits, once each of the profile's points is found to meet itself there.
    fn close(&mut self) -> Result<(), BrepError> {
        let node = self.node;
        let first = self.stations.first().and_then(|s| s.first()).copied();
        let last = self.stations.last().and_then(|s| s.last()).copied();
        let (Some(first), Some(last)) = (first, last) else {
            return Err(BrepError::Fit { node });
        };
        for p in self.outline.sides.iter().flat_map(|side| &side.points) {
            let (a, b) = (self.place(&first, *p)?, self.place(&last, *p)?);
            if (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() >= SAME_POINT {
                return Err(BrepError::Profile { node, problem: ProfileProblem::Seam });
            }
        }
        if let Some(last) = self.stations.last_mut().and_then(|s| s.last_mut()) {
            *last = first;
        }
        Ok(())
    }

    /// The ring at each break: the first station of each piece, then the last piece's end.
    fn rings(&self) -> Vec<Station> {
        let end = self.stations.last().and_then(|s| s.last());
        self.stations.iter().filter_map(|s| s.first()).chain(end).copied().collect()
    }

    /// The ring whose vertices and edges lie at break `m`: its own, but for a full turn's
    /// end, which shares the start's, so that the shell closes at the seam.
    fn ring(&self, m: usize) -> usize {
        if self.seam && m == self.stations.len() { 0 } else { m }
    }

    /// The edges across each ring, one for each side, as the field numbers them.
    fn across(
        &self,
        fits: &mut Fits,
        rings: &[Station],
        vertices: &[Vec<Vertex>],
    ) -> Result<Vec<Vec<Edge>>, BrepError> {
        rings
            .iter()
            .zip(vertices)
            .map(|(s, at)| {
                self.outline
                    .sides
                    .iter()
                    .map(|side| {
                        let points: Vec<Point3> = side
                            .points
                            .iter()
                            .map(|p| self.place(s, *p))
                            .collect::<Result<_, _>>()?;
                        let (front, back) =
                            (nth(at, side.front, self.node)?, nth(at, side.back, self.node)?);
                        fits.edge(self.node, front, back, &points)
                    })
                    .collect()
            })
            .collect()
    }

    /// The edges along each piece, one for each of the profile's vertices.
    fn along(
        &self,
        fits: &mut Fits,
        vertices: &[Vec<Vertex>],
    ) -> Result<Vec<Vec<Edge>>, BrepError> {
        self.stations
            .iter()
            .enumerate()
            .map(|(m, piece)| {
                let front = nth(vertices, self.ring(m), self.node)?;
                let back = nth(vertices, self.ring(m + 1), self.node)?;
                self.outline
                    .vertices
                    .iter()
                    .enumerate()
                    .map(|(v, &p)| {
                        let points: Vec<Point3> =
                            piece.iter().map(|s| self.place(s, p)).collect::<Result<_, _>>()?;
                        let (a, b) = (nth(front, v, self.node)?, nth(back, v, self.node)?);
                        fits.edge(self.node, a, b, &points)
                    })
                    .collect()
            })
            .collect()
    }

    /// The side faces, each side's pieces in turn: across the side along u and along the
    /// turn along v, so that S_u × S_v points out of a profile run clockwise in (ρ, z) and
    /// turned anticlockwise.
    fn sides(
        &self,
        fits: &mut Fits,
        across: &[Vec<Edge>],
        along: &[Vec<Edge>],
    ) -> Result<Vec<Face>, BrepError> {
        let mut faces = Vec::new();
        for (k, side) in self.outline.sides.iter().enumerate() {
            for (m, piece) in self.stations.iter().enumerate() {
                let grid: Vec<Vec<Point3>> = side
                    .points
                    .iter()
                    .map(|p| piece.iter().map(|s| self.place(s, *p)).collect())
                    .collect::<Result<_, _>>()?;
                let node = self.node;
                let (start, end) =
                    (nth(across, self.ring(m), node)?, nth(across, self.ring(m + 1), node)?);
                let piece_edges = nth(along, m, node)?;
                let wire: Wire = vec![
                    nth(start, k, node)?.clone(),
                    nth(piece_edges, side.back, node)?.clone(),
                    nth(end, k, node)?.inverse(),
                    nth(piece_edges, side.front, node)?.inverse(),
                ]
                .into();
                faces.push(fits.face(self.node, wire, &grid)?);
            }
        }
        Ok(faces)
    }
}

/// `items[k]`, which the layout's numbering always finds; [`BrepError::Fit`] should it not.
fn nth<T>(items: &[T], k: usize, node: NodeId) -> Result<&T, BrepError> {
    items.get(k).ok_or(BrepError::Fit { node })
}

/// The scroll `node` as a solid in millimetres, its lengths multiplied by `scale`, its faces
/// the sides, each side's pieces in turn, then the start and the end.
///
/// # Errors
///
/// [`ProfileProblem::Scale`] for a scale not above zero, [`ProfileProblem::Touch`] for a
/// point on the z axis or past it, both at the points the faces are fitted through, which
/// may miss one between them; [`ProfileProblem::Seam`] for a full turn whose ends do not
/// meet; and the errors in evaluating it, fitting its faces and joining them.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    scroll: &Scroll,
    scale: f64,
) -> Result<Solid, BrepError> {
    let topology = |source: truck_modeling::errors::Error| BrepError::Topology { node, source };
    let turn = Turn::new(graph, node, scroll, scale)?;
    let outline = outline(graph, node, scroll.profile())?;
    let (stations, seam) = (turn.stations(node)?, turn.full());
    let mut layout = Layout { node, outline, stations, centre_z: turn.centre_z, seam };
    if seam {
        layout.close()?;
    }
    let rings = layout.rings();
    let vertices: Vec<Vec<Vertex>> = rings
        .iter()
        .map(|s| {
            let vertex = |p: &[f64; 2]| Ok(builder::vertex(layout.place(s, *p)?));
            layout.outline.vertices.iter().map(vertex).collect()
        })
        .collect::<Result<_, BrepError>>()?;
    let mut fits = Fits::default();
    let across = layout.across(&mut fits, &rings, &vertices)?;
    let along = layout.along(&mut fits, &vertices)?;
    let mut faces = layout.sides(&mut fits, &across, &along)?;
    if !seam {
        let wire = |r: usize| -> Result<Wire, BrepError> {
            let ring = nth(&across, r, node)?;
            layout.outline.order.iter().map(|k| nth(ring, *k, node).cloned()).collect()
        };
        // The start's normal is back along the turn, against its first sides' edges; the
        // end's on along it.
        faces.push(builder::try_attach_plane(&[wire(0)?.inverse()]).map_err(topology)?);
        let last = rings.len().saturating_sub(1);
        faces.push(builder::try_attach_plane(&[wire(last)?]).map_err(topology)?);
    }
    let shell: Shell = faces.into();
    Solid::try_new(vec![shell]).map_err(|e| topology(e.into()))
}
