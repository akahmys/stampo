//! Placements: turns about the z axis, which circular patterns give their operands, and the
//! general part a transform gives, the placement G · Rz(α) (ARCHITECTURE.md §5.1,
//! ADR-0017).

use std::f64::consts::{FRAC_PI_2, TAU};

use stampino_param::{Graph, Tangents, Transform};

use crate::error::EvalError;
use crate::raster::Bounds;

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
pub(crate) struct Rotation {
    cos: f64,
    sin: f64,
}

impl Rotation {
    /// The turn by `angle`, in radians.
    pub(crate) fn about_z(angle: f64) -> Self {
        let (sin, cos) = sin_cos(angle);
        Self { cos, sin }
    }

    /// `p` turned.
    pub(crate) fn apply(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        [self.cos * x - self.sin * y, self.sin * x + self.cos * y, z]
    }

    /// `p` turned back: where the solid turned has the point the unturned one has at `p`.
    pub(crate) fn invert(self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        [self.cos * x + self.sin * y, -self.sin * x + self.cos * y, z]
    }

    /// The turn as a matrix, rows first.
    fn matrix(self) -> [[f64; 3]; 3] {
        [[self.cos, -self.sin, 0.0], [self.sin, self.cos, 0.0], [0.0, 0.0, 1.0]]
    }

    /// A box holding `bounds` turned: the box of its four corners in the xy plane, turned.
    pub(crate) fn bounds(self, bounds: &Bounds) -> Bounds {
        let ([x0, y0, z0], [x1, y1, z1]) = (bounds.lo, bounds.hi);
        let mut lo = [f64::INFINITY, f64::INFINITY, z0];
        let mut hi = [f64::NEG_INFINITY, f64::NEG_INFINITY, z1];
        for corner in [[x0, y0, z0], [x1, y0, z0], [x0, y1, z0], [x1, y1, z0]] {
            let [x, y, _] = self.apply(corner);
            lo = [lo[0].min(x), lo[1].min(y), z0];
            hi = [hi[0].max(x), hi[1].max(y), z1];
        }
        Bounds { lo, hi }
    }
}

/// A similarity, p ↦ s · Q · p + t, Q orthogonal and s positive: the general part G of a
/// placement, as transforms compose it. A B-rep's instances are placed by the same, bit for
/// bit (ADR-0017).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    q: [[f64; 3]; 3],
    t: [f64; 3],
    s: f64,
    /// The tangents of `q`, `t` and `s` by a parameter, zero without one (ADR-0055).
    dq: [[f64; 3]; 3],
    dt: [f64; 3],
    ds: f64,
}

/// `a`·`b`'s tangent, `da`·`b` + `a`·`db`.
fn product_tangent(
    (a, da): (&[[f64; 3]; 3], &[[f64; 3]; 3]),
    (b, db): (&[[f64; 3]; 3], &[[f64; 3]; 3]),
) -> [[f64; 3]; 3] {
    let (x, y) = (product(da, b), product(a, db));
    let mut out = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = x[i][j] + y[i][j];
        }
    }
    out
}

/// The tangents of an [`Affine`]'s q, t and s.
type Tangent = ([[f64; 3]; 3], [f64; 3], f64);

/// The tangents by the parameter `by` of transform `t`'s map's q, t and s, by the same
/// formula as [`Affine::of`] taken in dual numbers.
fn tangent_of(graph: &Graph, t: &Transform, by: &Tangents) -> Result<Tangent, EvalError> {
    use crate::Scalar;
    use crate::scalar::Sens;
    let n = |v: stampino_param::Value| -> Result<Sens, EvalError> {
        Ok(Sens { v: graph.number(v)?, d: by.of(v) })
    };
    let three = |[x, y, z]: [stampino_param::Value; 3]| -> Result<[Sens; 3], EvalError> {
        Ok([n(x)?, n(y)?, n(z)?])
    };
    let one = Sens::from_f64(1.0);
    let [ax, ay, az] = three(t.axis())?;
    let length = ax.hypotenuse(ay).hypotenuse(az);
    let [x, y, z] = [ax / length, ay / length, az / length];
    let angle = n(t.angle())?;
    let (s0, c0) = sin_cos(angle.v);
    let (sin, cos) = (Sens { v: s0, d: c0 * angle.d }, Sens { v: c0, d: -s0 * angle.d });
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
            let two = Sens::from_f64(-2.0);
            let mut mirror = m.map(|a| m.map(|b| two * a * b / nn));
            for (i, row) in mirror.iter_mut().enumerate() {
                row[i] = row[i] + one;
            }
            let mut out = [[Sens::zero(); 3]; 3];
            for i in 0..3 {
                for j in 0..3 {
                    for (l, row) in mirror.iter().enumerate() {
                        out[i][j] = out[i][j] + turn[i][l] * row[j];
                    }
                }
            }
            out
        }
        None => turn,
    };
    let translation = three(t.translation())?;
    Ok((q.map(|row| row.map(|e| e.d)), translation.map(|e| e.d), n(t.scale())?.d))
}

/// `a` · `b`, rows first, each entry summed in one order.
fn product(a: &[[f64; 3]; 3], b: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut c = [[0.0; 3]; 3];
    for (row, a_row) in c.iter_mut().zip(a) {
        for (j, entry) in row.iter_mut().enumerate() {
            *entry = a_row
                .iter()
                .zip(b)
                .map(|(x, b_row)| x * b_row.get(j).copied().unwrap_or(0.0))
                .sum();
        }
    }
    c
}

/// `m` · `v`.
fn times(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    m.map(|row| row.iter().zip(v).map(|(x, y)| x * y).sum())
}

/// `m`ᵀ · `v`.
fn times_transposed(m: &[[f64; 3]; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    let [r0, r1, r2] = m;
    [0, 1, 2].map(|j| {
        let at = |row: &[f64; 3]| row.get(j).copied().unwrap_or(0.0);
        at(r0) * x + at(r1) * y + at(r2) * z
    })
}

impl Affine {
    /// The identity.
    pub const IDENTITY: Self = Self {
        q: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
        s: 1.0,
        dq: [[0.0; 3]; 3],
        dt: [0.0; 3],
        ds: 0.0,
    };

    /// The bits of its tangents, a placement's key beside [`Affine::bits`].
    pub(crate) fn tangent_bits(&self) -> [u64; 13] {
        let mut out = [0; 13];
        let values = self.dq.iter().flatten().chain(&self.dt).chain([&self.ds]);
        for (slot, value) in out.iter_mut().zip(values) {
            *slot = value.to_bits();
        }
        out
    }

    /// Whether a parameter moves it: a tangent not zero.
    pub(crate) fn moves(&self) -> bool {
        self.dq.iter().flatten().chain(&self.dt).chain([&self.ds]).any(|d| *d != 0.0)
    }

    /// The move by `t`, its tangent by a parameter `dt`.
    pub(crate) const fn translation_with(t: [f64; 3], dt: [f64; 3]) -> Self {
        Self { t, dt, ..Self::IDENTITY }
    }

    /// `p` mapped back, a point fixed in the world, and its tangent by a parameter.
    pub(crate) fn invert_sens(&self, p: [f64; 3]) -> [crate::scalar::Sens; 3] {
        use crate::scalar::Sens;
        let local = self.invert(p);
        let r = [0, 1, 2].map(|i| p[i] - self.t[i]);
        // local = Qᵀ r / s: d local = (dQᵀ r − Qᵀ dt) / s − local · ds / s.
        let a = times_transposed(&self.dq, r);
        let b = times_transposed(&self.q, self.dt);
        [0, 1, 2]
            .map(|i| Sens { v: local[i], d: (a[i] - b[i]) / self.s - local[i] * self.ds / self.s })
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
        let three = |[x, y, z]: [stampino_param::Value; 3]| -> Result<[f64; 3], EvalError> {
            Ok([graph.number(x)?, graph.number(y)?, graph.number(z)?])
        };
        let [ax, ay, az] = three(t.axis())?;
        let length = ax.hypot(ay).hypot(az);
        let [x, y, z] = [ax / length, ay / length, az / length];
        let (sin, cos) = sin_cos(graph.number(t.angle())?);
        let k = 1.0 - cos;
        let turn = [
            [cos + x * x * k, x * y * k - z * sin, x * z * k + y * sin],
            [y * x * k + z * sin, cos + y * y * k, y * z * k - x * sin],
            [z * x * k - y * sin, z * y * k + x * sin, cos + z * z * k],
        ];
        let q = match t.mirror() {
            Some(normal) => {
                let n = three(normal)?;
                let nn: f64 = n.iter().map(|e| e * e).sum();
                let mut mirror = n.map(|a| n.map(|b| -2.0 * a * b / nn));
                for (i, row) in mirror.iter_mut().enumerate() {
                    if let Some(diagonal) = row.get_mut(i) {
                        *diagonal += 1.0;
                    }
                }
                product(&turn, &mirror)
            }
            None => turn,
        };
        let (dq, dt, ds) = match by {
            Some(by) => tangent_of(graph, t, by)?,
            None => ([[0.0; 3]; 3], [0.0; 3], 0.0),
        };
        Ok(Self { q, t: three(t.translation())?, s: graph.number(t.scale())?, dq, dt, ds })
    }

    /// The move by `t`.
    #[must_use]
    pub const fn translation(t: [f64; 3]) -> Self {
        Self { t, ..Self::IDENTITY }
    }

    /// `self` · Rz(`angle`) · `other`: `other` first, then the turn by `angle` about z.
    #[must_use]
    pub fn then(&self, angle: f64, other: &Self) -> Self {
        let rz = Rotation::about_z(angle).matrix();
        let turned = product(&self.q, &rz);
        let moved = times(&turned, other.t).map(|e| self.s * e);
        let t = [0, 1, 2]
            .map(|i| moved.get(i).copied().unwrap_or(0.0) + self.t.get(i).copied().unwrap_or(0.0));
        // The tangents, by the product rule, Rz fixed.
        let d_turned = product(&self.dq, &rz);
        let dq = product_tangent((&turned, &d_turned), (&other.q, &other.dq));
        let to = times(&turned, other.t);
        let (a, b) = (times(&d_turned, other.t), times(&turned, other.dt));
        let dt = [0, 1, 2].map(|i| self.ds * to[i] + self.s * (a[i] + b[i]) + self.dt[i]);
        let ds = self.ds * other.s + self.s * other.ds;
        Self { q: product(&turned, &other.q), t, s: self.s * other.s, dq, dt, ds }
    }

    /// Its bits, the key a table holds it by.
    #[must_use]
    pub fn bits(&self) -> [u64; 13] {
        let mut out = [0; 13];
        let values = self.q.iter().flatten().chain(&self.t).chain([&self.s]);
        for (slot, value) in out.iter_mut().zip(values) {
            *slot = value.to_bits();
        }
        out
    }

    /// The scale.
    #[must_use]
    pub const fn scale(&self) -> f64 {
        self.s
    }

    /// The orthogonal part, rows first, and the translation.
    #[must_use]
    pub const fn parts(&self) -> ([[f64; 3]; 3], [f64; 3]) {
        (self.q, self.t)
    }

    /// `p` mapped.
    pub(crate) fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let q = times(&self.q, p);
        [0, 1, 2].map(|i| {
            self.s * q.get(i).copied().unwrap_or(0.0) + self.t.get(i).copied().unwrap_or(0.0)
        })
    }

    /// `p` mapped back: Qᵀ · (p − t) / s.
    pub(crate) fn invert(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let [tx, ty, tz] = self.t;
        times_transposed(&self.q, [x - tx, y - ty, z - tz]).map(|e| e / self.s)
    }

    /// A box holding `bounds` mapped: the box of its eight corners mapped.
    fn bounds(&self, bounds: &Bounds) -> Bounds {
        let ([x0, y0, z0], [x1, y1, z1]) = (bounds.lo, bounds.hi);
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for corner in [
            [x0, y0, z0],
            [x1, y0, z0],
            [x0, y1, z0],
            [x1, y1, z0],
            [x0, y0, z1],
            [x1, y0, z1],
            [x0, y1, z1],
            [x1, y1, z1],
        ] {
            let p = self.apply(corner);
            for ((l, h), e) in lo.iter_mut().zip(hi.iter_mut()).zip(p) {
                *l = l.min(e);
                *h = h.max(e);
            }
        }
        Bounds { lo, hi }
    }
}

/// Where an instance is placed: G · Rz(α), G none where no transform is reached, so that
/// such an instance is turned as before, bit for bit (ADR-0017).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placement {
    rotation: Rotation,
    general: Option<Affine>,
}

impl Placement {
    /// The turn by `angle` alone.
    pub(crate) fn about_z(angle: f64) -> Self {
        Self { rotation: Rotation::about_z(angle), general: None }
    }

    /// The turn by `angle`, then `general`, none for the identity.
    pub(crate) fn new(angle: f64, general: Option<Affine>) -> Self {
        Self { rotation: Rotation::about_z(angle), general }
    }

    /// The scale its distances are multiplied by: φ′(p) = s · φ(G⁻¹p).
    pub(crate) fn scale(self) -> f64 {
        self.general.map_or(1.0, |g| g.s)
    }

    /// Whether a parameter moves it: a tangent of its general part not zero.
    pub(crate) fn moves(self) -> bool {
        self.general.is_some_and(|g| g.moves())
    }

    /// `p` mapped back, and its tangent by a parameter; the turn about z, a pattern's whole
    /// count's, is fixed.
    pub(crate) fn invert_sens(self, p: [f64; 3]) -> [crate::scalar::Sens; 3] {
        use crate::scalar::Sens;
        let back = self.general.map_or_else(|| p.map(|v| Sens { v, d: 0.0 }), |g| g.invert_sens(p));
        let v = self.rotation.invert(back.map(|e| e.v));
        let d = self.rotation.invert(back.map(|e| e.d));
        [0, 1, 2].map(|i| Sens { v: v[i], d: d[i] })
    }

    /// The scale, and its tangent by a parameter.
    pub(crate) fn scale_sens(self) -> crate::scalar::Sens {
        let (v, d) = self.general.map_or((1.0, 0.0), |g| (g.s, g.ds));
        crate::scalar::Sens { v, d }
    }

    /// `p` mapped back: where the solid placed has the point the unplaced one has at `p`.
    pub(crate) fn invert(self, p: [f64; 3]) -> [f64; 3] {
        let p = self.general.map_or(p, |g| g.invert(p));
        self.rotation.invert(p)
    }

    /// A direction turned as the solid is, scale left out: a gradient's or a normal's.
    pub(crate) fn direction(self, v: [f64; 3]) -> [f64; 3] {
        let v = self.rotation.apply(v);
        self.general.map_or(v, |g| times(&g.q, v))
    }

    /// A direction turned back, `direction`'s transpose: a probe's in the unplaced shape,
    /// along which a gradient there has the slope its turn has along the probe placed.
    pub(crate) fn back(self, v: [f64; 3]) -> [f64; 3] {
        let v = self.general.map_or(v, |g| times_transposed(&g.q, v));
        self.rotation.invert(v)
    }

    /// A box holding `bounds`, the shape's box grown by `band`, placed: turned as before
    /// where there is no general part; else the shape's box, the band taken off, placed,
    /// and grown by the band again, so that a scale under one keeps it.
    pub(crate) fn bounds(self, bounds: &Bounds, band: f64) -> Bounds {
        let Some(g) = self.general else {
            return self.rotation.bounds(bounds);
        };
        let shape = Bounds { lo: bounds.lo.map(|e| e + band), hi: bounds.hi.map(|e| e - band) };
        let placed = g.bounds(&self.rotation.bounds(&shape));
        Bounds { lo: placed.lo.map(|e| e - band), hi: placed.hi.map(|e| e + band) }
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::FRAC_PI_2;

    use super::{copy_angle, sin_cos};

    /// k · π/2's nearest `f64`, for k from −8 to 12: k · (π/2)'s rounding, but at k = 11 its
    /// neighbour above, 17.278759594743864 (π to 60 digits in exact rationals, 2026-11-28).
    fn quarters() -> impl Iterator<Item = (i32, f64)> {
        (-8..=12)
            .map(|k| (k, if k == 11 { 17.278_759_594_743_864 } else { f64::from(k) * FRAC_PI_2 }))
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
