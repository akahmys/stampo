//! Dual-number arithmetic in `Sens` for carrying ∂/∂p through a nearest point's search
//! (ADR-0055).
//!
//! A search's foot is found in `f64`, as the field finds it, polished by one Newton step on
//! its condition `g(u) = 0`, and its tangent by `p` is the implicit function's, `−g_p / g_u`,
//! each of `g_p` and `g_u` taken by evaluating `g` in `Sens` with one of `p` and `u` seeded.

use crate::scalar::{Scalar, Sens};

/// A constant: no tangent.
pub(crate) const fn c(v: f64) -> Sens {
    Sens { v, d: 0.0 }
}

/// A value and its tangent.
pub(crate) const fn s(v: f64, d: f64) -> Sens {
    Sens { v, d }
}

/// `sin a` and `cos a`.
pub(crate) fn sin_cos(a: Sens) -> (Sens, Sens) {
    let (sin, cos) = a.v.sin_cos();
    (s(sin, cos * a.d), s(cos, -sin * a.d))
}

/// `atan2(y, x)`.
pub(crate) fn atan2(y: Sens, x: Sens) -> Sens {
    // By the direction, so that no square leaves the range of `f64`.
    let r = x.v.hypot(y.v);
    let d = if r > 0.0 { (x.v / r * y.d - y.v / r * x.d) / r } else { 0.0 };
    s(y.v.atan2(x.v), d)
}

/// A point with no tangent.
pub(crate) fn lift3(a: [f64; 3]) -> [Sens; 3] {
    a.map(c)
}

/// The values of a dual point.
pub(crate) fn values3(a: [Sens; 3]) -> [f64; 3] {
    a.map(|e| e.v)
}

/// `a − b`.
pub(crate) fn sub3(a: [Sens; 3], b: [Sens; 3]) -> [Sens; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// `a · b`.
pub(crate) fn dot3(a: [Sens; 3], b: [Sens; 3]) -> Sens {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a × b`.
pub(crate) fn cross3(a: [Sens; 3], b: [Sens; 3]) -> [Sens; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `k·a + l·b`.
pub(crate) fn blend3(k: Sens, a: [Sens; 3], l: Sens, b: [Sens; 3]) -> [Sens; 3] {
    [k * a[0] + l * b[0], k * a[1] + l * b[1], k * a[2] + l * b[2]]
}

/// `a`'s length.
pub(crate) fn length3(a: [Sens; 3]) -> Sens {
    dot3(a, a).square_root()
}

/// `a` made a unit.
pub(crate) fn unit3(a: [Sens; 3]) -> [Sens; 3] {
    let l = length3(a);
    a.map(|e| e / l)
}

/// The implicit function's tangent of a foot `u` at which `g(u) = 0`: `−g_p / g_u`, `g_p`
/// `g`'s tangent with `p` seeded and `u` held, `g_u` its tangent with `u` seeded and `p`
/// held; none where `g_u` is zero or not finite (a flat foot, refused by the caller).
pub(crate) fn implicit(g_p: f64, g_u: f64) -> Option<f64> {
    (g_u != 0.0 && g_u.is_finite()).then(|| -g_p / g_u)
}

#[cfg(test)]
mod tests {
    use super::{atan2, implicit, s, sin_cos};

    #[test]
    fn implicit_refuses_zero_and_non_finite_denominator() {
        assert_eq!(implicit(1.0, 0.0), None);
        assert_eq!(implicit(1.0, -0.0), None);
        assert_eq!(implicit(1.0, f64::NAN), None);
        assert_eq!(implicit(1.0, f64::INFINITY), None);
        assert_eq!(implicit(3.0, 2.0), Some(-1.5));
    }

    #[test]
    fn sin_cos_and_atan2_carry_derivatives() {
        let a = s(0.7, 2.5);
        let (sn, cs) = sin_cos(a);
        assert!((sn.d - 2.5 * 0.7_f64.cos()).abs() < 1e-15);
        assert!((cs.d + 2.5 * 0.7_f64.sin()).abs() < 1e-15);
        let ang = atan2(s(3.0, 1.0), s(4.0, -2.0));
        // d/dp atan2(y, x) = (x*y' - y*x') / (x^2 + y^2) = (4*1 - 3*(-2)) / 25 = 10/25 = 0.4
        assert!((ang.d - 0.4).abs() < 1e-15);
    }

    /// An angle's and a quotient's derivatives are those of the numbers made ordinary, however
    /// small or great the numbers, whose squares are no floats.
    #[test]
    fn derivatives_of_numbers_whose_squares_are_no_floats() {
        for size in [1e-300, 1e-162, 1e-90, 1e160, 1e300] {
            let (y, x) = (s(3.0 * size, size), s(4.0 * size, -2.0 * size));
            let angle = atan2(y, x).d;
            assert!((angle - 0.4).abs() < 1e-15, "{angle} at {size:e}");
            // (3/4)′ = (1·4 − 3·(−2))/16.
            let quotient = (y / x).d;
            assert!((quotient - 0.625).abs() < 1e-15, "{quotient} at {size:e}");
        }
    }
}
