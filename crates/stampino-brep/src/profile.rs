//! A profile's polygon as a B-rep takes it (ARCHITECTURE.md §6): one that does not cross
//! itself, the evaluator's even-odd rule having no face to match a polygon that does, turned
//! the way that makes its solid's faces point out.

use stampino_param::{NodeId, Profile};
use truck_modeling::{Vertex, Wire, builder};

use crate::error::{BrepError, ProfileProblem};

/// The polygon of `profile`, the profile of `node`, its coordinates multiplied by `scale`
/// and its vertices ordered anticlockwise if `anticlockwise`, else clockwise, in the plane
/// of its first coordinate across and its second up.
///
/// # Errors
///
/// [`BrepError::Unsupported`] for a curve, [`BrepError::NotFinite`] for a coordinate not
/// finite once scaled, and [`ProfileProblem::Crossing`] for a polygon two of whose edges
/// meet other than at the vertex two neighbours share.
pub(crate) fn polygon(
    node: NodeId,
    profile: &Profile,
    scale: f64,
    anticlockwise: bool,
) -> Result<Vec<[f64; 2]>, BrepError> {
    let Profile::Polygon(points) = profile else {
        return Err(BrepError::Unsupported { node });
    };
    let mut points: Vec<[f64; 2]> = points.iter().map(|p| p.map(|c| c * scale)).collect();
    if !points.iter().flatten().all(|c| c.is_finite()) {
        return Err(BrepError::NotFinite { node });
    }
    if crosses(&points) {
        return Err(BrepError::Profile { node, problem: ProfileProblem::Crossing });
    }
    // A polygon that does not cross itself encloses an area, so the shoelace sum is not zero.
    let twice_area: f64 = edges(&points).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    if (twice_area > 0.0) != anticlockwise {
        points.reverse();
    }
    Ok(points)
}

/// The closed wire through `vertices`, the last joined to the first by a line.
pub(crate) fn closed(vertices: &[Vertex]) -> Wire {
    let next = vertices.iter().cycle().skip(1);
    vertices.iter().zip(next).map(|(a, b)| builder::line(a, b)).collect()
}

/// The polygon's edges, the last from its last vertex to its first.
fn edges(points: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    points.iter().copied().zip(points.iter().copied().cycle().skip(1))
}

/// Whether two of the polygon's edges meet other than at the vertex two neighbours share,
/// each pair tried: neighbours meet elsewhere only by folding back along each other.
fn crosses(points: &[[f64; 2]]) -> bool {
    let edges: Vec<_> = edges(points).collect();
    let count = edges.len();
    (0..count).any(|i| {
        (i + 1..count).any(|j| {
            let ((a, b), (c, d)) = (edges[i], edges[j]);
            if j == i + 1 {
                folds(b, a, d)
            } else if i == 0 && j == count - 1 {
                folds(a, b, c)
            } else {
                meet([a, b], [c, d])
            }
        })
    })
}

/// Whether the edges from `shared` to `u` and to `v` overlap: on one line, on one side.
fn folds(shared: [f64; 2], u: [f64; 2], v: [f64; 2]) -> bool {
    let dot = (u[0] - shared[0]) * (v[0] - shared[0]) + (u[1] - shared[1]) * (v[1] - shared[1]);
    turn(shared, u, v) == 0.0 && dot > 0.0
}

/// Whether the segments meet, at a point inside both or at an end of either.
fn meet([a, b]: [[f64; 2]; 2], [c, d]: [[f64; 2]; 2]) -> bool {
    let sides = [turn(c, d, a), turn(c, d, b), turn(a, b, c), turn(a, b, d)];
    let apart = |s: f64, t: f64| (s < 0.0 && t > 0.0) || (s > 0.0 && t < 0.0);
    if apart(sides[0], sides[1]) && apart(sides[2], sides[3]) {
        return true;
    }
    [(sides[0], [c, d], a), (sides[1], [c, d], b), (sides[2], [a, b], c), (sides[3], [a, b], d)]
        .iter()
        .any(|&(side, segment, p)| side == 0.0 && between(segment, p))
}

/// Twice the signed area of the triangle `a`, `b`, `p`: positive when `p` lies to the left
/// of `a` to `b`, zero on its line.
fn turn(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// Whether `p`, on the segment's line, lies within its box, so on the segment.
fn between([a, b]: [[f64; 2]; 2], p: [f64; 2]) -> bool {
    (0..2).all(|k| a[k].min(b[k]) <= p[k] && p[k] <= a[k].max(b[k]))
}
