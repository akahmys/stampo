//! Signed distances of nodes, generic over the scalar (ARCHITECTURE.md §4.5): negative
//! inside, positive outside.

use crate::scalar::Scalar;

/// The signed distance from `p` to the solid cylinder of `radius` on the z axis, from
/// `z_min` to `z_max`.
///
/// In the half-plane of (ρ, z), ρ the distance from the axis, the cylinder is a rectangle.
/// With the radial excess dr = ρ − radius and the axial excess dz = |z − mid| − half its
/// height, the distance is max(dr, dz) where both are negative, and the length of
/// (max(dr, 0), max(dz, 0)) elsewhere.
pub fn cylinder<T: Scalar>(p: [T; 3], radius: T, z_min: T, z_max: T) -> T {
    let [x, y, z] = p;
    let half = T::from_f64(0.5);
    let mid = (z_min + z_max) * half;
    let half_height = (z_max - z_min) * half;
    let dr = x.hypotenuse(y) - radius;
    let dz = (z - mid).absolute() - half_height;
    let zero = T::zero();
    dr.larger(dz).smaller(zero) + dr.larger(zero).hypotenuse(dz.larger(zero))
}

#[cfg(test)]
mod tests {
    use super::cylinder;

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
}
