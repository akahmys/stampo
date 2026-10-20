//! What the integration tests share: the reference distance to a cylinder, worked out
//! another way than the evaluator's, and where a voxel lies.

/// The signed distance to the cylinder of `radius` on the z axis from `z_min` to `z_max`,
/// by the nearest point of the rectangle [0, radius] × [z_min, z_max] in the (ρ, z)
/// half-plane, and inside by the nearest of its three faces: not the max / min form the
/// evaluator uses.
pub fn cylinder_distance(p: [f64; 3], radius: f64, z_min: f64, z_max: f64) -> f64 {
    let rho = p[0].hypot(p[1]);
    let z = p[2];
    if rho <= radius && (z_min..=z_max).contains(&z) {
        -(radius - rho).min(z - z_min).min(z_max - z)
    } else {
        let nearest = (rho.min(radius), z.clamp(z_min, z_max));
        (rho - nearest.0).hypot(z - nearest.1)
    }
}

/// The centre of voxel `v` at voxel size `h`: (v + ½)·h.
pub fn centre(v: [i32; 3], h: f64) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * h)
}
