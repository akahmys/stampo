//! Vectors in space, as arrays of three numbers: the one home of their arithmetic, which
//! `stampino-brep` uses too.

/// √3, the `f64` nearest it, as IEEE 754's correctly rounded square root gives it.
pub const SQRT_3: f64 = 1.732_050_807_568_877_2;

/// a − b.
#[must_use]
pub const fn sub([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ax - bx, ay - by, az - bz]
}

/// a · b.
#[must_use]
pub const fn dot([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> f64 {
    ax * bx + ay * by + az * bz
}

/// a × b.
#[must_use]
pub const fn cross([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

/// c·x + d·y.
#[must_use]
pub const fn blend(c: f64, [xx, xy, xz]: [f64; 3], d: f64, [yx, yy, yz]: [f64; 3]) -> [f64; 3] {
    [c * xx + d * yx, c * xy + d * yy, c * xz + d * yz]
}

/// a's length.
#[must_use]
pub fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// a made a unit; not finite for a zero vector.
#[must_use]
pub fn unit(a: [f64; 3]) -> [f64; 3] {
    let length = length(a);
    a.map(|c| c / length)
}

/// p moved `by` along d.
#[must_use]
pub const fn along(p: [f64; 3], d: [f64; 3], by: f64) -> [f64; 3] {
    blend(1.0, p, by, d)
}

/// Whether each coordinate is finite.
#[must_use]
pub fn finite(a: [f64; 3]) -> bool {
    a.iter().all(|c| c.is_finite())
}

#[cfg(test)]
mod tests {
    use super::{SQRT_3, along, blend, cross, dot, finite, length, sub, unit};

    #[test]
    fn sqrt_3_is_the_correctly_rounded_root() {
        assert_eq!(SQRT_3.to_bits(), 3.0_f64.sqrt().to_bits(), "{SQRT_3}");
    }

    /// Each helper against values worked out by hand (TESTING.md T8), exact in `f64`.
    #[test]
    fn each_helper_gives_the_values_worked_out_by_hand() {
        let bits = |v: [f64; 3]| v.map(f64::to_bits);
        let (a, b) = ([1.0, 2.0, 3.0], [4.0, -5.0, 6.0]);
        assert_eq!(bits(sub(a, b)), bits([-3.0, 7.0, -3.0]), "a − b");
        assert_eq!(dot(a, b).to_bits(), 12.0_f64.to_bits(), "a · b: 4 − 10 + 18");
        assert_eq!(bits(cross(a, b)), bits([27.0, 6.0, -13.0]), "a × b: 12 + 15, 12 − 6, −5 − 8");
        assert_eq!(bits(blend(2.0, a, -1.0, b)), bits([-2.0, 9.0, 0.0]), "2a − b");
        assert_eq!(bits(along(a, b, 0.5)), bits([3.0, -0.5, 6.0]), "a + b/2");
        assert_eq!(length([2.0, 3.0, 6.0]).to_bits(), 7.0_f64.to_bits(), "√(4 + 9 + 36)");
        assert_eq!(bits(unit([0.0, 3.0, 4.0])), bits([0.0, 0.6, 0.8]), "(0, 3, 4)/5");
        assert!(finite(a) && !finite([1.0, f64::NAN, 0.0]), "finite");
    }
}
