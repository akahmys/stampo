//! A sweep or a loft as a solid (ARCHITECTURE.md §6, ADR-0051, ADR-0052): its profile, a
//! polygon or a closed curve, or a loft's section at each fraction of the way
//! (`stampino::sweep::Swept::section`), run anticlockwise in its local (u, v) plane and
//! carried along its path in the frame its field takes (`stampino::sweep::Swept::station`),
//! so that its faces point out. Its sides are bicubic patches fitted through their points,
//! one for each of the profile's edges or knot spans and each piece of the path between its
//! breaks, its own and its laws' knots and a loft's sections' fractions, where it may bend;
//! its ends are exact planes on the sides' edges there. A closed path has no ends, its last
//! sides sharing its first's edges. The sides are numbered as the field's
//! (`stampino::sweep`), a curve of one span one closed edge.

use std::f64::consts::PI;

use arris::math::{Frame, Point3, Vec3};
use stampino::sweep::{Blended, Station, Swept};
use stampino::vector;
use stampino_param::{Graph, Loft, NodeId, Profile, SEAM_ANGLE, Sweep};

use crate::Numbered;
use crate::error::{BrepError, ProfileProblem};
use crate::fit::{self, Fits};
use crate::kernel;
use crate::nurbs::Net;
use crate::scroll::{self, Outline, Side};

/// The most the frame may turn between two points along a piece, its tangent's turn and
/// its twist's together: a scroll's step (`scroll::STEP`), π/64.
const STEP: f64 = PI / 64.0;

/// The fewest points along a sweep's piece.
const ALONG: usize = 5;

/// The fewest points along a loft's piece, its section changing along it: Q34's, its sides
/// within 9.375 × 10⁻⁶ mm of the surface (ADR-0052).
const LOFT_ALONG: usize = 17;

/// The most points along a piece: a turn of 2π at [`STEP`], and its first point.
const MOST: usize = 129;

/// The points a piece's turn is summed over, evenly along it, its ends included.
const SAMPLES: u32 = 32;

/// Two points of a closed path's ends closer than this, in the sum of the coordinates'
/// differences in millimetres, are one.
const SAME_POINT: f64 = 1e-9;

/// The pieces of the sweep, between each two of its breaks (`Swept::breaks`), each with its
/// number of points: a turn of at most [`STEP`] between two, at least `fewest` and at most
/// [`MOST`].
fn pieces(swept: &Swept<'_>, fewest: usize) -> Result<Vec<(f64, f64, usize)>, BrepError> {
    let breaks = swept.breaks();
    let mut out = Vec::with_capacity(breaks.len());
    for (&t0, &t1) in breaks.iter().zip(breaks.iter().skip(1)) {
        let mut turn = 0.0;
        let mut last: Option<Station> = None;
        for k in 0..=SAMPLES {
            let here = swept.station(t0 + (t1 - t0) * f64::from(k) / f64::from(SAMPLES))?;
            if let Some(before) = last {
                let cosine = vector::dot(before.tangent, here.tangent).clamp(-1.0, 1.0);
                turn += cosine.acos() + (here.twist - before.twist).abs();
            }
            last = Some(here);
        }
        // A whole number from 0 to MOST − 1, a turn not finite taken as the most.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a whole number from 0 to 128"
        )]
        let steps = (turn / STEP).ceil().clamp(0.0, 128.0) as usize;
        let steps = if turn.is_finite() { steps } else { MOST - 1 };
        out.push((t0, t1, (steps + 1).clamp(fewest, MOST)));
    }
    Ok(out)
}

/// The fractions of the way of each piece's points, `count` along it from `t0` to `t1`,
/// each piece's ends at its breaks' own bits, which the pieces beside share.
fn fractions(pieces: &[(f64, f64, usize)]) -> Vec<Vec<f64>> {
    pieces.iter().map(|&(t0, t1, count)| fit::along(t0, t1, count).collect()).collect()
}

/// The faces of a sweep or a loft of `edges` sides: a side for each edge and each piece
/// of its path, and two ends unless its path closes.
fn face_count(swept: &Swept<'_>, edges: usize, fewest: usize) -> Result<usize, BrepError> {
    let ends = if swept.is_closed() { 0 } else { 2 };
    Ok(edges.saturating_mul(pieces(swept, fewest)?.len()).saturating_add(ends))
}

/// The edges of `profile`, the profile of `node`: a polygon's, or a curve's spans.
fn edges(graph: &Graph, node: NodeId, profile: &Profile) -> Result<usize, BrepError> {
    match profile {
        Profile::Polygon(points) => Ok(points.len()),
        Profile::Curve(id) => crate::curve::span_count(graph, node, *id),
    }
}

/// The faces of the sweep `node`: a side for each edge of its profile and each piece of its
/// path, and two ends unless its path closes.
pub(crate) fn faces(graph: &Graph, node: NodeId, sweep: &Sweep) -> Result<usize, BrepError> {
    let edges = edges(graph, node, sweep.profile())?;
    face_count(&Swept::new(graph, sweep)?, edges, ALONG)
}

/// The number of points the faces of the sweep `node` are fitted through, as [`solid`]
/// fits them.
pub(crate) fn points(graph: &Graph, node: NodeId, sweep: &Sweep) -> Result<usize, BrepError> {
    let across = scroll::across(graph, node, sweep.profile())?;
    let along: usize = pieces(&Swept::new(graph, sweep)?, ALONG)?.iter().map(|p| p.2).sum();
    Ok(across.saturating_mul(along))
}

/// The profile a loft's sides are counted by: a curve section where any is one, whose
/// spans a polygon read as a curve has as many of as edges, or its first.
fn loft_profile(loft: &Loft) -> Option<&Profile> {
    let sections = loft.sections();
    let curve = sections.iter().find(|s| matches!(s.profile(), Profile::Curve(_)));
    curve.or_else(|| sections.first()).map(stampino_param::Section::profile)
}

/// The faces of the loft `node`: a side for each edge of its sections and each piece of its
/// path, and its two ends.
pub(crate) fn loft_faces(graph: &Graph, node: NodeId, loft: &Loft) -> Result<usize, BrepError> {
    let edges = edges(graph, node, loft_profile(loft).ok_or(BrepError::Fit { node })?)?;
    face_count(&Swept::loft(graph, loft)?, edges, LOFT_ALONG)
}

/// The number of points the faces of the loft `node` are fitted through, as [`loft_solid`]
/// fits them.
pub(crate) fn loft_points(graph: &Graph, node: NodeId, loft: &Loft) -> Result<usize, BrepError> {
    let profile = loft_profile(loft).ok_or(BrepError::Fit { node })?;
    let across = scroll::across(graph, node, profile)?;
    let along: usize = pieces(&Swept::loft(graph, loft)?, LOFT_ALONG)?.iter().map(|p| p.2).sum();
    Ok(across.saturating_mul(along))
}

/// The point of the local point `p` at `station`, in millimetres: the graph's unit times
/// `factor`.
fn place(station: &Station, p: [f64; 2], factor: f64) -> [f64; 3] {
    station.place(p).map(|c| c * factor)
}

/// The points of side `k` along `piece`, `[i][j]`, i across the side and j along the path,
/// the side's points at station j those of `outlines[j]`; none where an outline has not
/// the first's points.
fn grid(
    k: usize,
    piece: &[Station],
    outlines: &[Outline],
    factor: f64,
) -> Option<Vec<Vec<[f64; 3]>>> {
    let across = outlines.first()?.sides.get(k)?.points.len();
    (0..across)
        .map(|i| {
            piece
                .iter()
                .zip(outlines)
                .map(|(s, o)| {
                    let side = o.sides.get(k).filter(|side| side.points.len() == across)?;
                    side.points.get(i).map(|p| place(s, *p, factor))
                })
                .collect()
        })
        .collect()
}

/// The plane of the profile at `station`, its normal along the path, or back along it if
/// `back`, its x the profile's u.
fn plane(node: NodeId, station: &Station, back: bool, factor: f64) -> Result<Frame, BrepError> {
    let sign = if back { -1.0 } else { 1.0 };
    let [x, y, z] = station.origin.map(|c| c * factor);
    let [tx, ty, tz] = station.tangent.map(|c| sign * c);
    let [ux, uy, uz] = station.u;
    Frame::new(Point3::new(x, y, z), Vec3::new(tx, ty, tz), Vec3::new(ux, uy, uz))
        .map_err(|e| kernel::refused(node, e))
}

/// A closed path's last station made its first, once each of the profile's points is found
/// to meet itself there, within [`SAME_POINT`] and the seam's angle the graph lets through
/// (`SEAM_ANGLE`), so that the seam's points are the same bits.
fn close(
    node: NodeId,
    stations: &mut [Vec<Station>],
    sides: &[Side],
    factor: f64,
) -> Result<(), BrepError> {
    let first = stations.first().and_then(|s| s.first()).copied();
    let last = stations.last().and_then(|s| s.last()).copied();
    let (Some(first), Some(last)) = (first, last) else {
        return Err(BrepError::Fit { node });
    };
    let apart =
        |a: [f64; 3], b: [f64; 3]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs();
    for p in sides.iter().flat_map(|side| &side.points) {
        let (a, b) = (place(&first, *p, factor), place(&last, *p, factor));
        // The graph holds the twist's turns and the ends' directions within SEAM_ANGLE,
        // which moves a point r from the path by r·SEAM_ANGLE, each coordinate by at most it.
        let reach = apart(a, first.origin.map(|c| c * factor));
        if apart(a, b) >= SAME_POINT + 3.0 * SEAM_ANGLE * reach {
            return Err(BrepError::Profile { node, problem: ProfileProblem::Seam });
        }
    }
    if let Some(last) = stations.last_mut().and_then(|s| s.last_mut()) {
        *last = first;
    }
    Ok(())
}

/// The sweep `node` as a solid in millimetres, its lengths multiplied by `scale` (see
/// [`built`]).
///
/// # Errors
///
/// [`ProfileProblem::Seam`] for a closed path whose ends do not meet within [`SAME_POINT`];
/// and the errors in evaluating it, fitting its faces and joining them.
pub(crate) fn solid(
    graph: &Graph,
    node: NodeId,
    sweep: &Sweep,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let swept = Swept::new(graph, sweep)?;
    let outline = scroll::outline(graph, node, sweep.profile(), false)?;
    built(node, &swept, scale, ALONG, |_| Ok(outline.clone()))
}

/// The loft `node` as a solid in millimetres, its lengths multiplied by `scale` (see
/// [`built`]): at each point along it, its section there as its field blends it, a polygon's
/// outline or a curve's, wound by the way its sections turn.
///
/// # Errors
///
/// The errors in evaluating it, fitting its faces and joining them.
pub(crate) fn loft_solid(
    graph: &Graph,
    node: NodeId,
    loft: &Loft,
    scale: f64,
) -> Result<Numbered, BrepError> {
    let swept = Swept::loft(graph, loft)?;
    let outline_at = |t: f64| -> Result<Outline, BrepError> {
        let (section, anticlockwise) = swept.section(t).ok_or(BrepError::Fit { node })?;
        let outline = match section {
            Blended::Polygon(points) => scroll::polygon_outline(&points),
            Blended::Curve(curve) => scroll::curve_outline(&curve)?,
        };
        Ok(outline.wound(anticlockwise, false))
    };
    built(node, &swept, scale, LOFT_ALONG, outline_at)
}

/// Each piece's stations, and the profile at each.
type Layout = (Vec<Vec<Station>>, Vec<Vec<Outline>>);

/// The stations of each piece of `swept`, at least `fewest` along it, and the profile at
/// each, by `outline_at`.
fn laid_out(
    swept: &Swept<'_>,
    fewest: usize,
    outline_at: impl Fn(f64) -> Result<Outline, BrepError>,
) -> Result<Layout, BrepError> {
    let fractions = fractions(&pieces(swept, fewest)?);
    let stations = fractions
        .iter()
        .map(|piece| piece.iter().map(|t| Ok(swept.station(*t)?)).collect())
        .collect::<Result<_, BrepError>>()?;
    let outlines = fractions
        .iter()
        .map(|piece| piece.iter().map(|t| outline_at(*t)).collect())
        .collect::<Result<_, _>>()?;
    Ok((stations, outlines))
}

/// The sweep or loft `node` as a solid in millimetres, its lengths multiplied by `scale`,
/// at least `fewest` points along each piece, `outline_at` its profile at each fraction of
/// the way, run anticlockwise; its faces the sides, each side's pieces in turn, then the
/// start and the end, each with its number among the shape's faces as the SDF numbers them:
/// a piece its side's. Each side is a patch fitted through its points, across the side along
/// u and along the path along v, so that S_u × S_v points out of a profile run anticlockwise
/// in (u, v) and carried along u × v; the patches beside one another share their boundary
/// rows, and a closed path's last ones its first's, its last station made its first.
fn built(
    node: NodeId,
    swept: &Swept<'_>,
    scale: f64,
    fewest: usize,
    outline_at: impl Fn(f64) -> Result<Outline, BrepError>,
) -> Result<Numbered, BrepError> {
    let (mut stations, outlines) = laid_out(swept, fewest, outline_at)?;
    let first = outlines.first().and_then(|o| o.first()).ok_or(BrepError::Fit { node })?;
    let seam = swept.is_closed();
    if seam {
        close(node, &mut stations, &first.sides, scale)?;
    }
    let (mut fits, mut net) = (Fits::default(), Net::default());
    let count = first.sides.len();
    // Each side's edge across the start and across the end, with whether it runs the side's
    // way.
    let (mut starts, mut ends) = (vec![(0, true); count], vec![(0, true); count]);
    let pieces = stations.len();
    for k in 0..count {
        for (m, (piece, outlines)) in stations.iter().zip(&outlines).enumerate() {
            let grid = grid(k, piece, outlines, scale).ok_or(BrepError::Fit { node })?;
            let patch = scroll::fitted(&mut fits, node, &grid)?;
            let [bottom, _, top, _] = net.patch(node, &patch, true)?;
            if let Some(slot) = starts.get_mut(k).filter(|_| m == 0) {
                *slot = bottom;
            }
            if let Some(slot) = ends.get_mut(k).filter(|_| m + 1 == pieces) {
                *slot = top;
            }
        }
    }
    if !seam {
        let first = stations.first().and_then(|s| s.first());
        let last = stations.last().and_then(|s| s.last());
        let (Some(first), Some(last)) = (first, last) else {
            return Err(BrepError::Fit { node });
        };
        let order = &outlines.first().and_then(|o| o.first()).ok_or(BrepError::Fit { node })?.order;
        let at = |edges: &[(usize, bool)], k: &usize| edges.get(*k).copied();
        // The start's normal is back along the path, its edges walked against the profile;
        // the end's on along it, its edges walked with it.
        let start: Vec<(usize, bool)> = order
            .iter()
            .rev()
            .map(|k| at(&starts, k).map(|(e, runs)| (e, !runs)))
            .collect::<Option<_>>()
            .ok_or(BrepError::Fit { node })?;
        let end: Vec<(usize, bool)> = order
            .iter()
            .map(|k| at(&ends, k))
            .collect::<Option<_>>()
            .ok_or(BrepError::Fit { node })?;
        net.plane(node, plane(node, first, true, scale)?, &start)?;
        net.plane(node, plane(node, last, false, scale)?, &end)?;
    }
    // Each side's pieces its side's number, then the start's and the end's, as the SDF's.
    let ends = if seam { 0..0 } else { count..count + 2 };
    Ok((net.finish(), (0..count).flat_map(|k| vec![k; pieces]).chain(ends).collect()))
}
