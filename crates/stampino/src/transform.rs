//! Placements: turns about the z axis, which circular patterns give their operands, and the
//! general part a transform gives, the placement G · Rz(α) (ARCHITECTURE.md §5.1,
//! ADR-0017).

use std::f64::consts::TAU;

use stampino_param::{Graph, Transform};

use crate::error::EvalError;
use crate::raster::Bounds;

/// The angle of copy `k` of `count` under a pattern, for a node already turned by `angle`:
/// turns about one axis add. A B-rep's copies take the same angles, bit for bit.
#[must_use]
pub fn copy_angle(angle: f64, k: u32, count: u32) -> f64 {
    angle + TAU * f64::from(k) / f64::from(count)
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
        let (sin, cos) = angle.sin_cos();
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
    pub const IDENTITY: Self =
        Self { q: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3], s: 1.0 };

    /// The transform `t`'s map, its values read from `graph`: p ↦ t + R · M · (s · p), M the
    /// mirror, I − 2nnᵀ/(n · n), and R the turn by Rodrigues' formula about the unit axis.
    ///
    /// # Errors
    ///
    /// The graph's error reading a value.
    pub fn of(graph: &Graph, t: &Transform) -> Result<Self, EvalError> {
        let three = |[x, y, z]: [stampino_param::Value; 3]| -> Result<[f64; 3], EvalError> {
            Ok([graph.number(x)?, graph.number(y)?, graph.number(z)?])
        };
        let [ax, ay, az] = three(t.axis())?;
        let length = ax.hypot(ay).hypot(az);
        let [x, y, z] = [ax / length, ay / length, az / length];
        let (sin, cos) = graph.number(t.angle())?.sin_cos();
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
        Ok(Self { q, t: three(t.translation())?, s: graph.number(t.scale())? })
    }

    /// The move by `t`.
    #[must_use]
    pub const fn translation(t: [f64; 3]) -> Self {
        Self { t, ..Self::IDENTITY }
    }

    /// `self` · Rz(`angle`) · `other`: `other` first, then the turn by `angle` about z.
    #[must_use]
    pub fn then(&self, angle: f64, other: &Self) -> Self {
        let turned = product(&self.q, &Rotation::about_z(angle).matrix());
        let moved = times(&turned, other.t).map(|e| self.s * e);
        let t = [0, 1, 2]
            .map(|i| moved.get(i).copied().unwrap_or(0.0) + self.t.get(i).copied().unwrap_or(0.0));
        Self { q: product(&turned, &other.q), t, s: self.s * other.s }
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
