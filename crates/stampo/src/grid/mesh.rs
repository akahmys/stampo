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
use brodo::parallel::par_reduce;
use brodo::topology::LeafNumber;
use brodo::tree::Coord;

use super::OpError;
use super::layers::{LEAF_EDGE, LEAF_VOXELS};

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

/// The zero set of `grid` as a closed triangle mesh, `transform` taking voxel indices to
/// world coordinates as `GridMeta::transform` does.
///
/// # Errors
///
/// brodo's errors from reading the grid; [`OpError::MeshTooLarge`] if the vertices
/// outgrow `u32` indices or a cell lies past brodo's coordinates.
pub(crate) fn grid_mesh(grid: &Grid<f32>, transform: &Transform) -> Result<Mesh, OpError> {
    Ok(nets(grid, transform, false)?.0)
}

/// A quad's edge: its lower voxel, its axis, and whether that voxel is inside.
pub(crate) type QuadEdge = (Coord, usize, bool);

/// The rows of an affine map from voxel indices to world coordinates, as
/// `GridMeta::transform`.
pub(crate) type Transform = [[f64; 4]; 3];

/// The mesh of `grid` as [`grid_mesh`] makes it, and if `keep` is asked, the edge each
/// quad is made from, in the order of the quads, a list for each leaf in leaf order.
///
/// Each leaf's quads and their cells' vertices are made in parallel, then joined in leaf
/// order, so that the vertices are numbered as a walk of the leaves in turn first meets them,
/// and the first error is the lowest leaf's.
pub(crate) fn nets(
    grid: &Grid<f32>,
    transform: &Transform,
    keep: bool,
) -> Result<(Mesh, Vec<Vec<QuadEdge>>), OpError> {
    let t = grid.topology();
    let each = |n: LeafNumber, _: &[f32; LEAF_VOXELS]| {
        Part::of_leaf(grid, transform, n, keep).map(|part| vec![part])
    };
    let joined = |a: Result<Vec<Part>, OpError>, b: Result<Vec<Part>, OpError>| {
        let mut a = a?;
        a.extend(b?);
        Ok(a)
    };
    let parts = par_reduce(t, grid.field(), Ok(Vec::new()), each, joined)??;
    let (mut mesh, mut shared) = (Mesh::default(), BTreeMap::new());
    mesh.vertices.reserve(parts.iter().map(|p| p.vertices.len()).sum());
    mesh.triangles.reserve(parts.iter().map(|p| 2 * p.quads.len()).sum());
    let mut leaves = Vec::new();
    for part in parts {
        part.join(&mut mesh, &mut shared)?;
        if keep {
            leaves.push(part.edges);
        }
    }
    Ok((mesh, leaves))
}

/// The cells a leaf's edges have around them, along an axis: from one below its lowest voxel
/// to its highest, a leaf's edge and one.
const CELLS: usize = 9;

/// A leaf's quads, by the numbers of their cells' vertices in the leaf's own list, each cell
/// listed when first met, and if they are kept, the edge each quad
/// is made from.
struct Part {
    vertices: Vec<(Coord, [f64; 3])>,
    quads: Vec<[u16; 4]>,
    edges: Vec<QuadEdge>,
}

impl Part {
    /// The part of leaf `n` of `grid`.
    fn of_leaf(
        grid: &Grid<f32>,
        transform: &Transform,
        n: LeafNumber,
        keep: bool,
    ) -> Result<Self, OpError> {
        let t = grid.topology();
        let values = ValueAccessor::new(t, grid.field())?;
        let part = Self { vertices: Vec::new(), quads: Vec::new(), edges: Vec::new() };
        let met = [None; CELLS * CELLS * CELLS];
        let mut nets = Nets { transform, values, origin: t.leaf_origin(n)?, met, keep, part };
        for v in t.leaf_voxels(n)? {
            for axis in 0..3 {
                nets.edge(v, axis)?;
            }
        }
        Ok(nets.part)
    }

    /// Adds the part to `mesh`, `shared` holding the vertices of the cells met by more than
    /// one leaf: those with a corner past the leaf their lowest corner lies in.
    fn join(&self, mesh: &mut Mesh, shared: &mut BTreeMap<Coord, u32>) -> Result<(), OpError> {
        let mut numbers = Vec::with_capacity(self.vertices.len());
        for (cell, vertex) in &self.vertices {
            let next = u32::try_from(mesh.vertices.len()).map_err(|_| OpError::MeshTooLarge)?;
            let alone = cell.iter().all(|c| i64::from(*c).rem_euclid(LEAF_EDGE) != LEAF_EDGE - 1);
            let number = if alone { next } else { *shared.entry(*cell).or_insert(next) };
            if number == next {
                mesh.vertices.push(*vertex);
            }
            numbers.push(number);
        }
        for quad in &self.quads {
            let [q0, q1, q2, q3] = quad.map(|k| numbers[usize::from(k)]);
            mesh.triangles.push([q0, q1, q2]);
            mesh.triangles.push([q0, q2, q3]);
        }
        Ok(())
    }
}

/// A leaf's part as it is made, and the place in its list of each cell already met, by the
/// cell's steps from one below the leaf's lowest voxel.
struct Nets<'a> {
    transform: &'a Transform,
    values: ValueAccessor<'a, f32>,
    origin: Coord,
    met: [Option<u16>; CELLS * CELLS * CELLS],
    keep: bool,
    part: Part,
}

impl Nets<'_> {
    fn value(&mut self, v: Coord) -> Result<f64, OpError> {
        Ok(f64::from(self.values.get(v)))
    }

    /// The quad of the edge from voxel `v` along `axis`, if φ changes sign on it.
    fn edge(&mut self, v: Coord, axis: usize) -> Result<(), OpError> {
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
        self.part.quads.push(quad);
        if self.keep {
            self.part.edges.push((v, axis, a < 0.0));
        }
        Ok(())
    }

    /// The place in the part's list of the vertex of the cell whose lowest corner is voxel
    /// `cell`, made when first met.
    fn vertex(&mut self, cell: Coord) -> Result<u16, OpError> {
        let place = cell.iter().zip(self.origin).try_fold(0, |place, (c, o)| {
            let along = i64::from(*c) - i64::from(o) + 1;
            usize::try_from(along).map(|a| place * CELLS + a).map_err(|_| OpError::MeshTooLarge)
        })?;
        if let Some(k) = self.met[place] {
            return Ok(k);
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
        let next = u16::try_from(self.part.vertices.len()).map_err(|_| OpError::MeshTooLarge)?;
        self.part.vertices.push((cell, world(self.transform, index)));
        self.met[place] = Some(next);
        Ok(next)
    }
}

/// Corner `k` of a cell, numbered x + 2y + 4z, as offsets 0 or 1.
fn corner(k: usize) -> [f64; 3] {
    [k & 1, k >> 1 & 1, k >> 2 & 1].map(|bit| if bit == 0 { 0.0 } else { 1.0 })
}

/// Voxel `v` moved by `offset`, if brodo's coordinates hold it.
pub(crate) fn step(v: Coord, offset: Coord) -> Result<Coord, OpError> {
    let mut out = v;
    for (c, d) in out.iter_mut().zip(offset) {
        *c = c.checked_add(d).ok_or(OpError::MeshTooLarge)?;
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
