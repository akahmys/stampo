//! A solid's mass properties from its SDF (ARCHITECTURE.md §5.1, ADR-0047): its volume, its
//! centroid and its inertia tensor about the centroid, at unit density.
//!
//! Each voxel counts the share clamp(½ − φ/h, 0, 1) of its cube, the share a plane at φ from
//! its centre leaves inside; a tile inside counts whole. The moments are summed in voxel
//! coordinates about the first region's origin, in the grid's order, then carried to the
//! world by the SDF's transform.
//!
//! # The error, by the voxel
//!
//! Measured on closed forms (`spikes/q22-mass`, 2026-11-29), the error falls as h², h the
//! voxel, and is set by the solid's sharp edges and its curvature:
//!
//! - **volume**: about 0.27·h² for each unit of length of a sharp edge, and 0.07·h²·A/R for
//!   curved faces of area A and radius of curvature R. A box 1 × 0.8 × 0.6 at h = 0.02 errs
//!   by 2·10⁻³ of its volume; a plate of side L and thickness t by about 2·h²/(t·L).
//! - **inertia**: about two and a half times the volume's relative error.
//! - **centroid**: far below the volume's, under a tenth of it on those forms.
//!
//! So shapes without walls thinner than about eight voxels lie within 0.5 % of their volume
//! at a voxel of 1/50 of their largest dimension, and 1 % of their inertia; M1's impeller at
//! h = 1 mm, about 1/80 of its size, within 0.26 % against arris's integral over its B-rep
//! (`spikes/q22c-m1-reference`). [`estimated`] gives an estimate of the error from the same
//! solid at 2h and moved by half a voxel; a wall thinner than 2h is lost alike at each, and
//! the estimate can then fall under the error.

use crate::error::EvalError;
use crate::qef::dc_mesh;
use crate::{Sdf, Settings, evaluate};
use stampino_param::{Graph, Node, NodeId, Transform};

/// A matrix of three rows.
pub type Matrix3 = [[f64; 3]; 3];

/// A solid's mass properties at unit density: multiply the volume and the inertia by the
/// density for its mass and its inertia.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MassProperties {
    /// The volume, in the SDF's unit cubed.
    pub volume: f64,
    /// The centre of mass, in world coordinates.
    pub centroid: [f64; 3],
    /// The inertia tensor about the centroid, ∫ (|r|² I − r rᵀ) dV: the moments of inertia
    /// on its diagonal, the products negated off it.
    pub inertia: Matrix3,
}

/// [`MassProperties`] at the settings' voxel, and an estimate of each one's error, as
/// [`estimated`] takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimated {
    /// The properties at the settings' voxel.
    pub properties: MassProperties,
    /// The volume's, in the unit cubed.
    pub volume: f64,
    /// The centroid's, a distance in the unit.
    pub centroid: f64,
    /// The inertia tensor's, in the Frobenius norm.
    pub inertia: f64,
}

/// Moments in voxel coordinates: the weight, its first moment and its second about `origin`.
struct Sums {
    origin: [f64; 3],
    weight: f64,
    first: [f64; 3],
    second: Matrix3,
}

impl Sums {
    /// Adds a cube of `edge` voxels centred at `centre`, weighted by `w`.
    fn add(&mut self, centre: [f64; 3], edge: f64, w: f64) {
        let volume = w * edge * edge * edge;
        let d = [0, 1, 2].map(|a| centre[a] - self.origin[a]);
        self.weight += volume;
        for i in 0..3 {
            self.first[i] += volume * d[i];
            for j in 0..3 {
                self.second[i][j] += volume * d[i] * d[j];
            }
            self.second[i][i] += volume * edge * edge / 12.0;
        }
    }
}

/// The voxel's share inside, a plane at `phi` from its centre: clamp(½ − φ/h, 0, 1).
fn share(phi: f64, h: f64) -> f64 {
    (0.5 - phi / h).clamp(0.0, 1.0)
}

/// The mass properties of the solid `sdf` holds, at unit density (ADR-0047).
///
/// Their error falls with the voxel as the module's documentation states; [`estimated`]
/// estimates it.
///
/// # Errors
///
/// [`EvalError::NoVolume`] if the grid holds nothing inside; brodo's errors from reading the
/// grid. The background, outside, counts nothing: evaluation sets it past the band.
pub fn mass_properties(sdf: &Sdf) -> Result<MassProperties, EvalError> {
    let field = sdf.grid.field();
    let a = sdf.meta.transform;
    let linear: Matrix3 = [0, 1, 2].map(|i| [a[i][0], a[i][1], a[i][2]]);
    let det = determinant(&linear);
    let h = det.abs().cbrt();
    let t = sdf.grid.topology();
    // About the first leaf's origin, so that the sums stay near the solid.
    let first = t.leaf_numbers().next().map(|n| t.leaf_origin(n)).transpose()?;
    let origin = first.unwrap_or([0; 3]).map(f64::from);
    let mut sums = Sums { origin, weight: 0.0, first: [0.0; 3], second: [[0.0; 3]; 3] };
    for n in t.leaf_numbers() {
        for (v, value) in t.leaf_voxels(n)?.zip(field.leaf(t, n)?) {
            let w = share(f64::from(*value), h);
            if w > 0.0 {
                sums.add(v.map(|i| f64::from(i) + 0.5), 1.0, w);
            }
        }
    }
    for n in t.tile_numbers() {
        let (level, o) = t.tile(n)?;
        let w = share(f64::from(field.tile(t, n)?), h);
        if w > 0.0 {
            let e = f64::from(level.edge());
            sums.add(o.map(|i| f64::from(i) + 0.5 * e), e, w);
        }
    }
    if sums.weight <= 0.0 {
        return Err(EvalError::NoVolume);
    }
    Ok(to_world(&sums, &a, &linear, det))
}

/// The surface area of the solid `sdf` holds, in the SDF's unit squared, from its
/// Hermite-derived QEF Dual Contouring mesh (ARCHITECTURE.md §5.1, ADR-0045, ADR-0047).
///
/// Measured on closed forms (`spikes/q22b-area`, 2026-11-30), the relative error at a voxel
/// of 1/50 of the largest dimension is within 1 % across all eight non-plate references
/// (worst 2.32·10⁻³ on a torus, O(h²) on smooth curved surfaces, 1.08·10⁻¹³ on an
/// axis-aligned box, 3.49·10⁻⁴ on a rotated box) and within 1 % on thin plates from t/h = 2
/// (4.29·10⁻⁴).
///
/// # Errors
///
/// [`EvalError::NoHermite`] if `sdf` was evaluated without [`Settings::with_hermite`],
/// [`EvalError::NoVolume`] if the QEF mesh has no triangles, [`EvalError::MeshTooLarge`] if
/// the mesh overflows `u32` vertex indices or `i32` cell coordinates, and brodo's errors from
/// reading the Hermite grid.
pub fn surface_area(sdf: &Sdf) -> Result<f64, EvalError> {
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::NoHermite)?;
    let h = voxel_volume(&sdf.meta.transform).cbrt();
    let mesh = dc_mesh(hermite, h)?;
    if mesh.triangles.is_empty() {
        return Err(EvalError::NoVolume);
    }
    let mut area = 0.0;
    for tri in &mesh.triangles {
        let [p, q, r] = tri.map(|i| mesh.vertices[i as usize]);
        let e1 = [q[0] - p[0], q[1] - p[1], q[2] - p[2]];
        let e2 = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    }
    Ok(area)
}

/// The moments in voxel coordinates carried to the world by x = A u + t.
fn to_world(sums: &Sums, a: &[[f64; 4]; 3], linear: &Matrix3, det: f64) -> MassProperties {
    let w = sums.weight;
    let mean = [0, 1, 2].map(|i| sums.first[i] / w);
    // About the centroid, in voxel coordinates.
    let mut c = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            c[i][j] = sums.second[i][j] - w * mean[i] * mean[j];
        }
    }
    let u = [0, 1, 2].map(|i| sums.origin[i] + mean[i]);
    let centroid = [0, 1, 2].map(|i| (0..3).map(|k| linear[i][k] * u[k]).sum::<f64>() + a[i][3]);
    let scale = det.abs();
    // A C Aᵀ |det A|, the covariance in the world.
    let mut world = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let mut s = 0.0;
            for k in 0..3 {
                for l in 0..3 {
                    s += linear[i][k] * c[k][l] * linear[j][l];
                }
            }
            world[i][j] = s * scale;
        }
    }
    let trace = world[0][0] + world[1][1] + world[2][2];
    let mut inertia = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            inertia[i][j] = if i == j { trace } else { 0.0 } - world[i][j];
        }
    }
    MassProperties { volume: w * scale, centroid, inertia }
}

fn determinant(m: &Matrix3) -> f64 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// The world-space volume of one voxel under an SDF's grid transform (`|det A|`).
pub(crate) fn voxel_volume(a: &[[f64; 4]; 3]) -> f64 {
    let linear: Matrix3 = [0, 1, 2].map(|i| [a[i][0], a[i][1], a[i][2]]);
    determinant(&linear).abs()
}

/// The factor on the larger of the two spreads [`estimated`] takes: the largest ratio of
/// error to that spread measured on closed forms, 3.5556, times one and a half, up to the
/// next half (`spikes/q22d-estimate`, 2026-11-29).
pub const ESTIMATE_FACTOR: f64 = 5.5;

/// |ΔV|, the distance between the centroids, `b`'s moved back by `shift`, and the Frobenius
/// norm of the inertia tensors' difference.
fn apart(a: &MassProperties, b: &MassProperties, shift: [f64; 3]) -> [f64; 3] {
    let centroid =
        (0..3).map(|i| (a.centroid[i] - (b.centroid[i] - shift[i])).powi(2)).sum::<f64>().sqrt();
    let inertia = (0..3)
        .flat_map(|i| (0..3).map(move |j| (i, j)))
        .map(|(i, j)| (a.inertia[i][j] - b.inertia[i][j]).powi(2))
        .sum::<f64>()
        .sqrt();
    [(a.volume - b.volume).abs(), centroid, inertia]
}

/// The mass properties of `root` evaluated at `settings`, and an estimate of their error
/// (ADR-0047): [`ESTIMATE_FACTOR`] times the larger of their spread from the same at twice
/// the voxel and from the solid moved by half a voxel along each axis.
///
/// The difference at twice the voxel alone fell under the error where faces lie along the
/// lattice, whose place sets the error and differs between h and 2h; moving the solid by
/// half a voxel shows that part (`spikes/q22d-estimate`). A wall thinner than twice the voxel
/// is lost alike at each, so that the estimate can fall under the error there.
///
/// # Errors
///
/// [`evaluate`]'s, at either voxel; [`mass_properties`]'s; the graph's refusal of the
/// transform moving the solid.
pub fn estimated(graph: &Graph, root: NodeId, settings: &Settings) -> Result<Estimated, EvalError> {
    let h = settings.voxel_size();
    let fine = mass_properties(&evaluate(graph, root, settings)?)?;
    let coarse_settings =
        Settings::new(2.0 * h, settings.band())?.with_max_regions(settings.max_regions())?;
    let coarse = mass_properties(&evaluate(graph, root, &coarse_settings)?)?;
    let shift = [0.5 * h; 3];
    let mut moved_graph = graph.clone();
    let moved = moved_graph.add(Node::Transform(Transform::new(root).moved(shift)))?;
    let moved = mass_properties(&evaluate(&moved_graph, moved, settings)?)?;
    let [a, b] = [apart(&fine, &coarse, [0.0; 3]), apart(&fine, &moved, shift)];
    let [volume, centroid, inertia] = [0, 1, 2].map(|q| ESTIMATE_FACTOR * a[q].max(b[q]));
    Ok(Estimated { properties: fine, volume, centroid, inertia })
}

#[cfg(test)]
mod tests {
    use super::Sums;

    /// A cube of edge e about its own centre holds ∫ x² dV = e⁵/12 on each axis and nothing
    /// off it, by integrating x² over [−e/2, e/2] times e² for the other two: a tile of eight
    /// voxels, 341.33…, against 0 if the cube's own part were left out.
    #[test]
    fn a_cube_s_second_moment_is_its_own() {
        let e = 8.0_f64;
        let mut sums =
            Sums { origin: [3.0, -2.0, 5.0], weight: 0.0, first: [0.0; 3], second: [[0.0; 3]; 3] };
        sums.add([3.0, -2.0, 5.0], e, 1.0);
        let want = e.powi(5) / 12.0;
        for i in 0..3 {
            for j in 0..3 {
                let w = if i == j { want } else { 0.0 };
                assert!(
                    (sums.second[i][j] - w).abs() <= 1e-12 * want,
                    "the second moment's ({i}, {j}): {}",
                    sums.second[i][j]
                );
            }
        }
        assert!((sums.weight - e.powi(3)).abs() <= 1e-12 * e.powi(3), "the volume {}", sums.weight);
    }
}
