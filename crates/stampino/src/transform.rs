//! Turns about the z axis, which circular patterns give their operands (ARCHITECTURE.md
//! §5.1, ADR-0017).

use std::f64::consts::TAU;

use crate::raster::Bounds;

/// The angle of copy `k` of `count` under a pattern, for a node already turned by `angle`:
/// turns about one axis add. A B-rep's copies take the same angles, bit for bit.
#[must_use]
pub fn copy_angle(angle: f64, k: u32, count: u32) -> f64 {
    angle + TAU * f64::from(k) / f64::from(count)
}

/// A turn about the z axis by an angle, anticlockwise seen from +z.
#[derive(Clone, Copy)]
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
