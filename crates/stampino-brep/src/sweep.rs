//! A sweep as a solid (ARCHITECTURE.md §6, ADR-0051): its profile, a polygon or a closed
//! curve, run anticlockwise in its local (u, v) plane and carried along its path in the
//! frame its field takes (`stampino::sweep::Swept::station`), so that its faces point out.
//! Its sides are bicubic patches fitted through their points, one for each of the profile's
//! edges or knot spans and each piece of the path between its own and its laws' knots,
//! where it may bend; its ends are exact planes on the sides' edges there. A closed path has
//! no ends, its last sides sharing its first's edges. The sides are numbered as the field's
//! (`stampino::sweep`), a curve of one span one closed edge.

use std::f64::consts::PI;

use arris::math::{Frame, Point3, Vec3};
use stampino::sweep::{Station, Swept};
use stampino::vector;
use stampino_param::{Graph, NodeId, Profile, SEAM_ANGLE, Sweep};

use crate::Numbered;
use crate::error::{BrepError, ProfileProblem};
use crate::fit::{self, Fits};
use crate::kernel;
use crate::nurbs::Net;
use crate::scroll::{self, Side};

/// The most the frame may turn between two points along a piece, its tangent's turn and
/// its twist's together: a scroll's step (`scroll::STEP`), π/64.
const STEP: f64 = PI / 64.0;

/// The fewest points along a piece.
const ALONG: usize = 5;

/// The most points along a piece: a turn of 2π at [`STEP`], and its first point.
const MOST: usize = 129;

/// The points a piece's turn is summed over, evenly along it, its ends included.
const SAMPLES: u32 = 32;

/// Two points of a closed path's ends closer than this, in the sum of the coordinates'
/// differences in millimetres, are one.
const SAME_POINT: f64 = 1e-9;

/// The pieces of the sweep, between each two of its breaks (`Swept::breaks`), each with its
/// number of points: a turn of at most [`STEP`] between two, at least [`ALONG`] and at most
/// [`MOST`].
fn pieces(swept: &Swept<'_>) -> Result<Vec<(f64, f64, usize)>, BrepError> {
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
        out.push((t0, t1, (steps + 1).clamp(ALONG, MOST)));
    }
    Ok(out)
}

/// The stations of each piece, `count` along it from `t0` to `t1`, each piece's ends at its
/// breaks' own bits, which the pieces beside share.
fn stations(
    swept: &Swept<'_>,
    pieces: &[(f64, f64, usize)],
) -> Result<Vec<Vec<Station>>, BrepError> {
    pieces
        .iter()
        .map(|&(t0, t1, count)| {
            (0..count)
                .map(|i| {
                    let t = match i {
                        0 => t0,
                        _ if i + 1 == count => t1,
                        _ => t0 + (t1 - t0) * fit::parameter(i, count),
                    };
                    Ok(swept.station(t)?)
                })
                .collect()
        })
        .collect()
}

/// The faces of the sweep `node`: a side for each edge of its profile and each piece of its
/// path, and two ends unless its path closes.
pub(crate) fn faces(graph: &Graph, node: NodeId, sweep: &Sweep) -> Result<usize, BrepError> {
    let swept = Swept::new(graph, sweep)?;
    let edges = match sweep.profile() {
        Profile::Polygon(points) => points.len(),
        Profile::Curve(id) => crate::curve::span_count(graph, node, *id)?,
    };
    let ends = if swept.is_closed() { 0 } else { 2 };
    Ok(edges.saturating_mul(pieces(&swept)?.len()).saturating_add(ends))
}

/// The number of points the faces of the sweep `node` are fitted through, as [`solid`]
/// fits them.
pub(crate) fn points(graph: &Graph, node: NodeId, sweep: &Sweep) -> Result<usize, BrepError> {
    let across = scroll::across(graph, node, sweep.profile())?;
    let along: usize = pieces(&Swept::new(graph, sweep)?)?.iter().map(|p| p.2).sum();
    Ok(across.saturating_mul(along))
}

/// The point of the local point `p` at `station`, in millimetres: the graph's unit times
/// `factor`.
fn place(station: &Station, p: [f64; 2], factor: f64) -> [f64; 3] {
    station.place(p).map(|c| c * factor)
}

/// The points of `side` along `piece`, `[i][j]`, i across the side and j along the path.
fn grid(side: &Side, piece: &[Station], factor: f64) -> Vec<Vec<[f64; 3]>> {
    side.points.iter().map(|p| piece.iter().map(|s| place(s, *p, factor)).collect()).collect()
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

/// The sweep `node` as a solid in millimetres, its lengths multiplied by `scale`, its faces
/// the sides, each side's pieces in turn, then the start and the end, each with its number
/// among the shape's faces as the SDF numbers them: a piece its side's. Each side is a patch
/// fitted through its points, across the side along u and along the path along v, so that
/// S_u × S_v points out of a profile run anticlockwise in (u, v) and carried along u × v; the
/// patches beside one another share their boundary rows, and a closed path's last ones its
/// first's, its last station made its first.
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
    let mut stations = stations(&swept, &pieces(&swept)?)?;
    let seam = swept.is_closed();
    if seam {
        close(node, &mut stations, &outline.sides, scale)?;
    }
    let (mut fits, mut net) = (Fits::default(), Net::default());
    let count = outline.sides.len();
    // Each side's edge across the start and across the end, with whether it runs the side's
    // way.
    let (mut starts, mut ends) = (vec![(0, true); count], vec![(0, true); count]);
    let pieces = stations.len();
    for (k, side) in outline.sides.iter().enumerate() {
        for (m, piece) in stations.iter().enumerate() {
            let patch = scroll::fitted(&mut fits, node, &grid(side, piece, scale))?;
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
        let order = &outline.order;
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
