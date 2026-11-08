//! The source-node field (ARCHITECTURE.md §5.2): at each voxel of the SDF, the shape that
//! decides it, recorded as each union chooses between its operands.

use brodo::grid::Grid;
use brodo::tree::Coord;
use stampino_param::{Graph, NodeId};

use crate::error::EvalError;
use crate::layers::Sources;
use crate::settings::Settings;
use crate::transform::Affine;
use crate::{Instance, Placements, Sdf, hermite, layers, meta};

/// What decides the SDF at a voxel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Source {
    /// Nothing: the voxel lies beyond the band, its value clamped to the band's.
    Beyond,
    /// A shape: a node, turned about z by an angle in radians, as a pattern's copy is, and
    /// placed by its transforms, [`Sourced::placement_at`].
    Shape {
        /// The node.
        node: NodeId,
        /// Its turn about z, before its transforms'.
        angle: f64,
    },
}

/// An SDF with its sources.
#[derive(Debug, Clone)]
pub struct Sourced {
    /// The SDF and its metadata, as [`evaluate`](crate::evaluate) gives them.
    pub sdf: Sdf,
    /// At each voxel, the number of the shape in `table`, from 1; 0 beyond the band.
    sources: Grid<u32>,
    table: Vec<Instance>,
    placements: Placements,
}

impl Sourced {
    /// What decides the SDF at voxel `v`: nothing where its value is clamped to the band's,
    /// whether in a leaf or in the background, since no shape's surface is near.
    ///
    /// # Errors
    ///
    /// brodo's errors from reading the grid; [`EvalError::SourcesApart`] if the voxel names
    /// a shape the table does not hold, or none though its value is within the band.
    pub fn source_at(&self, v: Coord) -> Result<Source, EvalError> {
        if self.sdf.grid.value_at(v)? >= self.sdf.grid.field().background() {
            return Ok(Source::Beyond);
        }
        let k = self.sources.value_at(v)?.checked_sub(1).ok_or(EvalError::SourcesApart)?;
        let index = usize::try_from(k).map_err(|_| EvalError::SourcesApart)?;
        let (node, place) = *self.table.get(index).ok_or(EvalError::SourcesApart)?;
        Ok(Source::Shape { node, angle: place.angle() })
    }

    /// Where the shape deciding voxel `v` is placed, its turn about z included: the map
    /// p ↦ A · p + t as the rows of [A | t], A its scale times an orthogonal matrix; none
    /// where nothing decides it, as [`Sourced::source_at`] has it.
    ///
    /// # Errors
    ///
    /// Those of [`Sourced::source_at`].
    pub fn placement_at(&self, v: Coord) -> Result<Option<[[f64; 4]; 3]>, EvalError> {
        if self.sdf.grid.value_at(v)? >= self.sdf.grid.field().background() {
            return Ok(None);
        }
        let k = self.sources.value_at(v)?.checked_sub(1).ok_or(EvalError::SourcesApart)?;
        let index = usize::try_from(k).map_err(|_| EvalError::SourcesApart)?;
        let (node, place) = *self.table.get(index).ok_or(EvalError::SourcesApart)?;
        let general = self.placements.general(node, place.row)?.unwrap_or(Affine::IDENTITY);
        let whole = general.then(place.angle(), &Affine::IDENTITY);
        let ((q, t), s) = (whole.parts(), whole.scale());
        let mut rows = [[0.0; 4]; 3];
        for ((row, q_row), t_i) in rows.iter_mut().zip(q).zip(t) {
            for (entry, q_ij) in row.iter_mut().zip(q_row) {
                *entry = s * q_ij;
            }
            if let Some(last) = row.get_mut(3) {
                *last = t_i;
            }
        }
        Ok(Some(rows))
    }
}

/// Evaluates as [`evaluate`](crate::evaluate) does, keeping each voxel's source: where a
/// union's operands are equal, the earlier one's. The SDF is the same, bit for bit.
///
/// # Errors
///
/// Those of [`evaluate`](crate::evaluate), and [`EvalError::SourcesApart`] if the SDF's
/// grid and its sources' no longer match.
pub fn evaluate_with_sources(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
) -> Result<Sourced, EvalError> {
    let meta = meta(graph, root, settings)?;
    let mut sheets = crate::Sheets::new();
    let keep = settings.hermite_steps().is_some();
    let (layers, table, placements) =
        layers(graph, root, settings, true, keep.then_some(&mut sheets))?;
    let asked = hermite::asked(graph, root, settings, sheets)?;
    let Sources::On(sources) = layers.sources else {
        return Err(EvalError::SourcesApart);
    };
    let hermite = asked.map(|asked| asked.make(&layers.sdf, settings)).transpose()?;
    let sdf = Sdf { grid: layers.sdf, meta, hermite };
    Ok(Sourced { sdf, sources: *sources, table, placements })
}
