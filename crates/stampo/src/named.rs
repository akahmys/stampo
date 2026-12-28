//! Faces' names (ADR-0038): one scheme for Hermite data's groups, a mesh's triangles and a
//! B-rep's faces, a shape instance's path from the root, then its kind, its node and its
//! face, `{path}{kind}{node}:{face}` (ADR-0020).
//!
//! A mesh's triangles are named by R1: both triangles of a quad by the face deciding the
//! crossing on the edge the quad is made from, between two voxel centres, found as Hermite
//! data finds a crossing and named as its group is.

use std::collections::BTreeMap;

use brodo::field::LEAF_VOXELS;
use brodo::parallel::par_reduce;
use brodo::topology::LeafNumber;
use stampo_param::internal::Role;
use stampo_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::field::shape_field;
use crate::grid::mesh::{Mesh, nets};
use crate::instance::{Place, Placements};
use crate::reach::Walk;
use crate::settings::Settings;
use crate::transform::Placement;
use crate::walked::{self, Walked};
use crate::{Sdf, Sheets, finite_points, hermite, kept_meshes, meta, point, sdf_grid};

/// The name of face `face` of the shape `node` of `kind`, the instance at `path` from the
/// root: the one place a face's name is made.
pub(crate) fn face_name(path: &str, kind: &str, node: NodeId, face: &str) -> String {
    format!("{path}{kind}{node}:{face}")
}

/// The name of the face deciding the field of `root` at each of `points`, in world
/// coordinates, as Hermite data names a crossing's group there (ADR-0038); none where a
/// shape names no face, a revolution with no edge off the axis. Beyond the widened band,
/// where the field takes no step whose reach holds the point, the face is a union's first
/// part's, not the nearest shape's (ADR-0020, amended 2026-11-25).
///
/// # Errors
///
/// Those of [`crate::evaluate`] in walking the instances and making the shapes' fields, and
/// in evaluating the grid where a part valued from a mesh is reached, to keep each TPMS's
/// sheet and each shell's surface; [`EvalError::PointNotFinite`] for the first point with
/// a coordinate not finite, before anything is evaluated.
pub fn faces_at(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
    points: &[[f64; 3]],
) -> Result<Vec<Option<String>>, EvalError> {
    finite_points(points)?;
    let walked = Walked::new(graph, root, settings, None)?;
    let field = point::Pointwise::new(&walked, walked.root(), &kept_meshes(&walked)?, None)?;
    let mut walk = Walk::default();
    let name = |p: &[f64; 3]| -> Result<Option<String>, EvalError> {
        let (_, decider) = field.decided(&mut walk, *p)?;
        Ok(hermite::group(&decider, *p)?.map(|(_, name)| name))
    };
    points.iter().map(name).collect()
}

/// The names a graph's root gives its shapes' faces, as its Hermite data and its named
/// mesh give them: each shape instance's path, the first a walk from the root finds, by
/// the instance's node and its placement's value.
#[doc(hidden)]
#[derive(Debug, Clone)]
pub struct FaceNames<'g> {
    graph: &'g Graph,
    paths: BTreeMap<(NodeId, (u64, [u64; 13])), String>,
}

impl<'g> FaceNames<'g> {
    /// The faces' names of the shapes `root` reaches in `graph`.
    ///
    /// # Errors
    ///
    /// Those of [`crate::evaluate`] in walking the instances,
    /// [`EvalError::TooManyPlacements`] among them.
    pub fn new(graph: &'g Graph, root: NodeId) -> Result<Self, EvalError> {
        let mut placements = Placements::new();
        let root = (root, Place::ROOT);
        let parts = walked::instances(graph, root, &mut placements, u64::MAX)?;
        let found = point::paths(graph, &parts, root)?;
        let mut paths = BTreeMap::new();
        for ((id, place), path) in found {
            paths.insert((id, placements.placement(id, place)?.bits()), path);
        }
        Ok(Self { graph, paths })
    }

    /// The names of the faces of the shape `node` placed by `placement`, whichever table of
    /// placements it is from, by the faces' numbers (`ShapeField::face_name`); none if the root reaches
    /// no such instance, or if `node` is no shape (a TPMS's sheet and a shell's and a
    /// blend's surfaces are named by Hermite data and named meshes alone).
    ///
    /// # Errors
    ///
    /// Those of [`crate::evaluate`] in making the shape's field.
    pub fn names(
        &self,
        node: NodeId,
        placement: &Placement,
    ) -> Result<Option<Vec<String>>, EvalError> {
        let Some(path) = self.paths.get(&(node, placement.bits())) else {
            return Ok(None);
        };
        let Role::Shape(shape) = self.graph.get(node)?.role() else {
            return Ok(None);
        };
        let field = shape_field(self.graph, shape)?;
        let kind = field.kind();
        let faces = (0..).map_while(|k| field.face_name(k));
        Ok(Some(faces.map(|face| face_name(path, kind, node, &face)).collect()))
    }
}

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
    let walked = Walked::new(graph, root, settings, None)?;
    let grid = sdf_grid(&walked, Some(&mut sheets))?;
    let field = hermite::asked(&walked, &sheets)?;
    let hermite = match settings.hermite_steps() {
        Some(_) => Some(field.make(&grid, settings)?),
        None => None,
    };
    let sdf = Sdf { grid, meta, hermite };
    let (mesh, edges) = nets(&sdf.grid, &sdf.meta.transform, true)?;
    let h = settings.voxel_size();
    // Each leaf's edges named in parallel and joined in leaf order, so that the names and
    // the first error, the lowest leaf's, are those of a walk of the edges in turn.
    let each = |n: LeafNumber, _: &[f32; LEAF_VOXELS]| {
        let mut walk = Walk::default();
        let leaf = usize::try_from(n.get()).ok().and_then(|i| edges.get(i));
        let named: Result<Vec<_>, EvalError> = leaf
            .into_iter()
            .flatten()
            .map(|&(v, axis, inside)| {
                field.face(&mut walk, settings.centre(v), (axis, h), inside, v)
            })
            .collect();
        named.map(|named| vec![named])
    };
    let joined = |a: Result<Vec<_>, EvalError>, b: Result<Vec<_>, EvalError>| {
        let mut a = a?;
        a.extend(b?);
        Ok(a)
    };
    let leaves = par_reduce(sdf.grid.topology(), sdf.grid.field(), Ok(Vec::new()), each, joined)??;
    let mut keys = Vec::with_capacity(edges.iter().map(Vec::len).sum());
    let mut found = BTreeMap::new();
    for (key, name) in leaves.into_iter().flatten() {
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

    use stampo_param::{Cylinder, Node};

    use super::*;
    use stampo_param::Unit;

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
            let mut graph = Graph::new(Unit::Millimetre);
            let root = graph.add(Node::Cylinder(Cylinder::new(R, Z.0, Z.1)))?;
            let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
            let (sdf, named) = named_mesh(&graph, root, &settings)?;
            let (_, edges) = nets(&sdf.grid, &sdf.meta.transform, true)?;
            let edges: Vec<_> = edges.into_iter().flatten().collect();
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
