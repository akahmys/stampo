//! The spike's window into stampino (spikes/named-faces/REPORT.md): copied into a copy of the
//! tree as `crates/stampino/src/probe.rs`, with `pub mod probe;` added to its `lib.rs`. Never
//! in the repository's crates. It shows the face deciding the field at a point, named as a
//! Hermite group is (hermite.rs, `cross`), and surface nets' edges in the order
//! `surface_nets` makes its quads (mesh.rs).

use brodo::accessor::ValueAccessor;
use brodo::tree::Coord;
use stampino_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::point::{Decided, Pointwise};
use crate::settings::Settings;
use crate::{Sdf, Sheets};

/// A graph's field at any point.
pub struct Probe<'g>(Pointwise<'g>);

/// The field of `root`, with no TPMS sheet and no shell kept.
///
/// # Errors
///
/// Those of `Pointwise::new`.
pub fn probe<'g>(
    graph: &'g Graph,
    root: NodeId,
    settings: &Settings,
) -> Result<Probe<'g>, EvalError> {
    Ok(Probe(Pointwise::new(graph, root, settings, Sheets::new())?))
}

impl Probe<'_> {
    /// The field at `p`, unclamped.
    ///
    /// # Errors
    ///
    /// Those of the shapes' fields.
    pub fn phi(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        self.0.phi(p)
    }

    /// The face deciding the field at `p`: its shape's place among the steps, the face's
    /// number, and its name as Hermite data names its group.
    ///
    /// # Errors
    ///
    /// Those of the shapes' fields; `NoNormal` where a shape names no face.
    pub fn face(&self, p: [f64; 3]) -> Result<(usize, usize, String), EvalError> {
        let (_, decider) = self.0.decided(p)?;
        match decider.by {
            Decided::Shape(field, placement) => {
                let none = EvalError::NoNormal { node: decider.node, at: [0; 3], axis: 0 };
                let (kind, face) = field.face(placement.invert(p))?.ok_or(none)?;
                let name = format!("{}{kind}{}:{}", decider.path, decider.node, face.name);
                Ok((decider.place, face.ordinal, name))
            }
            Decided::Fillet | Decided::Inner(..) => {
                Ok((decider.place, 0, format!("{}{}", decider.path, decider.node)))
            }
        }
    }
}

/// Each edge from voxel `v` along `axis` where the SDF changes sign, in the order
/// `surface_nets` makes its quads, two triangles each.
///
/// # Errors
///
/// brodo's errors from reading the grid.
pub fn edges(sdf: &Sdf) -> Result<Vec<(Coord, usize)>, EvalError> {
    let t = sdf.grid.topology();
    let mut values = ValueAccessor::new(t, sdf.grid.field())?;
    let mut out = Vec::new();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            for axis in 0..3 {
                let mut w = v;
                if let Some(c) = w.get_mut(axis) {
                    *c += 1;
                }
                let (a, b) = (values.get(v), values.get(w));
                if (a < 0.0) != (b < 0.0) {
                    out.push((v, axis));
                }
            }
        }
    }
    Ok(out)
}
