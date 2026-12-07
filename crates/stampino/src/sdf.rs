//! Signed distances of nodes, generic over the scalar (ARCHITECTURE.md §4.5): negative
//! inside, positive outside.

use crate::scalar::Scalar;

/// The signed distance from `p` to the solid cylinder of `radius` on the z axis, from
/// `z_min` to `z_max`: the extrusion of a disc.
pub fn cylinder<T: Scalar>(p: [T; 3], radius: T, z_min: T, z_max: T) -> T {
    let [x, y, z] = p;
    extrude(x.hypotenuse(y) - radius, axial(z, z_min, z_max))
}

/// The signed distance from `p` to the extrusion along z, from `z_min` to `z_max`, of the
/// closed polygon `profile` (ARCHITECTURE.md §4.1).
pub fn extrusion<T: Scalar>(p: [T; 3], profile: &[[f64; 2]], z_min: T, z_max: T) -> T {
    let [x, y, z] = p;
    extrude(polygon([x, y], profile), axial(z, z_min, z_max))
}

/// The signed distance from `p` to the full turn about z of the closed polygon `profile`
/// in the (ρ, z) half-plane: the distance in the half-plane through `p`, which holds the
/// solid's nearest point (ARCHITECTURE.md §4.1). An edge on the axis lies inside the solid,
/// not on its surface: it bounds the half-plane's region, but no distance is taken to it.
pub fn revolution<T: Scalar>(p: [T; 3], profile: &[[f64; 2]]) -> T {
    let [x, y, z] = p;
    polygon_to([x.hypotenuse(y), z], profile, off_axis)
}

/// Whether a revolution's profile edge from `a` to `b` lies off the axis, so on its surface.
pub(crate) fn off_axis(a: &[f64; 2], b: &[f64; 2]) -> bool {
    a[0] > 0.0 || b[0] > 0.0
}

/// The signed distance in the plane from `p` to the closed polygon `profile`, its last
/// vertex joined to its first: to the nearest edge, negative inside by the even-odd rule.
/// Exact for a polygon that does not cross itself.
pub fn polygon<T: Scalar>(p: [T; 2], profile: &[[f64; 2]]) -> T {
    polygon_to(p, profile, |_, _| true)
}

/// The signed distance in the plane from `p` to the closed polygon `profile`, taken only to
/// the edges `surface` accepts, every edge deciding inside: infinite if `surface` accepts
/// none, a region with no surface being empty.
fn polygon_to<T: Scalar>(
    p: [T; 2],
    profile: &[[f64; 2]],
    surface: impl Fn(&[f64; 2], &[f64; 2]) -> bool,
) -> T {
    let [x, y] = p;
    let (zero, one) = (T::zero(), T::from_f64(1.0));
    let infinite = T::from_f64(f64::INFINITY);
    // The nearest edge's offset from p and its square, the first of the least.
    let mut nearest: Option<(T, T, T)> = None;
    let mut inside = false;
    // The edges from the last vertex round to it, each vertex converted once: their order
    // changes neither the least squared distance nor the parity of the crossings.
    let Some(mut a) = profile.last() else {
        return infinite;
    };
    let (mut ax, mut ay) = (T::from_f64(a[0]), T::from_f64(a[1]));
    for b in profile {
        let (bx, by) = (T::from_f64(b[0]), T::from_f64(b[1]));
        let (ex, ey, wx, wy) = (bx - ax, by - ay, x - ax, y - ay);
        if surface(a, b) {
            // The nearest point of the edge: the projection, clamped to the edge's ends.
            let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).larger(zero).smaller(one);
            let (dx, dy) = (wx - ex * t, wy - ey * t);
            let squared = dx * dx + dy * dy;
            // Where both squares are zero, their slopes are too: the offsets' lengths, whose
            // slopes are not, decide (ADR-0044 item 2).
            let nearer = |(ox, oy, least): (T, T, T)| {
                squared < least
                    || (squared <= zero && least <= zero && dx.hypotenuse(dy) < ox.hypotenuse(oy))
            };
            if nearest.is_none_or(nearer) {
                nearest = Some((dx, dy, squared));
            }
        }
        // A ray from p towards +x crosses the edge: once per crossing, the even-odd rule.
        if (ay > y) != (by > y) && x < ax + (y - ay) * ex / ey {
            inside = !inside;
        }
        (a, ax, ay) = (b, bx, by);
    }
    // The least square's root, for every scalar the same value; where it is zero, the
    // offset's length, the same zero, so that a dual number keeps a slope there, which the
    // square's root has not (ADR-0044 item 2).
    let distance = nearest.map_or(infinite, |(dx, dy, squared)| {
        if squared > zero { squared.square_root() } else { dx.hypotenuse(dy) }
    });
    if inside { -distance } else { distance }
}

/// [`polygon`] of vertices that move, `tangents` each vertex's tangent by the parameter,
/// each vertex a [`Scalar::constant`] (ADR-0055).
pub(crate) fn polygon_moving<T: Scalar>(
    p: [T; 2],
    profile: &[[f64; 2]],
    tangents: &[[f64; 2]],
) -> T {
    let [x, y] = p;
    let (zero, one, infinite) = (T::zero(), T::from_f64(1.0), T::from_f64(f64::INFINITY));
    let vertex = |k: usize| {
        let v = profile.get(k).copied().unwrap_or([0.0; 2]);
        let d = tangents.get(k).copied().unwrap_or([0.0; 2]);
        (T::constant(v[0], d[0]), T::constant(v[1], d[1]))
    };
    let mut nearest: Option<(T, T, T)> = None;
    let mut inside = false;
    let Some(last) = profile.len().checked_sub(1) else {
        return infinite;
    };
    let (mut ax, mut ay) = vertex(last);
    for k in 0..profile.len() {
        let (bx, by) = vertex(k);
        let (ex, ey, wx, wy) = (bx - ax, by - ay, x - ax, y - ay);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).larger(zero).smaller(one);
        let (dx, dy) = (wx - ex * t, wy - ey * t);
        let squared = dx * dx + dy * dy;
        let nearer = |(ox, oy, least): (T, T, T)| {
            squared < least
                || (squared <= zero && least <= zero && dx.hypotenuse(dy) < ox.hypotenuse(oy))
        };
        if nearest.is_none_or(nearer) {
            nearest = Some((dx, dy, squared));
        }
        if (ay > y) != (by > y) && x < ax + (y - ay) * ex / ey {
            inside = !inside;
        }
        (ax, ay) = (bx, by);
    }
    let distance = nearest.map_or(infinite, |(dx, dy, squared)| {
        if squared > zero { squared.square_root() } else { dx.hypotenuse(dy) }
    });
    if inside { -distance } else { distance }
}

/// The signed distance to the extrusion along z, from `z_min` to `z_max`, of a plane region
/// whose signed distance at the point's (x, y) is `d`.
pub fn extruded<T: Scalar>(d: T, z: T, z_min: T, z_max: T) -> T {
    extrude(d, axial(z, z_min, z_max))
}

/// The axial excess of `z` over the range from `z_min` to `z_max`: negative inside it.
pub(crate) fn axial<T: Scalar>(z: T, z_min: T, z_max: T) -> T {
    let half = T::from_f64(0.5);
    (z - (z_min + z_max) * half).absolute() - (z_max - z_min) * half
}

/// The signed distance to the extrusion of a plane region, from the signed distance `d`
/// to the region in the plane and the axial excess `dz`: max(d, dz) where both are
/// negative, the length of (max(d, 0), max(dz, 0)) elsewhere.
pub(crate) fn extrude<T: Scalar>(d: T, dz: T) -> T {
    let zero = T::zero();
    d.larger(dz).smaller(zero) + d.larger(zero).hypotenuse(dz.larger(zero))
}

/// The edge of the closed polygon `profile` nearest `p` among those `surface` accepts, the
/// first on a tie, edge k running from vertex k to the next: its number and the parameter
/// of its nearest point, 0 or 1 at a vertex; none if `surface` accepts no edge.
pub(crate) fn nearest_edge(
    p: [f64; 2],
    profile: &[[f64; 2]],
    surface: impl Fn(&[f64; 2], &[f64; 2]) -> bool,
) -> Option<(usize, f64)> {
    let mut best: Option<(f64, usize, f64)> = None;
    for (k, (a, b)) in profile.iter().zip(profile.iter().cycle().skip(1)).enumerate() {
        if !surface(a, b) {
            continue;
        }
        let (ex, ey, wx, wy) = (b[0] - a[0], b[1] - a[1], p[0] - a[0], p[1] - a[1]);
        let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        let squared = (wx - ex * t).powi(2) + (wy - ey * t).powi(2);
        if best.is_none_or(|(least, _, _)| squared < least) {
            best = Some((squared, k, t));
        }
    }
    best.map(|(_, k, t)| (k, t))
}

/// The way a polygon turns: +1 anticlockwise, −1 clockwise, by the sign of its area.
pub(crate) fn turn(polygon: &[[f64; 2]]) -> f64 {
    let area: f64 = polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|([x0, y0], [x1, y1])| x0 * y1 - x1 * y0)
        .sum();
    if area < 0.0 { -1.0 } else { 1.0 }
}

/// The outward unit normal of the closed polygon `profile` at the nearest point of its edge
/// `k`, at parameter `t`: the edge's own, or at a vertex the sum of its two edges' made a
/// unit. Outward is to the right of an anticlockwise polygon, its turn by [`turn`].
pub(crate) fn outward_normal(profile: &[[f64; 2]], k: usize, t: f64) -> [f64; 2] {
    let n = profile.len();
    let turn = turn(profile);
    let edge = |k: usize| {
        let (a, b) = (profile.get(k % n), profile.get((k + 1) % n));
        let ([ax, ay], [bx, by]) = (a.copied().unwrap_or_default(), b.copied().unwrap_or_default());
        let (ex, ey) = (bx - ax, by - ay);
        let length = ex.hypot(ey);
        [turn * ey / length, -turn * ex / length]
    };
    let unit = |[x, y]: [f64; 2]| {
        let length = x.hypot(y);
        [x / length, y / length]
    };
    let ([x0, y0], [x1, y1]) = match t {
        t if t <= 0.0 => (edge(k + n - 1), edge(k)),
        t if t >= 1.0 => (edge(k), edge(k + 1)),
        _ => return edge(k),
    };
    unit([x0 + x1, y0 + y1])
}

#[cfg(test)]
mod tests {
    use super::{cylinder, polygon, revolution};

    /// The hand-worked distances are exact in f64 but for the rounding of a few operations.
    const TOLERANCE: f64 = 1e-12;

    /// Points whose distance to the cylinder of radius 2 from z = 1 to z = 5 is worked out
    /// by hand: inside to the nearer face, outside to a face or to the rim.
    #[test]
    fn distances_worked_out_by_hand() {
        let cases: [([f64; 3], f64); 6] = [
            ([0.0, 0.0, 3.0], -2.0),
            ([1.5, 0.0, 3.0], -0.5),
            ([0.0, 0.0, 4.5], -0.5),
            ([0.0, 3.0, 3.0], 1.0),
            ([0.0, 0.0, 0.0], 1.0),
            ([5.0, 0.0, 9.0], 5.0),
        ];
        for (p, want) in cases {
            let got = cylinder(p, 2.0, 1.0, 5.0);
            assert!((got - want).abs() < TOLERANCE, "{p:?}: {got} instead of {want}");
        }
    }

    /// Points whose distance to the unit square is worked out by hand: inside to an edge,
    /// outside to an edge or a corner, and on a horizontal edge's line.
    #[test]
    fn square_distances_worked_out_by_hand() {
        let square = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let cases: [([f64; 2], f64); 5] = [
            ([0.5, 0.25], -0.25),
            ([0.5, 2.0], 1.0),
            ([4.0, 5.0], 5.0),
            ([3.0, 0.0], 2.0),
            ([-1.0, 1.0], 1.0),
        ];
        for (p, want) in cases {
            let got = polygon(p, &square);
            assert!((got - want).abs() < TOLERANCE, "{p:?}: {got} instead of {want}");
        }
    }

    /// A profile on the axis alone turns into nothing: no surface, so no distance.
    #[test]
    fn a_profile_on_the_axis_alone_is_empty() {
        let on_the_axis = [[0.0, 0.0], [0.0, 1.0], [0.0, 3.0]];
        assert!(revolution([0.5, 0.0, 1.0], &on_the_axis) == f64::INFINITY);
    }
}
