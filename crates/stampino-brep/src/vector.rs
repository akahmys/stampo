//! Vectors in space, as arrays of three numbers.

/// a − b.
pub(crate) fn sub([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ax - bx, ay - by, az - bz]
}

/// a · b.
pub(crate) fn dot([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> f64 {
    ax * bx + ay * by + az * bz
}

/// a × b.
pub(crate) fn cross([ax, ay, az]: [f64; 3], [bx, by, bz]: [f64; 3]) -> [f64; 3] {
    [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx]
}

/// c·x + d·y.
pub(crate) fn blend(c: f64, [xx, xy, xz]: [f64; 3], d: f64, [yx, yy, yz]: [f64; 3]) -> [f64; 3] {
    [c * xx + d * yx, c * xy + d * yy, c * xz + d * yz]
}

/// a made a unit; not finite for a zero vector.
pub(crate) fn unit(a: [f64; 3]) -> [f64; 3] {
    let length = dot(a, a).sqrt();
    a.map(|c| c / length)
}

/// p moved `by` along d.
pub(crate) fn along(p: [f64; 3], d: [f64; 3], by: f64) -> [f64; 3] {
    blend(1.0, p, by, d)
}

/// Whether each coordinate is finite.
pub(crate) fn finite(a: [f64; 3]) -> bool {
    a.iter().all(|c| c.is_finite())
}
