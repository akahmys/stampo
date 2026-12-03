//! A scroll as a solid (ARCHITECTURE.md §6): its profile, a polygon or a closed curve, run
//! clockwise in (ρ, z) and turned anticlockwise about z, so that its faces point out. Its
//! sides are bicubic patches fitted through their points, one for each of the profile's
//! edges or knot spans and each piece of the turn between its laws' knots, where a law may
//! bend; its ends are exact planes on the sides' edges there. A full turn whose ends meet
//! has no ends, its last sides sharing its first's edges. Each edge is made once, from where
//! it lies, a vertex of the profile along a piece or an edge of it at a piece's end, so that
//! the faces beside it share it without a search. The sides are numbered as the field's
//! (`stampino::scroll`), a curve of one span one closed edge.

use std::f64::consts::{PI, TAU};

use arris::math::{Frame, Point3, Vec3};
use stampino::curve::{orientation, point};
use stampino_param::{Curve, Graph, Law, Node, NodeId, Profile, Scroll};

use crate::Numbered;
use crate::error::{BrepError, ProfileProblem};
use crate::fit::{self, Fits};
use crate::kernel;
use crate::nurbs::{Net, Patch};
use crate::{clear, curve, profile};

/// The faces of the scroll `node`: a side for each edge of its profile and each piece of
/// its turn, and two ends unless its ends meet, counted as two.
pub(crate) fn faces(graph: &Graph, node: NodeId, scroll: &Scroll) -> Result<usize, BrepError> {
    let edges = match scroll.profile() {
        Profile::Polygon(points) => points.len(),
        Profile::Curve(id) => curve::span_count(graph, node, *id)?,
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
pub(crate) const ACROSS: usize = 17;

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
#[derive(Clone)]
pub(crate) struct Side {
    pub(crate) points: Vec<[f64; 2]>,
    front: usize,
    back: usize,
}

/// The profile as it runs: its vertices, its sides as the field numbers them, and the
/// sides in the order they run.
#[derive(Clone)]
pub(crate) struct Outline {
    vertices: Vec<[f64; 2]>,
    pub(crate) sides: Vec<Side>,
    pub(crate) order: Vec<usize>,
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

    /// The pieces of the turn, between t = 0 and 1 and each knot inside either law's domain, each with its number of points: a step of at most [`STEP`], and at least
    /// [`ALONG`] points.
    fn pieces(&self) -> Vec<(f64, f64, usize)> {
        let mut breaks = vec![0.0, 1.0];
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

    /// Whether the scroll `node` of `profile` keeps clear of the z axis, its scale above
    /// zero, over its whole turn (`clear`).
    fn clear(&self, graph: &Graph, node: NodeId, profile: &Profile) -> Result<(), BrepError> {
        let least = match profile {
            Profile::Polygon(points) => points.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
            Profile::Curve(id) => {
                let Node::Curve(c) = graph.get(*id)? else {
                    return Err(BrepError::Unsupported { node });
                };
                clear::least_u(c)?
            }
        };
        let laws = [self.centre_rho, self.scale].map(|law| (law, domain(law)));
        let pieces = self.pieces().into_iter().map(|(t0, t1, _)| (t0, t1));
        clear::turn(node, laws, self.factor, least, pieces)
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
        Ok(station)
    }

    /// The stations of each piece, `count` along it from `t0` to `t1`, each piece's ends at
    /// its breaks' own bits, which the pieces beside share.
    fn stations(&self, node: NodeId) -> Result<Vec<Vec<Station>>, BrepError> {
        self.pieces()
            .into_iter()
            .map(|(t0, t1, count)| {
                fit::along(t0, t1, count).map(|t| self.station(node, t)).collect()
            })
            .collect()
    }
}

impl Station {
    /// The point of the profile's local point (u, v) here, in millimetres.
    fn place(&self, centre_z: f64, [u, v]: [f64; 2]) -> Point3 {
        let rho = self.rho + self.scale * u;
        Point3::new(rho * self.cos, rho * self.sin, centre_z + self.scale * v)
    }
}

/// The profile of `node` run clockwise, or anticlockwise if not `clockwise`: a scroll's runs
/// clockwise in (ρ, z), turned anticlockwise; a sweep's anticlockwise in (u, v), along its
/// tangent u × v.
///
/// # Errors
///
/// The errors in taking a curve's turn, a curve crossing itself among them, and in
/// evaluating it.
pub(crate) fn outline(
    graph: &Graph,
    node: NodeId,
    profile: &Profile,
    clockwise: bool,
) -> Result<Outline, BrepError> {
    let (outline, anticlockwise) = match profile {
        Profile::Polygon(points) => (polygon_outline(points), profile::turns_anticlockwise(points)),
        Profile::Curve(id) => {
            let Node::Curve(c) = graph.get(*id)? else {
                return Err(BrepError::Unsupported { node });
            };
            (curve_outline(c)?, orientation(*id, c)? > 0.0)
        }
    };
    Ok(outline.wound(anticlockwise, clockwise))
}

impl Outline {
    /// The outline, running anticlockwise if `anticlockwise`, run clockwise, or anticlockwise
    /// if not `clockwise`.
    pub(crate) fn wound(self, anticlockwise: bool, clockwise: bool) -> Self {
        let Outline { vertices, mut sides, mut order } = self;
        if anticlockwise == clockwise {
            for side in &mut sides {
                side.points.reverse();
                std::mem::swap(&mut side.front, &mut side.back);
            }
            order.reverse();
        }
        Outline { vertices, sides, order }
    }
}

/// The polygon `points` as it runs: its vertices, a side from each to the next.
pub(crate) fn polygon_outline(points: &[[f64; 2]]) -> Outline {
    let count = points.len();
    let sides = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .enumerate()
        .map(|(k, (&a, &b))| Side { points: vec![a, b], front: k, back: (k + 1) % count })
        .collect();
    Outline { vertices: points.to_vec(), sides, order: (0..count).collect() }
}

/// The closed curve `c` as it runs: its vertices at the starts of its knot spans, its
/// sides, [`ACROSS`] points along each span.
pub(crate) fn curve_outline(c: &Curve) -> Result<Outline, BrepError> {
    let knots = c.knots();
    let starts: Vec<f64> = curve::spans(knots).map(|(a, _)| a).collect();
    let last = knots.last().copied().unwrap_or(0.0);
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
    Ok(Outline { vertices, sides, order: (0..count).collect() })
}

/// The number of points the faces of the scroll `node` are fitted through, as
/// [`solid`] fits them, counted from its numbers alone.
pub(crate) fn points(graph: &Graph, node: NodeId, scroll: &Scroll) -> Result<usize, BrepError> {
    let across = across(graph, node, scroll.profile())?;
    let along: usize = Turn::new(graph, node, scroll, 1.0)?.pieces().iter().map(|p| p.2).sum();
    Ok(across.saturating_mul(along))
}

/// The points across `profile`, the profile of `node`, its sides are fitted through at each
/// station: two for each of a polygon's edges, [`ACROSS`] for each of a curve's knot spans.
pub(crate) fn across(graph: &Graph, node: NodeId, profile: &Profile) -> Result<usize, BrepError> {
    Ok(match profile {
        Profile::Polygon(points) => 2 * points.len(),
        Profile::Curve(id) => {
            let Node::Curve(c) = graph.get(*id)? else {
                return Err(BrepError::Unsupported { node });
            };
            ACROSS * curve::spans(c.knots()).count()
        }
    })
}

/// The scroll laid out: its node, its profile run clockwise, the stations of each piece of
/// its turn, its centre's z, and whether it turns a full turn, its last station then made
/// its first.
struct Layout {
    node: NodeId,
    outline: Outline,
    stations: Vec<Vec<Station>>,
    centre_z: f64,
}

impl Layout {
    fn place(&self, station: &Station, p: [f64; 2]) -> Point3 {
        station.place(self.centre_z, p)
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
            let (a, b) = (self.place(&first, *p), self.place(&last, *p));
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

    /// The points of `side` along `piece`, `[i][j]`, i across the side and j along the turn.
    fn grid(&self, side: &Side, piece: &[Station]) -> Vec<Vec<[f64; 3]>> {
        let at = |s: &Station, p: [f64; 2]| {
            let q = self.place(s, p);
            [q.x, q.y, q.z]
        };
        side.points.iter().map(|p| piece.iter().map(|s| at(s, *p)).collect()).collect()
    }

    /// The plane of the profile at `station`, its normal along the turn, or back along it if
    /// `back`.
    fn plane(&self, station: &Station, back: bool) -> Result<Frame, BrepError> {
        let sign = if back { -1.0 } else { 1.0 };
        let origin =
            Point3::new(station.rho * station.cos, station.rho * station.sin, self.centre_z);
        let along = Vec3::new(-sign * station.sin, sign * station.cos, 0.0);
        Frame::new(origin, along, Vec3::new(station.cos, station.sin, 0.0))
            .map_err(|e| kernel::refused(self.node, e))
    }
}

/// The patch fitted through `grid`, `[i][j]`, of `node`.
pub(crate) fn fitted(
    fits: &mut Fits,
    node: NodeId,
    grid: &[Vec<[f64; 3]>],
) -> Result<Patch, BrepError> {
    let ([u, v], controls) = fits.net(grid).ok_or(BrepError::Fit { node })?;
    Ok(Patch {
        degrees: [fit::degree(grid.len()), fit::degree(grid.first().map_or(0, Vec::len))],
        knots: [u, v],
        weights: controls.iter().map(|row| vec![1.0; row.len()]).collect(),
        points: controls
            .into_iter()
            .map(|row| row.into_iter().map(|[x, y, z]| Point3::new(x, y, z)).collect())
            .collect(),
    })
}

/// Each side's edge across the start and across the end of a solid swept in pieces, with
/// whether it runs the side's way, kept as its patches are made.
pub(crate) struct Ends {
    starts: Vec<(usize, bool)>,
    ends: Vec<(usize, bool)>,
    pieces: usize,
}

impl Ends {
    /// No edge yet, for `count` sides of `pieces` pieces each.
    pub(crate) fn new(count: usize, pieces: usize) -> Self {
        Self { starts: vec![(0, true); count], ends: vec![(0, true); count], pieces }
    }

    /// Side `k`'s piece `m`'s patch's edges, from `Net::patch`: its bottom kept where it is
    /// the first piece, its top where it is the last.
    pub(crate) fn keep(&mut self, k: usize, m: usize, [bottom, _, top, _]: [(usize, bool); 4]) {
        if let Some(slot) = self.starts.get_mut(k).filter(|_| m == 0) {
            *slot = bottom;
        }
        if let Some(slot) = self.ends.get_mut(k).filter(|_| m + 1 == self.pieces) {
            *slot = top;
        }
    }

    /// The start's and the end's boundaries, the sides in the profile's `order`: the start's
    /// normal is back along the way, its edges walked against the profile; the end's on along
    /// it, its edges walked with it.
    pub(crate) fn caps(
        &self,
        node: NodeId,
        order: &[usize],
    ) -> Result<[Vec<(usize, bool)>; 2], BrepError> {
        let at = |edges: &[(usize, bool)], k: &usize| edges.get(*k).copied();
        let start: Vec<(usize, bool)> = order
            .iter()
            .rev()
            .map(|k| at(&self.starts, k).map(|(e, runs)| (e, !runs)))
            .collect::<Option<_>>()
            .ok_or(BrepError::Fit { node })?;
        let end: Vec<(usize, bool)> = order
            .iter()
            .map(|k| at(&self.ends, k))
            .collect::<Option<_>>()
            .ok_or(BrepError::Fit { node })?;
        Ok([start, end])
    }

    /// Each face's number, as the SDF's: each of `count` sides' pieces its side's number,
    /// then the start's and the end's, which a `seam` leaves out.
    pub(crate) fn numbers(&self, count: usize, seam: bool) -> Vec<usize> {
        let ends = if seam { 0..0 } else { count..count + 2 };
        (0..count).flat_map(|k| vec![k; self.pieces]).chain(ends).collect()
    }
}

/// The scroll `node` as a solid in millimetres, its lengths multiplied by `scale`, its faces
/// the sides, each side's pieces in turn, then the start and the end, each with its number
/// among the shape's faces as the SDF numbers them: a piece its side's. Each side is a patch
/// fitted through its points, across the side along u and along the turn along v, so that
/// S_u × S_v points out of a profile run clockwise in (ρ, z) and turned anticlockwise; the
/// patches beside one another share their boundary rows, and a full turn's last ones its
/// first's, its last station made its first.
///
/// # Errors
///
/// [`ProfileProblem::Scale`] for a scale, and [`ProfileProblem::Touch`] for a point of the
/// profile's distance from the z axis, not shown above 10⁻⁷ mm anywhere in the turn
/// (`clear`); [`ProfileProblem::Seam`] for a full turn whose ends do not meet; and the
/// errors in evaluating it, fitting its faces and joining them.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    scroll: &Scroll,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let turn = Turn::new(graph, node, scroll, scale)?;
    let outline = outline(graph, node, scroll.profile(), true)?;
    turn.clear(graph, node, scroll.profile())?;
    let (stations, seam) = (turn.stations(node)?, turn.full());
    let mut layout = Layout { node, outline, stations, centre_z: turn.centre_z };
    if seam {
        layout.close()?;
    }
    let (mut fits, mut net) = (Fits::default(), Net::default());
    let count = layout.outline.sides.len();
    let mut ends = Ends::new(count, layout.stations.len());
    for (k, side) in layout.outline.sides.iter().enumerate() {
        for (m, piece) in layout.stations.iter().enumerate() {
            let patch = fitted(&mut fits, node, &layout.grid(side, piece))?;
            ends.keep(k, m, net.patch(node, &patch, true)?);
        }
    }
    if !seam {
        let rings = layout.rings();
        let (first, last) = (rings.first(), rings.last());
        let (Some(first), Some(last)) = (first, last) else {
            return Err(BrepError::Fit { node });
        };
        let [start, end] = ends.caps(node, &layout.outline.order)?;
        net.plane(node, layout.plane(first, true)?, &start)?;
        net.plane(node, layout.plane(last, false)?, &end)?;
    }
    Ok((net.finish(), ends.numbers(count, seam)))
}
