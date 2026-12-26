//! A solid's surface from its Hermite data by pentola's Dual Contouring (ADR-0060), the
//! facets read off it and Euclidean redistancing by it (ARCHITECTURE.md §5.1, ADR-0045).
//!
//! Each dual cell `[c, c + 1]³` has one vertex, solving the 3×3 quadratic error function of
//! its crossings' planes about their mass point (Ju et al. 2002). A vertex meeting its planes
//! is kept up to half a voxel past its cell, so that a rotated sharp corner stays accurate;
//! any other is clamped to its cell.

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use brodo::hermite::Hermite;
use brodo::meta::GridMeta;
use brodo::tree::Axis;
use pentola::contour::{Options, dual_contour_with};

use super::layers::{LEAF_EDGE, prune, sampled};
use super::mesh::{Mesh, world};
use super::nearest::Nearest;
use super::vector::{cross, length, sub};
use super::{Lattice, OpError};

/// A crossing's place, in voxel coordinates, and its unit normal.
type Sample = ([f64; 3], [f64; 3]);

/// `grid` redistanced via its Hermite-QEF surface built from `hermite` (ARCHITECTURE.md
/// §5.1, ADR-0045): every leaf voxel's value the distance to that surface, signed by
/// `grid`'s φ and clamped to the band, and a leaf holding no voxel within the band made a
/// tile or left to the background.
///
/// Error is bounded by the voxel spacing `h`: `f32` rounding on resolved axis-aligned flat
/// edges, O(h²) on smooth curved surfaces, and O(h) on rotated sub-cell corners and features
/// thinner than `h`.
///
/// # Errors
///
/// [`OpError::MeshTooLarge`] if the QEF mesh overflows `u32` vertex indices or `i32` cell
/// coordinates, and brodo's grid errors.
pub(crate) fn redistanced(
    original: &Grid<f32>,
    hermite: &Hermite,
    lattice: &Lattice,
) -> Result<Grid<f32>, OpError> {
    let h = lattice.voxel_size();
    let band = lattice.band_width();
    let transform = lattice.voxel_to_world();
    let reach = band + h;
    let mesh = dc_mesh(hermite, h)?;
    let nearest = Nearest::new(mesh, LEAF_EDGE as f64 * h);
    let mut grid = original.clone();
    grid.par_update_leaves(|t, n, out| -> Result<(), OpError> {
        let mut at = ValueAccessor::new(original.topology(), original.field())?;
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let before = f64::from(at.get(v));
            let unsigned = nearest.distance(world(&transform, v.map(f64::from)), reach);
            let d = if before < 0.0 { -unsigned } else { unsigned };
            *value = sampled(d, band)?;
        }
        Ok(())
    })?;
    prune(&mut grid, band)?;
    Ok(grid)
}

/// A closed, sharp-feature-preserving Dual Contouring (QEF) triangle mesh from `hermite` at
/// voxel spacing `h`, by pentola's with its repair (ARCHITECTURE.md §5.1, ADR-0049): each
/// quad split on the diagonal whose triangles' normals agree better, and each vertex of a
/// triangle with no area, or of two that cross, moved toward its cell's mass point.
///
/// # Errors
///
/// Those of [`contour`].
pub(crate) fn repaired_mesh(hermite: &Hermite, h: f64) -> Result<Mesh, OpError> {
    contour(hermite, h, true)
}

/// The Dual Contouring mesh of `hermite` at voxel spacing `h` that distances and areas are
/// taken from (ADR-0045), without the repair, which would move vertices off their crossings'
/// planes: two triangles to a crossing, together, in Hermite data's order.
///
/// # Errors
///
/// Those of [`contour`].
pub(crate) fn dc_mesh(hermite: &Hermite, h: f64) -> Result<Mesh, OpError> {
    contour(hermite, h, false)
}

/// pentola's Dual Contouring mesh of `hermite` at voxel spacing `h`, voxel `i`'s corner at
/// i·h, repaired or not.
///
/// # Errors
///
/// [`OpError::MeshTooLarge`] if the mesh outgrows `u32` indices; [`OpError::Meta`] for an `h`
/// not positive and finite, which no settings give; brodo's errors from reading Hermite data.
fn contour(hermite: &Hermite, h: f64, repair: bool) -> Result<Mesh, OpError> {
    // pentola reads the transform alone; the unit goes to its mesh, and is dropped here.
    let meta = GridMeta::new("surface", [h; 3], "mm")?;
    let mesh = dual_contour_with(hermite, &meta, &Options::new().with_repair(repair))?;
    Ok(Mesh { vertices: mesh.vertices, triangles: mesh.triangles })
}

/// A piece of a solid's surface whose slope is measured (ADR-0056): a Hermite crossing's
/// place and normal, and the area of its quad in the Dual Contouring mesh the surface area
/// sums (`qef::dc_mesh`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facet {
    /// Where the surface crosses a voxel edge, in world coordinates.
    pub point: [f64; 3],
    /// The surface's outward unit normal there, the field's gradient, as Hermite data holds it.
    pub normal: [f64; 3],
    /// The area of the crossing's quad, its two triangles'.
    pub area: f64,
}

/// Each Hermite crossing of `hermite` as a [`Facet`] at voxel spacing `h`, in Hermite data's
/// order (ADR-0056): the areas are [`dc_mesh`]'s triangles, two to a crossing.
///
/// # Errors
///
/// Those of [`facets_and_mesh`].
pub(crate) fn facets(hermite: &Hermite, h: f64) -> Result<Vec<Facet>, OpError> {
    Ok(facets_and_mesh(hermite, h)?.0)
}

/// [`facets`] and the [`dc_mesh`] they are read off: facet `k`'s quad is the mesh's triangles
/// `2k` and `2k + 1` (ADR-0057), an order pentola does not promise, held by a test here.
///
/// # Errors
///
/// Those of [`dc_mesh`].
pub(crate) fn facets_and_mesh(hermite: &Hermite, h: f64) -> Result<(Vec<Facet>, Mesh), OpError> {
    let mesh = dc_mesh(hermite, h)?;
    let corner = |i: u32| mesh.vertices.get(i as usize).copied().ok_or(OpError::MeshTooLarge);
    let area = |&[a, b, c]: &[u32; 3]| -> Result<f64, OpError> {
        let (a, b, c) = (corner(a)?, corner(b)?, corner(c)?);
        Ok(0.5 * length(cross(sub(b, a), sub(c, a))))
    };
    let mut out = Vec::with_capacity(hermite.crossings().len());
    let (quads, _) = mesh.triangles.as_chunks::<2>();
    for ([one, other], (pos, normal)) in quads.iter().zip(crossings(hermite)?) {
        let area = area(one)? + area(other)?;
        out.push(Facet { point: pos.map(|x| x * h), normal, area });
    }
    Ok((out, mesh))
}

/// Each crossing of `hermite`, by leaf, axis and voxel.
///
/// # Errors
///
/// brodo's from reading Hermite data.
fn crossings(hermite: &Hermite) -> Result<Vec<Sample>, OpError> {
    let t = hermite.topology();
    let mut out = Vec::with_capacity(hermite.crossings().len());
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = hermite.crossings().get(n, a, i) {
                    let mut pos = v.map(f64::from);
                    pos[axis] += f64::from(c.fraction);
                    out.push((pos, c.normal.map(f64::from)));
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::error::Error;

    use stampo_param::{Extrusion, Graph, Node};

    use super::facets_and_mesh;
    use crate::{Settings, Unit, evaluate};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// The cell `p`, in voxel coordinates, lies in.
    #[expect(clippy::cast_possible_truncation, reason = "a cell of a small box")]
    fn cell(p: [f64; 3]) -> [i32; 3] {
        p.map(|c| c.floor() as i32)
    }

    /// Each facet's two triangles, by their number, join the vertices of the four cells
    /// around its crossed edge, on a box whose faces and edges lie off the lattice, so that
    /// each vertex lies inside its own cell: pentola does not promise the triangles' order.
    #[test]
    fn a_facet_s_quad_is_its_crossing_s_four_cells() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let square = vec![[-1.13, -0.87], [1.31, -0.87], [1.31, 0.93], [-1.13, 0.93]];
        let root = graph.add(Node::Extrusion(Extrusion::new(square, -0.61, 1.17)))?;
        let h = 0.25;
        let sdf = evaluate(&graph, root, &Settings::new(h, 3)?.with_hermite(64)?)?;
        let hermite = sdf.hermite.as_ref().ok_or("no Hermite data")?;
        let (facets, mesh) = facets_and_mesh(hermite, h)?;
        assert_eq!(facets.len(), hermite.crossings().len(), "a facet to a crossing");
        assert_eq!(mesh.triangles.len(), 2 * facets.len(), "two triangles to a facet");
        let mut faces = BTreeSet::new();
        for (k, facet) in facets.iter().enumerate() {
            let axis = (0..3).find(|&a| facet.normal[a].abs() > 0.5).ok_or("no axis")?;
            faces.insert((axis, facet.normal[axis] > 0.0));
            let at = facet.point.map(|x| x / h);
            let mut around = BTreeSet::new();
            for (p, q) in [(-1.0, -1.0), (0.0, -1.0), (0.0, 0.0), (-1.0, 0.0)] {
                let mut middle = at.map(|c| c.round() + 0.5);
                middle[axis] = at[axis];
                middle[(axis + 1) % 3] += p;
                middle[(axis + 2) % 3] += q;
                around.insert(cell(middle));
            }
            let mine: BTreeSet<[i32; 3]> = mesh.triangles[2 * k..2 * k + 2]
                .iter()
                .flatten()
                .map(|&i| cell(mesh.vertices[i as usize].map(|x| x / h)))
                .collect();
            assert_eq!(mine, around, "facet {k} at {at:?}: its triangles' cells");
        }
        assert_eq!(faces.len(), 6, "the box's faces crossed: {faces:?}");
        Ok(())
    }
}
