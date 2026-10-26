//! The scalar type evaluators are generic over (ARCHITECTURE.md §4.5, ADR-0015).

use core::ops::{Add, Div, Mul, Neg, Sub};

/// A real number as evaluators use it: `f32` and `f64` now, a dual number when
/// sensitivities come (ADR-0015). It holds only the operations evaluators use; a dual
/// number compares by its real part.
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
    #[expect(
        clippy::cast_possible_truncation,
        reason = "rounding to the nearest f32 is the conversion this function states"
    )]
    fn from_f64(value: f64) -> Self {
        value as Self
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

#[cfg(test)]
/// A dual number for forward-mode differentiation by a point (ADR-0015, ADR-0020): a value
/// and its gradient with respect to the point's three coordinates. It compares by its value
/// alone; where two are equal, `larger` and `smaller` keep `self`, the earlier operand.
/// Built for the tests until Hermite data uses it (ADR-0020).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Dual {
    /// The value.
    pub(crate) value: f64,
    /// Its derivatives by x, y and z.
    pub(crate) gradient: [f64; 3],
}

#[cfg(test)]
impl Dual {
    /// The coordinate `axis` of a point, at `value`: its derivative by itself is 1.
    pub(crate) fn variable(value: f64, axis: usize) -> Self {
        let mut gradient = [0.0; 3];
        if let Some(d) = gradient.get_mut(axis) {
            *d = 1.0;
        }
        Self { value, gradient }
    }

    /// The value `value` with the gradient `gradient` scaled by `by`.
    fn scaled(value: f64, gradient: [f64; 3], by: f64) -> Self {
        Self { value, gradient: gradient.map(|d| d * by) }
    }

    /// The gradient joined with `other`'s, component by component, by `join`.
    fn joined(self, other: Self, join: impl Fn(f64, f64) -> f64) -> [f64; 3] {
        let [a, b, c] = self.gradient;
        let [d, e, f] = other.gradient;
        [join(a, d), join(b, e), join(c, f)]
    }

    /// The gradient of the product with `other`: u′v + uv′.
    fn product(self, other: Self) -> [f64; 3] {
        let (u, v) = (self.value, other.value);
        self.joined(other, |a, b| a * v + u * b)
    }

    /// The gradient of the quotient by `other`: (u′v − uv′)/v².
    fn quotient(self, other: Self) -> [f64; 3] {
        let (u, v) = (self.value, other.value);
        self.joined(other, |a, b| (a * v - u * b) / (v * v))
    }
}

#[cfg(test)]
impl PartialEq for Dual {
    fn eq(&self, other: &Self) -> bool {
        self.value.partial_cmp(&other.value) == Some(core::cmp::Ordering::Equal)
    }
}

#[cfg(test)]
impl PartialOrd for Dual {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        self.value.partial_cmp(&other.value)
    }
}

#[cfg(test)]
impl Add for Dual {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self { value: self.value + other.value, gradient: self.joined(other, |a, b| a + b) }
    }
}

#[cfg(test)]
impl Sub for Dual {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self { value: self.value - other.value, gradient: self.joined(other, |a, b| a - b) }
    }
}

#[cfg(test)]
impl Mul for Dual {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Self { value: self.value * other.value, gradient: self.product(other) }
    }
}

#[cfg(test)]
impl Div for Dual {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        Self { value: self.value / other.value, gradient: self.quotient(other) }
    }
}

#[cfg(test)]
impl Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        Self { value: -self.value, gradient: self.gradient.map(|d| -d) }
    }
}

#[cfg(test)]
impl Scalar for Dual {
    fn zero() -> Self {
        Self::from_f64(0.0)
    }
    fn from_f64(value: f64) -> Self {
        Self { value, gradient: [0.0; 3] }
    }
    /// At zero, the gradient as it is: the derivative from the right.
    fn absolute(self) -> Self {
        if self.value < 0.0 { -self } else { self }
    }
    fn larger(self, other: Self) -> Self {
        if other > self { other } else { self }
    }
    fn smaller(self, other: Self) -> Self {
        if other < self { other } else { self }
    }
    /// Where both are zero, a zero gradient: evaluators take it of operands clamped at zero,
    /// whose own gradients are zero there.
    fn hypotenuse(self, other: Self) -> Self {
        let h = self.value.hypot(other.value);
        if h > 0.0 {
            let gradient = self.joined(other, |a, b| (self.value * a + other.value * b) / h);
            Self { value: h, gradient }
        } else {
            Self::from_f64(h)
        }
    }
    /// At zero, a zero gradient, the derivative being unbounded there.
    fn square_root(self) -> Self {
        let s = self.value.sqrt();
        if s > 0.0 { Self::scaled(s, self.gradient, 0.5 / s) } else { Self::from_f64(s) }
    }
}
