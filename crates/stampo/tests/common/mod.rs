//! What the integration tests share, each the same in every test that takes it: reference
//! distances worked out another way than the evaluator's, where a voxel lies, and small
//! helpers.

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

/// Settings of voxels `h` wide and the default band.
///
/// # Errors
///
/// The settings' refusal of `h`.
pub fn settings(h: f64) -> Result<stampo::Settings, Box<dyn std::error::Error + Send + Sync>> {
    Ok(stampo::Settings::new(h, stampo::Settings::DEFAULT_BAND)?)
}

/// The centre of voxel `v` at voxel size `h`: (v + ½)·h.
pub fn centre(v: [i32; 3], h: f64) -> [f64; 3] {
    v.map(|i| (f64::from(i) + 0.5) * h)
}

/// A thickness field's values at the inside voxels a wall's normal crosses between its
/// faces, the wall's middle at `point` and its faces `half` either side along `normal`, the
/// part moved by `moved`: each voxel the one whose centre lies nearest the point.
///
/// # Errors
///
/// The grid's refusal of a voxel.
pub fn across(
    field: &stampo::brodo::grid::Grid<f32>,
    point: [f64; 3],
    normal: [f64; 3],
    half: f64,
    h: f64,
    moved: [f64; 3],
) -> Result<Vec<f64>, Box<dyn std::error::Error + Send + Sync>> {
    #[expect(clippy::cast_possible_truncation, reason = "a few dozen steps across a wall")]
    let steps = (2.0 * half / (h / 8.0)).ceil() as i32;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for i in 0..=steps {
        let s = -half + 2.0 * half * f64::from(i) / f64::from(steps);
        let x = [0, 1, 2].map(|a| ((point[a] + s * normal[a] + moved[a]) / h - 0.5).round());
        #[expect(clippy::cast_possible_truncation, reason = "voxel indices of a small part")]
        let v = x.map(|c| c as i32);
        let value = f64::from(field.value_at(v)?);
        if seen.insert(v) && value > 0.0 {
            out.push(value);
        }
    }
    Ok(out)
}

/// A hash written as lowercase hexadecimal.
pub fn hex(hash: [u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// A count as a float.
pub fn float(count: usize) -> f64 {
    f64::from(u32::try_from(count).unwrap_or(u32::MAX))
}

/// The gradient of `f` at `p` by central differences of step `step`, for a reference.
pub fn gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3], step: f64) -> [f64; 3] {
    [0, 1, 2].map(|a| {
        let (mut ahead, mut behind) = (p, p);
        ahead[a] += step;
        behind[a] -= step;
        (f(ahead) - f(behind)) / (2.0 * step)
    })
}

/// The signed distance in the plane from `p` to the closed polygon `vertices`, negative
/// inside: its nearest edge's distance, the inside by the crossings of a ray along +x.
pub fn polygon(p: [f64; 2], vertices: &[[f64; 2]]) -> f64 {
    let (mut nearest, mut inside) = (f64::INFINITY, false);
    for (k, a) in vertices.iter().enumerate() {
        let b = vertices[(k + 1) % vertices.len()];
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        nearest = nearest.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * e[0] {
            inside = !inside;
        }
    }
    if inside { -nearest } else { nearest }
}

/// The signed distance of a plane distance `d` extruded from `z0` to `z1`, at height `z`.
pub fn extruded(d: f64, z: f64, (z0, z1): (f64, f64)) -> f64 {
    let q = [d, (z - 0.5 * (z0 + z1)).abs() - 0.5 * (z1 - z0)];
    q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0)
}

/// The angle between two vectors, in radians, by the arccosine of their dot product.
pub fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let length = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (dot / (length(a) * length(b))).clamp(-1.0, 1.0).acos()
}

/// The gradient of a closed-form reference `f`, where steps of 10⁻⁷ and 10⁻⁵ agree within
/// 10⁻⁶ rad: where it is smooth, away from its edges' and ends' kinks.
pub fn smooth_gradient(f: &dyn Fn([f64; 3]) -> f64, p: [f64; 3]) -> Option<[f64; 3]> {
    let fine = gradient(f, p, 1e-7);
    (angle(fine, gradient(f, p, 1e-5)) < 1e-6).then_some(fine)
}

/// A distance as the grid holds it: clamped to the band `band` either way and rounded to
/// `f32`.
#[expect(clippy::cast_possible_truncation, reason = "the SDF stores f32")]
pub fn clamped(band: f64, d: f64) -> f32 {
    d.clamp(-band, band) as f32
}

/// A solid's closed-form mass properties and area, and its size for the centroid's error.
pub struct Want {
    /// Its volume.
    pub volume: f64,
    /// Its centroid.
    pub centroid: [f64; 3],
    /// Its inertia tensor about its centroid.
    pub inertia: stampo::mass::Matrix3,
    /// Its surface area.
    pub area: f64,
    /// The length the centroid's error is taken relative to.
    pub size: f64,
}

/// The diagonal matrix of `d`.
pub fn diag(d: [f64; 3]) -> stampo::mass::Matrix3 {
    [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]
}

/// Asserts mass properties and area within M5's relative tolerances of `want`: volume and
/// centroid 0.5 %, inertia and area 1 %.
pub fn assert_mass(label: &str, got: &stampo::MassProperties, got_area: f64, want: &Want) {
    let dv = (got.volume - want.volume).abs() / want.volume;
    let dc = (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt()
        / want.size;
    let di = (0..3)
        .flat_map(|i| (0..3).map(move |j| (got.inertia[i][j] - want.inertia[i][j]).powi(2)))
        .sum::<f64>()
        .sqrt()
        / want.inertia.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let da = (got_area - want.area).abs() / want.area;
    assert!(dv <= 0.005, "{label}: volume rel err {dv:e}");
    assert!(dc <= 0.005, "{label}: centroid rel err {dc:e}");
    assert!(di <= 0.01, "{label}: inertia rel err {di:e}");
    assert!(da <= 0.01, "{label}: area rel err {da:e}");
}
