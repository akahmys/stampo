//! A mesh whose triangles are named by the faces that made them (ADR-0038).
//!
//! Both triangles of a quad are named by the face deciding the crossing on the edge the
//! quad is made from, between two voxel centres, found as Hermite data finds a crossing
//! and named as its group is (R1).

use std::collections::BTreeMap;

use stampino_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::mesh::{Mesh, nets};
use crate::settings::Settings;
use crate::{Sdf, Sheets, hermite, layers, meta};

/// A mesh and the face naming each of its triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NamedMesh {
    mesh: Mesh,
    faces: Vec<u32>,
    names: Vec<String>,
}

impl NamedMesh {
    /// The mesh, as [`crate::surface_nets`] makes it.
    #[must_use]
    pub const fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// Each triangle's face, in the order of the triangles: an index into
    /// [`NamedMesh::names`].
    #[must_use]
    pub fn faces(&self) -> &[u32] {
        &self.faces
    }

    /// The faces' names, as Hermite data names its groups, in the order of the shapes'
    /// steps, then of their faces.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The mesh of face `k` alone: its triangles, in their order, and the vertices they
    /// use, in the order first used. None if `k` names no face.
    #[must_use]
    pub fn face(&self, k: u32) -> Option<Mesh> {
        self.names.get(usize::try_from(k).ok()?)?;
        let mut out = Mesh::default();
        let mut index = BTreeMap::new();
        for (triangle, _) in self.mesh.triangles.iter().zip(&self.faces).filter(|(_, f)| **f == k) {
            let mut corners = [0; 3];
            for (corner, i) in corners.iter_mut().zip(triangle) {
                *corner = match index.get(i) {
                    Some(j) => *j,
                    None => {
                        let j = u32::try_from(out.vertices.len()).ok()?;
                        out.vertices.push(*self.mesh.vertices.get(usize::try_from(*i).ok()?)?);
                        index.insert(*i, j);
                        j
                    }
                };
            }
            out.triangles.push(corners);
        }
        Some(out)
    }
}

/// Evaluates `root` as [`crate::evaluate`] does, and meshes and names its zero set.
///
/// # Errors
///
/// Those of [`crate::evaluate`] and [`crate::surface_nets`]; [`EvalError::NotConverged`]
/// past the bisection's steps, the settings' or [`Settings::DEFAULT_HERMITE_STEPS`];
/// [`EvalError::NoNormal`] where a shape names no face.
pub fn named_mesh(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
) -> Result<(Sdf, NamedMesh), EvalError> {
    let meta = meta(graph, root, settings)?;
    let mut sheets = Sheets::new();
    let grid = layers(graph, root, settings, false, Some(&mut sheets))?.0.sdf;
    let field = hermite::kept(graph, root, settings, sheets)?;
    let hermite = match settings.hermite_steps() {
        Some(_) => Some(field.make(&grid, settings)?),
        None => None,
    };
    let sdf = Sdf { grid, meta, hermite };
    let (mesh, edges) = nets(&sdf, true)?;
    let h = settings.voxel_size();
    let mut keys = Vec::with_capacity(edges.len());
    let mut found = BTreeMap::new();
    for (v, axis, inside) in edges {
        let (key, name) = field.face(settings.centre(v), (axis, h), inside, v)?;
        found.entry(key).or_insert(name);
        keys.push(key);
    }
    // Faces numbered from 0 in the order of the shapes' steps, then of their faces.
    let ids: BTreeMap<(usize, usize), u32> = found.keys().copied().zip(0..).collect();
    let mut faces = Vec::with_capacity(2 * keys.len());
    for key in keys {
        // Every quad's key is among those found, so this never fails.
        let missing = EvalError::NoNormal { node: root, at: [0; 3], axis: 0 };
        let id = ids.get(&key).copied().ok_or(missing)?;
        faces.extend([id, id]);
    }
    let names = found.into_values().collect();
    Ok((sdf, NamedMesh { mesh, faces, names }))
}

#[cfg(test)]
mod tests {
    //! R1 against the cylinder's faces worked out apart (TESTING.md T8): each quad's edge
    //! between voxel centres, its crossing by bisection on the closed form, and the face
    //! there by ARCHITECTURE.md §5.4's rule, the larger of the distances in the plane and
    //! along z, the side on a tie.

    use stampino_param::{Cylinder, Node};

    use super::*;
    use crate::unit::Unit;

    const R: f64 = 5.0;
    const Z: (f64, f64) = (0.0, 10.0);

    /// The cylinder's face at `p` and its field there, by the closed form.
    fn reference(p: [f64; 3]) -> (&'static str, f64) {
        let plane = p[0].hypot(p[1]) - R;
        let along = (Z.0 - p[2]).max(p[2] - Z.1);
        let face = if plane >= along {
            "side"
        } else if p[2] < 0.5 * (Z.0 + Z.1) {
            "bottom"
        } else {
            "top"
        };
        (face, plane.max(along))
    }

    /// The face at the crossing on the edge from `p` along `axis`, a voxel `h` long, by
    /// bisection on the closed form in `f64`.
    fn expected(p: [f64; 3], axis: usize, h: f64) -> &'static str {
        let at = |f: f64| {
            let mut m = p;
            if let Some(c) = m.get_mut(axis) {
                *c += f * h;
            }
            m
        };
        let inside = reference(at(0.0)).1 < 0.0;
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..80 {
            let mid = 0.5 * (lo + hi);
            if (reference(at(mid)).1 < 0.0) == inside {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        reference(at(0.5 * (lo + hi))).0
    }

    #[test]
    fn each_quad_is_named_by_its_edge_s_crossing() -> Result<(), Box<dyn std::error::Error>> {
        for h in [0.5, 0.25] {
            let mut graph = Graph::new();
            let root = graph.add(Node::Cylinder(Cylinder::new(R, Z.0, Z.1)))?;
            let settings = Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre)?;
            let (sdf, named) = named_mesh(&graph, root, &settings)?;
            let (_, edges) = nets(&sdf, true)?;
            assert_eq!(named.faces.len(), 2 * edges.len(), "h {h}: two triangles a quad");
            let mut faces = named.faces.iter();
            for (v, axis, _) in edges {
                let want = format!("cylinder{root}:{}", expected(settings.centre(v), axis, h));
                for _ in 0..2 {
                    let id = faces.next().ok_or("a triangle missing")?;
                    let name = named.names.get(usize::try_from(*id)?).ok_or("no name")?;
                    assert_eq!(*name, want, "h {h}: voxel {v:?} axis {axis}");
                }
            }
        }
        Ok(())
    }
}
