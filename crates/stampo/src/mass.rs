//! A solid's mass properties from its SDF (ARCHITECTURE.md §5.1, ADR-0047): its volume, its
//! centroid and its inertia tensor about the centroid, at unit density, summed by
//! `pentola::mass` without Hermite data, and its surface's area, by the same with it
//! (ADR-0060).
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

use stampo_param::{Graph, Node, NodeId, Transform};

use crate::error::EvalError;
use crate::grid::OpError;
use crate::{Sdf, Settings, evaluate};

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

/// The mass properties of the solid `sdf` holds, at unit density (ADR-0047).
///
/// Their error falls with the voxel as the module's documentation states; [`estimated`]
/// estimates it.
///
/// # Errors
///
/// [`EvalError::NoVolume`] if the grid holds nothing inside; brodo's errors from reading the
/// grid; [`EvalError::SdfRefused`], [`EvalError::Meta`] and [`EvalError::NotFinite`] for an
/// `sdf` changed since it was evaluated, so that it is no SDF on one voxel size.
pub fn mass_properties(sdf: &Sdf) -> Result<MassProperties, EvalError> {
    let m = pentola::mass::mass_properties(&sdf.level_set()?, None).map_err(OpError::from)?;
    Ok(MassProperties { volume: m.volume, centroid: m.centroid, inertia: m.inertia })
}

/// The surface area of the solid `sdf` holds, in the SDF's unit squared, from its
/// Hermite-derived QEF Dual Contouring mesh (ARCHITECTURE.md §5.1, ADR-0045, ADR-0047), by
/// pentola's, unrepaired (ADR-0060).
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
/// [`EvalError::NoVolume`] if the Hermite data holds no crossing, so that the mesh has no
/// triangles, [`EvalError::MeshTooLarge`] if the mesh overflows `u32` vertex indices, brodo's
/// errors from reading the Hermite grid, and for an `sdf` changed since it was evaluated
/// those of [`mass_properties`].
pub fn surface_area(sdf: &Sdf) -> Result<f64, EvalError> {
    let hermite = sdf.hermite.as_ref().ok_or(EvalError::NoHermite)?;
    if hermite.crossings().is_empty() {
        return Err(EvalError::NoVolume);
    }
    let unrepaired = pentola::contour::Options::new().with_repair(false);
    Ok(pentola::mass::surface_area_with(&sdf.level_set()?, Some(hermite), &unrepaired)
        .map_err(OpError::from)?)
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
