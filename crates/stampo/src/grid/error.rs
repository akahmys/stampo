//! Errors of the grid operations (ADR-0053): what they raise themselves, and brodo's.

use brodo::error::{FieldError, GridError, MetaError, TreeError};
use pentola::error::{AnalysisError, SdfError};

/// A failure of an operation on grids, meshes or Hermite data. Each variant has its like in
/// the crate's public error, which takes it variant for variant.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum OpError {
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
    /// brodo refused a grid's metadata.
    #[error(transparent)]
    Meta(#[from] MetaError),
    /// pentola refused a topology analysis.
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    /// pentola refused an SDF or an operation on it, in its words.
    #[error("pentola refused the SDF: {0}")]
    SdfRefused(String),
}

impl From<SdfError> for OpError {
    fn from(error: SdfError) -> Self {
        match error {
            SdfError::Empty => Self::NoVolume,
            SdfError::Values => Self::NotFinite,
            SdfError::MeshTooLarge => Self::MeshTooLarge,
            SdfError::OverBudget { regions, most } => Self::OffsetOverBudget { regions, most },
            SdfError::Analysis(e) => Self::Analysis(e),
            SdfError::Meta(e) => Self::Meta(e),
            SdfError::Grid(e) => Self::Grid(e),
            SdfError::Field(e) => Self::Field(e),
            SdfError::Tree(e) => Self::Tree(e),
            SdfError::NotSdf
            | SdfError::Transform
            | SdfError::Band
            | SdfError::Apart
            | SdfError::UnsupportedTile(_)
            | SdfError::BadOption(_)
            | SdfError::NarrowBand
            | SdfError::Rebuilt
            | SdfError::Hermite
            | SdfError::Mesh(_)
            | _ => Self::SdfRefused(error.to_string()),
        }
    }
}
