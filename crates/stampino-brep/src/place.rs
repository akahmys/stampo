//! A solid placed by a transform's general part (ARCHITECTURE.md §6, ADR-0017, ADR-0030):
//! its scale taken into the lengths it is built with, before it comes here; its orthogonal
//! part split into a mirror in the plane z = 0, where it reverses, and a turn, applied by
//! arris's `mirror` and `transform`; its translation in millimetres. Each moves the body
//! whole, its k-th face made from the body's k-th alone, so that names carry over by place.

use arris::Control;
use arris::math::nalgebra::{Matrix3, Rotation3, UnitQuaternion};
use arris::math::{Isometry, Point3, Reflection, Vec3};
use arris::ops::{mirror, transform};
use arris::topo::{Body, Model};
use stampino::Affine;
use stampino_param::NodeId;

use crate::error::BrepError;
use crate::kernel;

/// `body`, built at its general part's scale, placed by the rest of `g`, its translation
/// multiplied by `scale`, the unit's factor.
///
/// # Errors
///
/// arris's refusal of the mirror or the turn, [`BrepError::Kernel`] naming `node`.
pub(crate) fn placed(
    m: &mut Model,
    node: NodeId,
    body: Body,
    g: &Affine,
    scale: f64,
) -> Result<Body, BrepError> {
    let (q, [tx, ty, tz]) = g.parts();
    let [[q00, q01, q02], [q10, q11, q12], [q20, q21, q22]] = q;
    let det = q00 * (q11 * q22 - q12 * q21) - q01 * (q10 * q22 - q12 * q20)
        + q02 * (q10 * q21 - q11 * q20);
    let (body, [[a0, a1, a2], [b0, b1, b2], [c0, c1, c2]]) = if det < 0.0 {
        let plane = Reflection::plane_through(Point3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 1.0))
            .map_err(|e| kernel::refused(node, e))?;
        let (body, _) =
            mirror(m, body, &plane, &Control::NONE).map_err(|e| kernel::refused(node, e))?;
        // Q = R · D, D the mirror in z = 0: R = Q · D, Q's third column negated.
        (body, q.map(|[x, y, z]| [x, y, -z]))
    } else {
        (body, q)
    };
    let r = Matrix3::new(a0, a1, a2, b0, b1, b2, c0, c1, c2);
    let turn = UnitQuaternion::from_rotation_matrix(&Rotation3::from_matrix_unchecked(r));
    let motion = Isometry::new(turn, Vec3::new(tx * scale, ty * scale, tz * scale));
    let (body, _) =
        transform(m, body, &motion, &Control::NONE).map_err(|e| kernel::refused(node, e))?;
    Ok(body)
}
