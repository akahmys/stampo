//! Errors of the grid operations (ADR-0053): what they raise themselves, and brodo's.

use brodo::error::{FieldError, GridError, TreeError};
use brodo::tree::{Coord, TileLevel};
use pentola::error::AnalysisError;

/// A failure of an operation on grids, meshes or Hermite data. Each variant has its like in
/// the crate's public error, which takes it variant for variant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum OpError {
    /// A grid holds a tile larger than a leaf, which Booleans do not take.
    #[error("a tile at level {level:?} at {origin:?}: Booleans take leaf-sized tiles only")]
    UnsupportedTile {
        /// The tile's level.
        level: TileLevel,
        /// The tile's origin.
        origin: Coord,
    },
    /// An offset would add more leaf-sized regions than allowed, or reach past brodo's
    /// coordinates.
    #[error("an offset adds {regions} regions, past the {most} allowed")]
    OffsetOverBudget {
        /// The regions counted, at least.
        regions: u64,
        /// The most allowed.
        most: u64,
    },
    /// A solid to be measured that holds no volume.
    #[error("the solid holds no volume")]
    NoVolume,
    /// A grid's value at a voxel is not finite.
    #[error("a field's value at a voxel is not finite")]
    NotFinite,
    /// A grid and its sources' grid no longer match leaf for leaf, or one operand keeps
    /// sources and the other not.
    #[error("an SDF's grid and its sources' grid no longer match")]
    SourcesApart,
    /// A mesh outgrows `u32` indices, or reaches past brodo's coordinates.
    #[error("the mesh outgrows its u32 indices or brodo's coordinates")]
    MeshTooLarge,
    /// brodo refused an edit of the grid.
    #[error(transparent)]
    Grid(#[from] GridError),
    /// brodo refused an access to the field.
    #[error(transparent)]
    Field(#[from] FieldError),
    /// brodo refused an access to the topology.
    #[error(transparent)]
    Tree(#[from] TreeError),
    /// brodo refused a topology analysis.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
}
