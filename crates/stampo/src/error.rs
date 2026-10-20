//! Errors in evaluating a shape graph.

use brodo::error::{FieldError, TreeError};
use brodo::grid::GridError;
use stampo_param::{GraphError, NodeId, Requirement};

/// A failure to evaluate a shape graph.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EvalError {
    /// A setting is not what evaluation requires.
    #[error("setting `{setting}` must be {requirement}")]
    InvalidSetting {
        /// The setting's name.
        setting: &'static str,
        /// What the setting must be.
        requirement: Requirement,
    },
    /// The band's half-width, `band` voxels of the voxel size, is not a finite `f32`.
    #[error("the band's half-width is not a finite f32")]
    BandNotFinite,
    /// The graph refused a lookup.
    #[error(transparent)]
    Graph(#[from] GraphError),
    /// A node's band reaches beyond the voxel coordinates brodo holds (`i32`).
    #[error("node {node}: its band reaches beyond brodo's voxel coordinates")]
    OutOfRange {
        /// The node.
        node: NodeId,
    },
    /// brodo refused an edit of the grid.
    #[error(transparent)]
    Grid(#[from] GridError),
    /// brodo refused an access to the field.
    #[error(transparent)]
    Field(#[from] FieldError),
    /// brodo refused an access to the topology.
    #[error(transparent)]
    Tree(#[from] TreeError),
}
