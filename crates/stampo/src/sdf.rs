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
    let off_axis = |a: &[f64; 2], b: &[f64; 2]| a[0] > 0.0 || b[0] > 0.0;
    polygon_to([x.hypotenuse(y), z], profile, off_axis)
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
    let mut nearest = T::from_f64(f64::INFINITY);
    let mut inside = false;
    // The edges from the last vertex round to it, each vertex converted once: their order
    // changes neither the least squared distance nor the parity of the crossings.
    let Some(mut a) = profile.last() else {
        return nearest;
    };
    let (mut ax, mut ay) = (T::from_f64(a[0]), T::from_f64(a[1]));
    for b in profile {
        let (bx, by) = (T::from_f64(b[0]), T::from_f64(b[1]));
        let (ex, ey, wx, wy) = (bx - ax, by - ay, x - ax, y - ay);
        if surface(a, b) {
            // The nearest point of the edge: the projection, clamped to the edge's ends.
            let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).larger(zero).smaller(one);
            let (dx, dy) = (wx - ex * t, wy - ey * t);
            nearest = nearest.smaller(dx * dx + dy * dy);
        }
        // A ray from p towards +x crosses the edge: once per crossing, the even-odd rule.
        if (ay > y) != (by > y) && x < ax + (y - ay) * ex / ey {
            inside = !inside;
        }
        (a, ax, ay) = (b, bx, by);
    }
    let distance = nearest.square_root();
    if inside { -distance } else { distance }
}

/// The signed distance to the extrusion along z, from `z_min` to `z_max`, of a plane region
/// whose signed distance at the point's (x, y) is `d`.
pub fn extruded<T: Scalar>(d: T, z: T, z_min: T, z_max: T) -> T {
    extrude(d, axial(z, z_min, z_max))
}

/// The axial excess of `z` over the range from `z_min` to `z_max`: negative inside it.
fn axial<T: Scalar>(z: T, z_min: T, z_max: T) -> T {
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
