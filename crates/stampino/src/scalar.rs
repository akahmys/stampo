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
