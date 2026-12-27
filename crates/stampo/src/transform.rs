//! Placements: turns about the z axis, which circular patterns give their operands, and the
//! general part a transform gives, the placement G · Rz(α) (ARCHITECTURE.md §5.1,
//! ADR-0017).

use std::f64::consts::{FRAC_PI_2, TAU};

use stampo_param::{Graph, Tangents, Transform, Value};

use crate::error::EvalError;
use crate::raster::Bounds;
use crate::scalar::{Scalar, Sens};

/// The angle of copy `k` of `count` under a pattern, for a node already turned by `angle`:
/// turns about one axis add. A B-rep's copies take the same angles, bit for bit.
#[must_use]
pub fn copy_angle(angle: f64, k: u32, count: u32) -> f64 {
    angle + TAU * f64::from(k) / f64::from(count)
}

/// The sine and cosine of a turn by `angle`: 0 and ±1 exactly where `angle` is the `f64`
/// nearest a multiple of a quarter turn, `angle.sin_cos()` otherwise (ADR-0044 item 5). A
/// solid's turn and a B-rep's take theirs here, so that a copy turned a quarter takes a
/// point on the lattice to one.
#[must_use]
pub fn sin_cos(angle: f64) -> (f64, f64) {
    let k = (angle / FRAC_PI_2).round();
    if angle.is_finite() && angle.to_bits() == nearest_quarters(k).to_bits() {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the count's residue, a whole number from 0 to 3"
        )]
        return match k.rem_euclid(4.0) as u8 {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        };
    }
    angle.sin_cos()
}

/// The `f64` nearest k · π/2: of k · (π/2)'s rounding and its two neighbours, the one
/// nearest k · π/2 held as k times π/2's `f64` and that `f64`'s error, 6.123233995736766e-17,
/// the product's own rounding taken by a fused multiply-add.
fn nearest_quarters(k: f64) -> f64 {
    const LOW: f64 = 6.123_233_995_736_766e-17;
    let c = k * FRAC_PI_2;
    let error = k.mul_add(FRAC_PI_2, -c) + k * LOW;
    let off = |x: f64| ((x - c) - error).abs();
    [c.next_down(), c.next_up()]
        .into_iter()
        .fold(c, |best, x| if off(x) < off(best) { x } else { best })
}

/// A turn about the z axis by an angle, anticlockwise seen from +z.
#[derive(Clone, Copy, Debug)]
struct Rotation {
    cos: f64,
    sin: f64,
}

impl Rotation {
    /// The turn by `angle`, in radians.
    fn about_z(angle: f64) -> Self {
        let (sin, cos) = sin_cos(angle);
        Self { cos, sin }
    }

    /// `p` turned.
    fn apply(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        [self.cos * x - self.sin * y, self.sin * x + self.cos * y, z]
    }

    /// `p` turned back: where the solid turned has the point the unturned one has at `p`.
    fn invert(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        [self.cos * x + self.sin * y, -self.sin * x + self.cos * y, z]
    }

    /// The turn as a matrix, rows first.
    fn matrix(self) -> Matrix {
        [[self.cos, -self.sin, 0.0], [self.sin, self.cos, 0.0], [0.0, 0.0, 1.0]]
            .map(|row| row.map(Sens::from_f64))
    }
}

/// A matrix, rows first, its entries carrying their tangents by a parameter.
type Matrix = [[Sens; 3]; 3];

/// `a` · `b`, each entry summed in one order.
fn product(a: &Matrix, b: &Matrix) -> Matrix {
    a.map(|row| [0, 1, 2].map(|j| row[0] * b[0][j] + row[1] * b[1][j] + row[2] * b[2][j]))
}

/// `m` · `v`.
fn times<T: Scalar>(m: &[[T; 3]; 3], v: [T; 3]) -> [T; 3] {
    m.map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// `m`ᵀ · `v`.
fn times_transposed<T: Scalar>(m: &[[T; 3]; 3], v: [T; 3]) -> [T; 3] {
    [0, 1, 2].map(|j| m[0][j] * v[0] + m[1][j] * v[1] + m[2][j] * v[2])
}

/// A similarity, p ↦ s · Q · p + t, Q orthogonal and s positive: the general part G of a
/// placement, as transforms compose it, each number with its tangent by a parameter, zero
/// without one (ADR-0055). A B-rep's instances are placed by the same, bit for bit
/// (ADR-0017).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    q: Matrix,
    t: [Sens; 3],
    s: Sens,
}

impl Affine {
    /// The identity.
    pub const IDENTITY: Self = {
        let (o, i) = (Sens { v: 0.0, d: 0.0 }, Sens { v: 1.0, d: 0.0 });
        Self { q: [[i, o, o], [o, i, o], [o, o, i]], t: [o; 3], s: i }
    };

    /// Its numbers in one order: Q's rows, t and s.
    fn numbers(&self) -> impl Iterator<Item = Sens> {
        self.q.into_iter().flatten().chain(self.t).chain([self.s])
    }

    /// The bits of its tangents, a placement's key beside [`Affine::bits`].
    pub(crate) fn tangent_bits(&self) -> [u64; 13] {
        let mut out = [0; 13];
        for (slot, number) in out.iter_mut().zip(self.numbers()) {
            *slot = number.d.to_bits();
        }
        out
    }

    /// Whether a parameter moves it: a tangent not zero.
    pub(crate) fn moves(&self) -> bool {
        self.numbers().any(|number| number.d != 0.0)
    }

    /// The transform `t`'s map, its values read from `graph`: p ↦ t + R · M · (s · p), M the
    /// mirror, I − 2nnᵀ/(n · n), and R the turn by Rodrigues' formula about the unit axis.
    ///
    /// # Errors
    ///
    /// The graph's error reading a value.
    pub fn of(graph: &Graph, t: &Transform) -> Result<Self, EvalError> {
        Self::of_by(graph, t, None)
    }

    /// [`Affine::of`], its tangents by the parameter `by` beside it, none for none.
    ///
    /// # Errors
    ///
    /// The graph's error reading a value or its tangent.
    pub(crate) fn of_by(
        graph: &Graph,
        t: &Transform,
        by: Option<&Tangents>,
    ) -> Result<Self, EvalError> {
        let n = |v: Value| -> Result<Sens, EvalError> {
            Ok(Sens { v: graph.number(v)?, d: by.map_or(0.0, |by| by.of(v)) })
        };
        let three =
            |[x, y, z]: [Value; 3]| -> Result<[Sens; 3], EvalError> { Ok([n(x)?, n(y)?, n(z)?]) };
        let one = Sens::from_f64(1.0);
        let axis = three(t.axis())?;
        let length = axis[0].hypotenuse(axis[1]).hypotenuse(axis[2]);
        let [x, y, z] = axis.map(|c| c / length);
        let angle = n(t.angle())?;
        let (sin, cos) = sin_cos(angle.v);
        let (sin, cos) = (Sens { v: sin, d: cos * angle.d }, Sens { v: cos, d: -sin * angle.d });
        let k = one - cos;
        let turn = [
            [cos + x * x * k, x * y * k - z * sin, x * z * k + y * sin],
            [y * x * k + z * sin, cos + y * y * k, y * z * k - x * sin],
            [z * x * k - y * sin, z * y * k + x * sin, cos + z * z * k],
        ];
        let q = match t.mirror() {
            Some(normal) => {
                let m = three(normal)?;
                let nn = m[0] * m[0] + m[1] * m[1] + m[2] * m[2];
                let mut mirror = m.map(|a| m.map(|b| Sens::from_f64(-2.0) * a * b / nn));
                for (i, row) in mirror.iter_mut().enumerate() {
                    row[i] = row[i] + one;
                }
                product(&turn, &mirror)
            }
            None => turn,
        };
        Ok(Self { q, t: three(t.translation())?, s: n(t.scale())? })
    }

    /// The move by `t`.
    #[must_use]
    pub fn translation(t: [f64; 3]) -> Self {
        Self::translation_with(t.map(Sens::from_f64))
    }

    /// The move by `t`, carrying its tangent.
    pub(crate) const fn translation_with(t: [Sens; 3]) -> Self {
        Self { t, ..Self::IDENTITY }
    }

    /// `self` · Rz(`angle`) · `other`: `other` first, then the turn by `angle` about z.
    #[must_use]
    pub fn then(&self, angle: f64, other: &Self) -> Self {
        let turned = product(&self.q, &Rotation::about_z(angle).matrix());
        let moved = times(&turned, other.t);
        Self {
            q: product(&turned, &other.q),
            t: [0, 1, 2].map(|i| self.s * moved[i] + self.t[i]),
            s: self.s * other.s,
        }
    }

    /// Its bits, the key a table holds it by.
    #[must_use]
    pub fn bits(&self) -> [u64; 13] {
        let mut out = [0; 13];
        for (slot, number) in out.iter_mut().zip(self.numbers()) {
            *slot = number.v.to_bits();
        }
        out
    }

    /// The orthogonal part, rows first, and the translation.
    #[must_use]
    pub fn parts(&self) -> ([[f64; 3]; 3], [f64; 3]) {
        (self.q.map(|row| row.map(|e| e.v)), self.t.map(|e| e.v))
    }

    /// `p` mapped.
    fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let (q, t) = self.parts();
        let turned = times(&q, p);
        [0, 1, 2].map(|i| self.s.v * turned[i] + t[i])
    }

    /// `p` mapped back: Qᵀ · (p − t) / s.
    fn invert(&self, p: [f64; 3]) -> [f64; 3] {
        let (q, t) = self.parts();
        inverted((&q, t, self.s.v), p)
    }
}

/// Qᵀ · (p − t) / s, in the numbers or with their tangents.
fn inverted<T: Scalar>((q, t, s): (&[[T; 3]; 3], [T; 3], T), p: [T; 3]) -> [T; 3] {
    times_transposed(q, [0, 1, 2].map(|i| p[i] - t[i])).map(|e| e / s)
}

/// Where an instance is placed: G · Rz(α), G none where no transform is reached, so that
/// such an instance is turned as before, bit for bit (ADR-0017).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    angle: f64,
    rotation: Rotation,
    general: Option<Affine>,
}

impl Placement {
    /// The turn by `angle` alone.
    #[must_use]
    pub fn about_z(angle: f64) -> Self {
        Self::new(angle, None)
    }

    /// The turn by `angle`, then `general`, none for the identity.
    pub(crate) fn new(angle: f64, general: Option<Affine>) -> Self {
        Self { angle, rotation: Rotation::about_z(angle), general }
    }

    /// The angle about z, in radians.
    #[must_use]
    pub const fn angle(&self) -> f64 {
        self.angle
    }

    /// The general part, none where no transform is reached.
    #[must_use]
    pub const fn general(&self) -> Option<&Affine> {
        self.general.as_ref()
    }

    /// The scale its distances are multiplied by: φ′(p) = s · φ(G⁻¹p).
    #[must_use]
    pub fn scale(&self) -> f64 {
        self.scale_sens().v
    }

    /// Its bits, the angle's and the general part's: a key two tables of placements share.
    pub(crate) fn bits(&self) -> (u64, [u64; 13]) {
        (self.angle.to_bits(), self.general.unwrap_or(Affine::IDENTITY).bits())
    }

    /// Whether a parameter moves it: a tangent of its general part not zero.
    pub(crate) fn moves(&self) -> bool {
        self.general.is_some_and(|g| g.moves())
    }

    /// `p` mapped back, and its tangent by a parameter; the turn about z, a pattern's whole
    /// count's, is fixed.
    pub(crate) fn invert_sens(&self, p: [f64; 3]) -> [Sens; 3] {
        let p = p.map(Sens::from_f64);
        let back = self.general.map_or(p, |g| inverted((&g.q, g.t, g.s), p));
        let v = self.rotation.invert(back.map(|e| e.v));
        let d = self.rotation.invert(back.map(|e| e.d));
        [0, 1, 2].map(|i| Sens { v: v[i], d: d[i] })
    }

    /// The scale, and its tangent by a parameter.
    pub(crate) fn scale_sens(&self) -> Sens {
        self.general.map_or(Sens { v: 1.0, d: 0.0 }, |g| g.s)
    }

    /// `p` mapped: where the solid placed has the unplaced one's `p`.
    fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let p = self.rotation.apply(p);
        self.general.map_or(p, |g| g.apply(p))
    }

    /// `p` mapped back: where the solid placed has the point the unplaced one has at `p`.
    pub(crate) fn invert(&self, p: [f64; 3]) -> [f64; 3] {
        let p = self.general.map_or(p, |g| g.invert(p));
        self.rotation.invert(p)
    }

    /// A direction turned as the solid is, scale left out: a gradient's or a normal's.
    pub(crate) fn direction(&self, v: [f64; 3]) -> [f64; 3] {
        let v = self.rotation.apply(v);
        self.general.map_or(v, |g| times(&g.parts().0, v))
    }

    /// A direction turned back, `direction`'s transpose: a probe's in the unplaced shape,
    /// along which a gradient there has the slope its turn has along the probe placed.
    pub(crate) fn back(&self, v: [f64; 3]) -> [f64; 3] {
        let v = self.general.map_or(v, |g| times_transposed(&g.parts().0, v));
        self.rotation.invert(v)
    }

    /// The box outside which the distance of a shape within `shape`, placed, is at least
    /// `band`: the box of `shape`'s corners placed, grown by the band, which no scale
    /// changes.
    pub(crate) fn bounds(&self, shape: &Bounds, band: f64) -> Bounds {
        shape.mapped(|p| self.apply(p)).grown(band)
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use super::{Affine, Placement, copy_angle, sin_cos};
    use crate::raster::Bounds;

    /// k · π/2's nearest `f64`, for k from −8 to 12: k · (π/2)'s rounding, but at k = 11 its
    /// neighbour above, 17.278759594743864 (π to 60 digits in exact rationals, 2026-11-28).
    fn quarters() -> impl Iterator<Item = (i32, f64)> {
        (-8..=12)
            .map(|k| (k, if k == 11 { 17.278_759_594_743_864 } else { f64::from(k) * FRAC_PI_2 }))
    }

    /// A box placed is its corners' box grown by the band, whatever places it: a turn about
    /// z by a pattern's angle, 0.6 and 0.8 its sine and cosine, the same turn by a general
    /// part, and that turn after a scale of 2 and a move, the band unscaled (worked by hand).
    #[test]
    fn a_box_placed_is_its_corners_placed_and_the_band() {
        let shape = Bounds { lo: [0.0, 0.0, -1.0], hi: [10.0, 5.0, 2.0] };
        let angle = 0.6_f64.atan2(0.8);
        let turn = Affine::IDENTITY.then(angle, &Affine::IDENTITY);
        let mut twice = Affine::translation([1.0, 2.0, 3.0]);
        twice.s.v = 2.0;
        let turned = ([-3.5, -0.5, -1.5], [8.5, 10.5, 2.5]);
        let cases = [
            (Placement::about_z(angle), turned),
            (Placement::new(0.0, Some(turn)), turned),
            (Placement::new(angle, Some(twice)), ([-5.5, 1.5, 0.5], [17.5, 22.5, 7.5])),
        ];
        for (placement, (lo, hi)) in cases {
            let got = placement.bounds(&shape, 0.5);
            for (got, want) in got.lo.iter().chain(&got.hi).zip(lo.iter().chain(&hi)) {
                assert!((got - want).abs() < 1e-12, "{got} instead of {want}: {placement:?}");
            }
        }
    }

    /// At the `f64` nearest each multiple of a quarter turn the sine and cosine are 0 and ±1
    /// exactly, and at its two neighbours `sin_cos`'s (ADR-0044 item 5); a pattern's copies
    /// of 4, 8 and 12 take quarter turns at those angles.
    #[test]
    fn a_quarter_turn_is_exact_at_the_nearest_f64() {
        let bits = |(s, c): (f64, f64)| [s.to_bits(), c.to_bits()];
        let exact = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)];
        let neighbour = (11.0 * FRAC_PI_2).next_up().to_bits();
        assert_eq!(neighbour, 17.278_759_594_743_864_f64.to_bits(), "k · (π/2)'s neighbour");
        for (k, angle) in quarters() {
            let want = exact.get(k.rem_euclid(4) as usize).copied().unwrap_or_default();
            assert_eq!(bits(sin_cos(angle)), bits(want), "{k}: {angle}");
            for off in [angle.next_up(), angle.next_down()] {
                assert_eq!(bits(sin_cos(off)), bits(off.sin_cos()), "{k}: {off}");
            }
        }
        for count in [4_u32, 8, 12] {
            for quarter in 0..4 {
                let angle = copy_angle(0.0, quarter * count / 4, count);
                let want = exact.get(quarter as usize).copied().unwrap_or_default();
                assert_eq!(bits(sin_cos(angle)), bits(want), "{quarter} of {count}");
            }
        }
    }
}
