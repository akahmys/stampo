//! An SDF's zero set as a closed triangle mesh, by surface nets (ARCHITECTURE.md §5.1).
//!
//! The cells are those between eight voxel centres. A cell where φ changes sign has one
//! vertex, the mean of the points where φ, interpolated linearly, crosses zero on its
//! edges. An edge between two voxel centres where φ changes sign makes a quad of the four
//! cells around it, two triangles, counter-clockwise seen from outside (φ ≥ 0).
//!
//! Only cells and edges whose lowest corner lies in a leaf are looked at: a tile lies at
//! least the band deep, a cell's corners are at most √3 voxels apart, and φ changes no
//! faster than the distance, so φ keeps its sign over any cell a tile or the background
//! touches.

use std::collections::BTreeMap;

use brodo::accessor::ValueAccessor;
use brodo::grid::Grid;
use brodo::tree::Coord;

use crate::Sdf;
use crate::error::EvalError;

/// A triangle mesh: vertices in world coordinates, and triangles as three indices into
/// them, counter-clockwise seen from outside.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    /// The vertices.
    pub vertices: Vec<[f64; 3]>,
    /// The triangles.
    pub triangles: Vec<[u32; 3]>,
}

/// The unit steps along x, y and z.
const AXES: [Coord; 3] = [[1, 0, 0], [0, 1, 0], [0, 0, 1]];

/// A cell's twelve edges, as pairs of its corners numbered x + 2y + 4z.
const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

/// The zero set of `sdf` as a closed triangle mesh, in its metadata's world coordinates.
///
/// # Errors
///
/// brodo's errors from reading the grid; [`EvalError::MeshTooLarge`] if the vertices
/// outgrow `u32` indices or a cell lies past brodo's coordinates.
pub fn surface_nets(sdf: &Sdf) -> Result<Mesh, EvalError> {
    grid_mesh(&sdf.grid, &sdf.meta.transform)
}

/// The zero set of `grid` as [`surface_nets`] makes it, `transform` taking voxel indices to
/// world coordinates as `GridMeta::transform` does: for a grid that is no [`Sdf`].
pub(crate) fn grid_mesh(grid: &Grid<f32>, transform: &Transform) -> Result<Mesh, EvalError> {
    Ok(nets(grid, transform, false)?.0)
}

/// A quad's edge: its lower voxel, its axis, and whether that voxel is inside.
pub(crate) type QuadEdge = (Coord, usize, bool);

/// The rows of an affine map from voxel indices to world coordinates, as
/// `GridMeta::transform`.
pub(crate) type Transform = [[f64; 4]; 3];

/// The mesh of `grid` as [`surface_nets`] makes it, and if `keep` is asked, the edge each
/// quad is made from, in the order of the quads, a list for each leaf in leaf order.
pub(crate) fn nets(
    grid: &Grid<f32>,
    transform: &Transform,
    keep: bool,
) -> Result<(Mesh, Vec<Vec<QuadEdge>>), EvalError> {
    let t = grid.topology();
    let values = ValueAccessor::new(t, grid.field())?;
    let (cells, mesh, edges) = (BTreeMap::new(), Mesh::default(), Vec::new());
    let mut nets = Nets { transform, values, cells, mesh, edges, keep };
    let mut leaves = Vec::new();
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            for axis in 0..3 {
                nets.edge(v, axis)?;
            }
        }
        if keep {
            leaves.push(std::mem::take(&mut nets.edges));
        }
    }
    Ok((nets.mesh, leaves))
}

/// The mesh as it is built, the vertex of each cell already met, and the quads' edges if
/// they are kept.
struct Nets<'a> {
    transform: &'a Transform,
    values: ValueAccessor<'a, f32>,
    cells: BTreeMap<Coord, u32>,
    mesh: Mesh,
    edges: Vec<QuadEdge>,
    keep: bool,
}

impl Nets<'_> {
    fn value(&mut self, v: Coord) -> Result<f64, EvalError> {
        Ok(f64::from(self.values.get(v)))
    }

    /// The quad of the edge from voxel `v` along `axis`, if φ changes sign on it.
    fn edge(&mut self, v: Coord, axis: usize) -> Result<(), EvalError> {
        let (a, b) = (self.value(v)?, self.value(step(v, AXES[axis])?)?);
        if (a < 0.0) == (b < 0.0) {
            return Ok(());
        }
        // The cells around the edge, in the order that faces +axis.
        let (p, q) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut quad = [0; 4];
        for (k, (dp, dq)) in [(-1, -1), (0, -1), (0, 0), (-1, 0)].into_iter().enumerate() {
            let mut offset = [0; 3];
            offset[p] = dp;
            offset[q] = dq;
            quad[k] = self.vertex(step(v, offset)?)?;
        }
        if b < 0.0 {
            // Inside at the far end: the outside lies towards −axis.
            quad.reverse();
        }
        let [q0, q1, q2, q3] = quad;
        self.mesh.triangles.push([q0, q1, q2]);
        self.mesh.triangles.push([q0, q2, q3]);
        if self.keep {
            self.edges.push((v, axis, a < 0.0));
        }
        Ok(())
    }

    /// The vertex of the cell whose lowest corner is voxel `cell`, made when first met.
    fn vertex(&mut self, cell: Coord) -> Result<u32, EvalError> {
        if let Some(index) = self.cells.get(&cell) {
            return Ok(*index);
        }
        let mut values = [0.0; 8];
        for (k, value) in values.iter_mut().enumerate() {
            *value = self.value(step(cell, corner(k).map(|c| i32::from(c > 0.0)))?)?;
        }
        let (mut sum, mut crossings) = ([0.0; 3], 0_u32);
        for (i, j) in EDGES {
            let (a, b) = (values[i], values[j]);
            if (a < 0.0) == (b < 0.0) {
                continue;
            }
            let t = a / (a - b);
            let (ci, cj) = (corner(i), corner(j));
            for ((s, u), w) in sum.iter_mut().zip(ci).zip(cj) {
                *s += u + t * (w - u);
            }
            crossings += 1;
        }
        let n = f64::from(crossings.max(1));
        let index: [f64; 3] = [0, 1, 2].map(|k| f64::from(cell[k]) + sum[k] / n);
        let next = u32::try_from(self.mesh.vertices.len()).map_err(|_| EvalError::MeshTooLarge)?;
        self.mesh.vertices.push(world(self.transform, index));
        self.cells.insert(cell, next);
        Ok(next)
    }
}

/// Corner `k` of a cell, numbered x + 2y + 4z, as offsets 0 or 1.
fn corner(k: usize) -> [f64; 3] {
    [k & 1, k >> 1 & 1, k >> 2 & 1].map(|bit| if bit == 0 { 0.0 } else { 1.0 })
}

/// Voxel `v` moved by `offset`, if brodo's coordinates hold it.
pub(crate) fn step(v: Coord, offset: Coord) -> Result<Coord, EvalError> {
    let mut out = v;
    for (c, d) in out.iter_mut().zip(offset) {
        *c = c.checked_add(d).ok_or(EvalError::MeshTooLarge)?;
    }
    Ok(out)
}

/// A point in voxel indices, voxel `i`'s sample at `i`, in world coordinates: the image of
/// the point moved by ½ under the grid's transform, which takes a voxel's corner (brodo's
/// SDF convention).
pub(crate) fn world(transform: &Transform, index: [f64; 3]) -> [f64; 3] {
    let [x, y, z] = index.map(|i| i + 0.5);
    transform.map(|[a, b, c, t]| a * x + b * y + c * z + t)
}
