//! A profile's polygon as a B-rep takes it (ARCHITECTURE.md §6): turned the way that makes
//! its solid's faces point out. One crossing itself is refused when its node is added
//! (`stampino_param::crosses`).

use stampino_param::NodeId;

use crate::error::BrepError;

/// The polygon `points`, the profile of `node`, its coordinates multiplied by `scale` and
/// its vertices ordered anticlockwise if `anticlockwise`, else clockwise, in the plane of
/// its first coordinate across and its second up; and for each of its edges, from its
/// vertex j to the next, the number of that edge in `points`, as the SDF numbers it.
///
/// # Errors
///
/// [`BrepError::NotFinite`] for a coordinate not finite once scaled.
pub(crate) fn polygon(
    node: NodeId,
    points: &[[f64; 2]],
    scale: f64,
    anticlockwise: bool,
) -> Result<(Vec<[f64; 2]>, Vec<usize>), BrepError> {
    let mut points = scaled(node, points, scale)?;
    let n = points.len();
    let reversed = turns_anticlockwise(&points) != anticlockwise;
    if reversed {
        points.reverse();
    }
    // Reversed, edge j runs from the given vertex n − 1 − j to n − 2 − j: the given edge
    // n − 2 − j, modulo n.
    let edges = (0..n).map(|j| if reversed { (2 * n - 2 - j) % n } else { j }).collect();
    Ok((points, edges))
}

/// Whether the polygon `points`, one that does not cross itself, runs anticlockwise in the
/// plane of its first coordinate across and its second up.
pub(crate) fn turns_anticlockwise(points: &[[f64; 2]]) -> bool {
    // A polygon that does not cross itself encloses an area, so the shoelace sum is not zero.
    let twice_area: f64 = edges(points).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
    twice_area > 0.0
}

/// The points `points` of `node`, their coordinates multiplied by `scale`.
///
/// # Errors
///
/// [`BrepError::NotFinite`] for a coordinate not finite once scaled.
pub(crate) fn scaled(
    node: NodeId,
    points: &[[f64; 2]],
    scale: f64,
) -> Result<Vec<[f64; 2]>, BrepError> {
    let points: Vec<[f64; 2]> = points.iter().map(|p| p.map(|c| c * scale)).collect();
    if !points.iter().flatten().all(|c| c.is_finite()) {
        return Err(BrepError::NotFinite { node });
    }
    Ok(points)
}

/// The polygon's edges, the last from its last vertex to its first.
fn edges(points: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    points.iter().copied().zip(points.iter().copied().cycle().skip(1))
}
