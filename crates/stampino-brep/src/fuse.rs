//! A B-rep's solids fused into one by arris (ARCHITECTURE.md §6), each face keeping the name
//! of the face it is a piece of, as a difference's do.

use std::collections::BTreeMap;

use arris::Control;
use arris::ops::fuse_many;

use crate::error::BrepError;
use crate::{Brep, kernel};

/// The most faces a B-rep is fused with: two scrolls of a 148-gon, one inside the other, 300
/// faces, were fused in 592 s and 24 MB, of a 96-gon, 196, in 234 s, as long as their cut,
/// the time near the square of the faces; M1's impeller, its hub and 7 blades, 299 faces, in
/// 20.0 s, and 28 blades, 1181, in 463 s (the dev profile, a quiet machine, 2026-11-02).
pub(crate) const MAX_FUSE: usize = 300;

/// `brep`'s solids fused into one, each face named after the face it is a piece of; a B-rep
/// of one solid as it is.
///
/// # Errors
///
/// [`BrepError::TooManyToFuse`] past [`MAX_FUSE`] faces, counted before any is fused, and
/// arris's refusal of the fusion, [`BrepError::Kernel`], each naming the B-rep's root.
pub(crate) fn fused(brep: &Brep) -> Result<Brep, BrepError> {
    let node = brep.root;
    if brep.bodies.len() < 2 {
        return Ok(brep.clone());
    }
    if brep.faces.len() > MAX_FUSE {
        return Err(BrepError::TooManyToFuse { node, limit: MAX_FUSE });
    }
    let mut m = brep.model.clone();
    let mut names = BTreeMap::new();
    let mut written = brep.faces.iter();
    for body in &brep.bodies {
        for face in kernel::ids(node, &m, *body)? {
            let name = written.next().ok_or_else(|| kernel::refused(node, "a face unnamed"))?;
            names.insert(face, name.clone());
        }
    }
    let (body, provenance) =
        fuse_many(&mut m, &brep.bodies, &Control::NONE).map_err(|e| kernel::refused(node, e))?;
    let faces = kernel::names_after(&names, &provenance, &kernel::ids(node, &m, body)?)
        .ok_or_else(|| kernel::refused(node, "a face of the fusion from no solid"))?;
    Ok(Brep { name: brep.name.clone(), root: node, model: m, bodies: vec![body], faces })
}
