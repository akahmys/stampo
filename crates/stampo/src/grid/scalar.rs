//! The scalar type evaluators are generic over (ARCHITECTURE.md §4.5, ADR-0015).

use core::ops::{Add, Div, Mul, Neg, Sub};

/// A real number as evaluators use it: `f32` and `f64` now, a dual number when
/// sensitivities come (ADR-0015). It holds only the operations evaluators use; a dual
/// number compares by its value, then by its slopes along the probe (ADR-0044 item 2).
pub trait Scalar:
    Copy
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// Zero.
    fn zero() -> Self;
    /// `value`, rounded to the nearest value of `Self`.
    fn from_f64(value: f64) -> Self;
    /// The absolute value.
    #[must_use]
    fn absolute(self) -> Self;
    /// The larger of `self` and `other`.
    #[must_use]
    fn larger(self, other: Self) -> Self;
    /// The smaller of `self` and `other`.
    #[must_use]
    fn smaller(self, other: Self) -> Self;
    /// √(self² + other²), without overflow in the squares.
    #[must_use]
    fn hypotenuse(self, other: Self) -> Self;
    /// The square root.
    #[must_use]
    fn square_root(self) -> Self;
    /// A shape's constant of `value`, its tangent by a parameter `tangent`; `from_f64(value)`
    /// but for a type that carries the tangent (ADR-0055).
    fn constant(value: f64, tangent: f64) -> Self {
        let _ = tangent;
        Self::from_f64(value)
    }
}

/// A dual number for the sensitivity by one parameter p, its value and ∂/∂p (ADR-0055). It
/// compares by its value, then by its tangent, so that a min or max of tied terms takes the
/// derivative one-sided towards a larger p.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sens {
    /// The value.
    pub v: f64,
    /// Its derivative by p.
    pub d: f64,
}

impl PartialOrd for Sens {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        match self.v.partial_cmp(&other.v)? {
            core::cmp::Ordering::Equal => self.d.partial_cmp(&other.d),
            unequal @ (core::cmp::Ordering::Less | core::cmp::Ordering::Greater) => Some(unequal),
        }
    }
}

impl Add for Sens {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self { v: self.v + o.v, d: self.d + o.d }
    }
}

impl Sub for Sens {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self { v: self.v - o.v, d: self.d - o.d }
    }
}

impl Mul for Sens {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self { v: self.v * o.v, d: self.d * o.v + self.v * o.d }
    }
}

/// The derivative of u/v, `quotient`, from each one's value and derivative: by v² where that is
/// a number of full precision, by the quotient where it leaves the range of `f64`.
fn quotient_rate([u, a]: [f64; 2], [v, b]: [f64; 2], quotient: f64) -> f64 {
    let squared = v * v;
    if squared.is_normal() { (a * v - u * b) / squared } else { (a - quotient * b) / v }
}

impl Div for Sens {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        let v = self.v / o.v;
        Self { v, d: quotient_rate([self.v, self.d], [o.v, o.d], v) }
    }
}

impl Neg for Sens {
    type Output = Self;
    fn neg(self) -> Self {
        Self { v: -self.v, d: -self.d }
    }
}

impl Scalar for Sens {
    fn zero() -> Self {
        Self { v: 0.0, d: 0.0 }
    }
    fn from_f64(value: f64) -> Self {
        Self { v: value, d: 0.0 }
    }
    fn constant(value: f64, tangent: f64) -> Self {
        Self { v: value, d: tangent }
    }
    /// At zero, one-sided towards a larger p.
    fn absolute(self) -> Self {
        if self.v < 0.0 || (self.v == 0.0 && self.d < 0.0) { -self } else { self }
    }
    fn larger(self, other: Self) -> Self {
        if other > self { other } else { self }
    }
    fn smaller(self, other: Self) -> Self {
        if other < self { other } else { self }
    }
    /// Where both are zero, one-sided towards a larger p: hypot of the tangents.
    fn hypotenuse(self, other: Self) -> Self {
        let h = self.v.hypot(other.v);
        let d =
            if h > 0.0 { (self.v * self.d + other.v * other.d) / h } else { self.d.hypot(other.d) };
        Self { v: h, d }
    }
    fn square_root(self) -> Self {
        let s = self.v.sqrt();
        Self { v: s, d: self.d * 0.5 / s }
    }
}

impl Scalar for f64 {
    fn zero() -> Self {
        0.0
    }
    fn from_f64(value: f64) -> Self {
        value
    }
    fn absolute(self) -> Self {
        Self::abs(self)
    }
    fn larger(self, other: Self) -> Self {
        Self::max(self, other)
    }
    fn smaller(self, other: Self) -> Self {
        Self::min(self, other)
    }
    fn hypotenuse(self, other: Self) -> Self {
        Self::hypot(self, other)
    }
    fn square_root(self) -> Self {
        Self::sqrt(self)
    }
}

impl Scalar for f32 {
    fn zero() -> Self {
        0.0
    }
    /// The nearest `f32`, but ±ε, `f32`'s least positive value, for a value not zero that
    /// rounds to zero, so that it keeps its sign (ADR-0044 item 1).
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounding to the nearest f32 is the conversion this function states"
    )]
    fn from_f64(value: f64) -> Self {
        let rounded = value as Self;
        if rounded == 0.0 && value != 0.0 { EPSILON.copysign(rounded) } else { rounded }
    }
    fn absolute(self) -> Self {
        Self::abs(self)
    }
    fn larger(self, other: Self) -> Self {
        Self::max(self, other)
    }
    fn smaller(self, other: Self) -> Self {
        Self::min(self, other)
    }
    fn hypotenuse(self, other: Self) -> Self {
        Self::hypot(self, other)
    }
    fn square_root(self) -> Self {
        Self::sqrt(self)
    }
}

/// The two directions a tie is broken along, first then second, in the frame of the point a
/// dual number is differentiated by (ADR-0044 items 2 and 3).
pub(crate) type Probe = [[f64; 3]; 2];

/// `value`, a shape's, as ADR-0044 item 1 takes it: where it is zero, ε signed by the first
/// of `slopes` not zero, and zero where the deciding slope is zero or not a number.
pub(crate) fn signed(value: f64, slopes: [f64; 2]) -> f64 {
    let along = deciding(slopes);
    if value != 0.0 || along.is_nan() || along == 0.0 {
        value
    } else {
        f64::from(EPSILON).copysign(along)
    }
}

/// ε, `f32`'s least positive value, the magnitude a sign is held by where a shape's value is
/// zero or rounds to zero (ADR-0044 item 1).
pub(crate) const EPSILON: f32 = f32::from_bits(1);

/// The fixed probe: d = (1, √2, √3)/√6, then (√5, √7, √11) made a unit (ADR-0044 item 1).
pub(crate) fn probe() -> Probe {
    let unit = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        v.map(|x| x / n)
    };
    [
        unit([1.0, 2.0_f64.sqrt(), 3.0_f64.sqrt()]),
        unit([5.0_f64.sqrt(), 7.0_f64.sqrt(), 11.0_f64.sqrt()]),
    ]
}

/// A dual number for forward-mode differentiation by a point (ADR-0015, ADR-0020): a value,
/// its gradient with respect to the point's three coordinates, and its slopes along a
/// probe's two directions. It compares by its value, then by its slopes in order, so that
/// a min or max of tied terms takes the one-sided derivative along the probe (ADR-0044
/// item 2); where all three are equal, `larger` and `smaller` keep `self`, the earlier
/// operand.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dual {
    /// The value.
    pub(crate) value: f64,
    /// Its derivatives by x, y and z.
    pub(crate) gradient: [f64; 3],
    /// Its derivatives along the probe's two directions.
    pub(crate) slopes: [f64; 2],
}

impl Dual {
    /// The coordinate `axis` of a point, at `value`: its derivative by itself is 1, its
    /// slopes the probe's components on that axis.
    pub(crate) fn variable(value: f64, axis: usize, probe: &Probe) -> Self {
        let mut gradient = [0.0; 3];
        if let Some(d) = gradient.get_mut(axis) {
            *d = 1.0;
        }
        let along = |d: &[f64; 3]| d.get(axis).copied().unwrap_or(0.0);
        Self { value, gradient, slopes: probe.each_ref().map(along) }
    }

    /// `value` with the gradient `gradient`, its slopes the gradient's along `probe`.
    pub(crate) fn new(value: f64, gradient: [f64; 3], probe: &Probe) -> Self {
        let along = |d: &[f64; 3]| gradient[0] * d[0] + gradient[1] * d[1] + gradient[2] * d[2];
        Self { value, gradient, slopes: probe.each_ref().map(along) }
    }

    /// `value` with `of`'s derivatives scaled by `by`.
    fn scaled(value: f64, of: Self, by: f64) -> Self {
        Self { value, gradient: of.gradient.map(|d| d * by), slopes: of.slopes.map(|d| d * by) }
    }

    /// `value` with the derivatives joined with `other`'s, component by component, by
    /// `join`.
    fn joined(self, other: Self, value: f64, join: impl Fn(f64, f64) -> f64) -> Self {
        let [a, b, c] = self.gradient;
        let [d, e, f] = other.gradient;
        let ([s, t], [u, v]) = (self.slopes, other.slopes);
        Self {
            value,
            gradient: [join(a, d), join(b, e), join(c, f)],
            slopes: [join(s, u), join(t, v)],
        }
    }

    /// The product with `other`, its derivatives u′v + uv′.
    fn product(self, other: Self) -> Self {
        let (u, v) = (self.value, other.value);
        self.joined(other, u * v, |a, b| a * v + u * b)
    }

    /// The quotient by `other`, its derivatives (u′v − uv′)/v².
    fn quotient(self, other: Self) -> Self {
        let (u, v) = (self.value, other.value);
        self.joined(other, u / v, |a, b| quotient_rate([u, a], [v, b], u / v))
    }
}

/// The slope that decides a tie: along the first direction, or the second where the first
/// is zero.
fn deciding([first, second]: [f64; 2]) -> f64 {
    if first == 0.0 { second } else { first }
}

impl PartialEq for Dual {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(core::cmp::Ordering::Equal)
    }
}

impl PartialOrd for Dual {
    /// By value, then by the slopes along the probe in order.
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        use core::cmp::Ordering::Equal;
        let ([a, b], [c, d]) = (self.slopes, other.slopes);
        match self.value.partial_cmp(&other.value) {
            Some(Equal) => match a.partial_cmp(&c) {
                Some(Equal) => b.partial_cmp(&d),
                unequal => unequal,
            },
            unequal => unequal,
        }
    }
}

impl Add for Dual {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        self.joined(other, self.value + other.value, |a, b| a + b)
    }
}

impl Sub for Dual {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self.joined(other, self.value - other.value, |a, b| a - b)
    }
}

impl Mul for Dual {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        self.product(other)
    }
}

impl Div for Dual {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        self.quotient(other)
    }
}

impl Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            value: -self.value,
            gradient: self.gradient.map(|d| -d),
            slopes: self.slopes.map(|d| -d),
        }
    }
}

impl Scalar for Dual {
    fn zero() -> Self {
        Self::from_f64(0.0)
    }
    fn from_f64(value: f64) -> Self {
        Self { value, gradient: [0.0; 3], slopes: [0.0; 2] }
    }
    /// At zero, one-sided along the probe: negated where the deciding slope is negative.
    fn absolute(self) -> Self {
        if self.value < 0.0 || (self.value == 0.0 && deciding(self.slopes) < 0.0) {
            -self
        } else {
            self
        }
    }
    fn larger(self, other: Self) -> Self {
        if other > self { other } else { self }
    }
    fn smaller(self, other: Self) -> Self {
        if other < self { other } else { self }
    }
    /// Where both are zero, one-sided along the probe: hypot(ε a′, ε b′) = ε hypot(a′, b′),
    /// the derivatives the arguments' weighted by their deciding slopes; a zero gradient
    /// where neither has one, as evaluators take it of operands clamped at zero.
    fn hypotenuse(self, other: Self) -> Self {
        let h = self.value.hypot(other.value);
        let (u, v) = if h > 0.0 {
            (self.value / h, other.value / h)
        } else {
            let (a, b) = match (self.slopes[0], other.slopes[0]) {
                (0.0, 0.0) => (self.slopes[1], other.slopes[1]),
                _ => (self.slopes[0], other.slopes[0]),
            };
            let s = a.hypot(b);
            if s > 0.0 { (a / s, b / s) } else { return Self::from_f64(h) }
        };
        self.joined(other, h, |a, b| u * a + v * b)
    }
    /// At zero, one-sided along the probe: √(ε s′) is of a lower order than ε, so the
    /// derivatives are kept for their signs, the slope being unbounded.
    fn square_root(self) -> Self {
        let s = self.value.sqrt();
        if s > 0.0 { Self::scaled(s, self, 0.5 / s) } else { Self { value: s, ..self } }
    }
}

#[cfg(test)]
mod tests {
    use super::{Dual, Scalar, probe};

    /// The coordinates at `p`, their slopes along the fixed probe.
    fn variables(p: [f64; 3]) -> [Dual; 3] {
        let probe = probe();
        [0, 1, 2].map(|axis| Dual::variable(p[axis], axis, &probe))
    }

    /// Through every operation, a value's slopes are its gradient's along the probe, as
    /// `Dual::new` sets them: a sum, a difference, a product, a quotient, a negation, a
    /// square root and a hypotenuse, at a point where none is zero.
    #[test]
    fn slopes_are_the_gradient_along_the_probe() {
        let [x, y, z] = variables([0.7, -1.3, 2.1]);
        let two = Dual::from_f64(2.0);
        let e = -((x * y - z / (x + two)).hypotenuse(y - z) * x.square_root());
        let want = Dual::new(e.value, e.gradient, &probe());
        let close = e.slopes.iter().zip(want.slopes).all(|(a, b)| (a - b).abs() < 1e-12);
        assert!(close, "{:?} against {:?}", e.slopes, want.slopes);
    }

    /// Worked out by hand at the origin, where the probe's first direction d has slopes
    /// d_x < d_y < d_z along the axes: of x and y tied, the smaller is x and the larger y,
    /// whichever comes first; |−x| is x; hypot(x, y) has the gradient (d_x, d_y, 0) made a
    /// unit; √x keeps x's derivatives (ADR-0044 item 2).
    #[test]
    fn ties_and_kinks_take_the_slope_along_the_probe() {
        let [x, y, _] = variables([0.0; 3]);
        let bits = |d: Dual| d.gradient.map(f64::to_bits);
        assert_eq!(bits(y.smaller(x)), bits(x));
        assert_eq!(bits(x.larger(y)), bits(y));
        assert_eq!(bits((-x).absolute()), bits(x));
        let [dx, dy, _] = probe()[0];
        let h = x.hypotenuse(y).gradient;
        let n = dx.hypot(dy);
        let want = [dx / n, dy / n, 0.0];
        assert!(h.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-15), "{h:?} against {want:?}");
        assert_eq!(bits(x.square_root()), bits(x));
    }

    /// A value rounding to zero in `f32` keeps its sign as ±ε, ε `f32`'s least positive
    /// value, and zero stays zero of its sign; a value that rounds to `f32`'s least
    /// subnormal or above rounds as `as` does (ADR-0044 item 1).
    #[test]
    fn a_value_rounding_to_zero_keeps_its_sign() {
        let f = <f32 as Scalar>::from_f64;
        let cases = [
            (1e-50, 1),
            (-1e-50, 0x8000_0001),
            (0.0, 0),
            (-0.0, 0x8000_0000),
            (1e-45, 1),
            (1e-40, 71_362),
            (f64::MIN_POSITIVE, 1),
        ];
        for (value, want) in cases {
            assert_eq!(f(value).to_bits(), want, "{value:e}");
        }
        assert!(f(f64::NAN).is_nan());
    }
}
