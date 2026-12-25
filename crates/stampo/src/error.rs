//! Errors in evaluating a shape graph.

use brodo::error::{FieldError, GridError, HermiteError, MetaError, Rule, TreeError};
use brodo::tree::{Axis, Coord, TileLevel};
use pentola::error::AnalysisError;
use stampo_param::{GraphError, Kind, NodeId, Requirement};

use crate::grid::OpError;

/// A failure to evaluate a shape graph.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EvalError {
    /// A sensitivity's parameter reaches a part it is not carried through (ADR-0055): a
    /// shell's wall, an offset's, an opening's or a closing's surface, a TPMS's sheet, a
    /// blend's or a chamfer's redistanced operand, a path on a meridional map, or a foot
    /// whose condition's derivative by its parameter is zero.
    #[error("node {node}: no sensitivity through a {kind}")]
    NotDifferentiable {
        /// The node.
        node: NodeId,
        /// The kind of part.
        kind: &'static str,
    },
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
    /// A grid holds a tile larger than a leaf, which Booleans do not take. No input reaches
    /// it: Booleans join only the grids evaluation makes, whose every tile is added at a
    /// leaf's level (`layers.rs`'s `apply`), so it is a defect's guard (ADR-0043).
    #[error("a tile at level {level:?} at {origin:?}: Booleans take leaf-sized tiles only")]
    UnsupportedTile {
        /// The tile's level.
        level: TileLevel,
        /// The tile's origin.
        origin: Coord,
    },
    /// The shapes would consider more leaf-sized regions than the settings allow; found
    /// before anything is allocated.
    #[error("node {node}: {regions} regions, past the settings' {most}")]
    OverBudget {
        /// The node whose regions passed the budget.
        node: NodeId,
        /// The regions counted up to it.
        regions: u64,
        /// The most the settings allow.
        most: u64,
    },
    /// The joins of the shapes' grids would go over more leaf-sized regions than the
    /// settings allow, each join over the regions of its operands; found before anything
    /// is allocated (ADR-0024).
    #[error("node {node}: its joins go over {regions} regions, past the settings' {most}")]
    JoinsOverBudget {
        /// The node whose joins passed the budget.
        node: NodeId,
        /// The regions joined over, counted up to it.
        regions: u64,
        /// The most the settings allow.
        most: u64,
    },
    /// The transforms reached place their operands in more ways than are held, found as the
    /// instances are walked, before anything is evaluated (ADR-0017).
    #[error("node {node}: past {most} placements by transforms")]
    TooManyPlacements {
        /// The transform whose placement passed the most.
        node: NodeId,
        /// The most placements held.
        most: u32,
    },
    /// An instance's path from the root, which names its faces, past
    /// [`crate::MAX_PATH`] bytes (ADR-0043): found as the instances are walked, before any
    /// name is made.
    #[error("node {node}: its path from the root past {most} bytes")]
    PathTooLong {
        /// The node whose path passed the most.
        node: NodeId,
        /// The most bytes a path holds.
        most: usize,
    },
    /// A lattice placed by a transform or a pattern's copy, which is not evaluated
    /// (ADR-0059).
    #[error("node {node}: a lattice placed by a transform or a pattern")]
    PlacedLattice {
        /// The lattice.
        node: NodeId,
    },
    /// A point asked of a field through a lattice, for Hermite data, a face's name or a
    /// sensitivity, which no unit has measured (ADR-0059).
    #[error("node {node}: no point of a field through a lattice")]
    LatticePoint {
        /// The lattice.
        node: NodeId,
    },
    /// A TPMS placed by a transform, which is not evaluated yet (ADR-0017).
    #[error("node {node}: a TPMS placed by a transform")]
    TransformedSheet {
        /// The TPMS.
        node: NodeId,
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
    /// A solid to be measured that holds no volume (ADR-0047).
    #[error("the solid holds no volume")]
    NoVolume,
    /// A measurement requiring Hermite data was given an SDF evaluated without it (ADR-0047).
    #[error("the SDF holds no Hermite data; evaluate with Settings::with_hermite")]
    NoHermite,
    /// A field's value at a voxel is not finite: the grid would hold no distance there
    /// (ADR-0016, amended 2026-11-10).
    #[error("a field's value at a voxel is not finite")]
    NotFinite,
    /// A point asked about has a coordinate that is not finite, found before anything is
    /// evaluated (ADR-0055).
    #[error("point {index} has a coordinate that is not finite")]
    PointNotFinite {
        /// The point, by its place among those asked about.
        index: usize,
    },
    /// A search did not narrow to its tolerance within its steps.
    #[error("not converged within {steps} steps")]
    NotConverged {
        /// The steps taken.
        steps: u32,
    },
    /// A curve's or a law's degree, knots, control points and weights do not fit together:
    /// one a graph has not checked.
    #[error("a curve or a law whose parts do not fit together")]
    InvalidCurve,
    /// A closed curve crosses itself, as the polygon through the samples its turn is taken
    /// from does: the sign its distance takes is wrong somewhere. A crossing between two
    /// samples may be missed.
    #[error("node {node}: the curve crosses itself")]
    Crossing {
        /// The curve's node.
        node: NodeId,
    },
    /// A loft's section turns the other way from its first, so that the two cannot blend
    /// control point by control point (ADR-0052).
    #[error("a loft's section {section} turns the other way from its first")]
    TurnsApart {
        /// The section, by its place.
        section: usize,
    },
    /// The node evaluated makes no solid, so has no signed distance.
    #[error("node {node} is not a solid")]
    NotASolid {
        /// The node.
        node: NodeId,
    },
    /// A node is not of the kind asked for.
    #[error("node {node} is not a {expected:?}")]
    WrongKind {
        /// The node.
        node: NodeId,
        /// The kind asked for.
        expected: Kind,
    },
    /// An SDF's grid and its sources' no longer match leaf for leaf, or one operand of a
    /// union keeps sources and the other not. Within evaluation no input reaches it, the two
    /// grids taking the same edits (`Layers::edit`) and every operand keeping sources or
    /// none alike, so it is a defect's guard there (ADR-0043); a [`Sourced`](crate::Sourced)
    /// whose public `sdf` is replaced by another reaches it from [`Sourced::source_at`](crate::Sourced::source_at).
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
    /// brodo refused the grid's metadata.
    #[error(transparent)]
    Meta(#[from] MetaError),
    /// brodo refused an access to the topology.
    #[error(transparent)]
    Tree(#[from] TreeError),
    /// brodo refused a topology analysis (ADR-0048).
    #[error(transparent)]
    Analysis(#[from] AnalysisError),
    /// At a crossing, neither the gradient nor the face's own normal points from the
    /// inside end of the edge to the outside end (ADR-0020). No input known reaches it, nor
    /// is one shown not to; it was reached by defects since fixed, once (2026-11-12) and by
    /// a sheet's shell whose wall jumped at its solid's surface (2026-11-23, ADR-0036).
    #[error("node {node}: no normal at the crossing on axis {axis} from {at:?}")]
    NoNormal {
        /// The node whose face decides the crossing.
        node: NodeId,
        /// The edge's lower end.
        at: Coord,
        /// The edge's axis.
        axis: usize,
    },
    /// brodo refused the Hermite data made: a rule it breaks, where, and brodo's words. No
    /// input reaches it: each crossing's fraction is a bisection's, within its edge, and its
    /// normal a unit vector pointing along the edge's change of sign, so it is a defect's
    /// guard (ADR-0043).
    #[error("brodo refused the Hermite data: {reason}")]
    HermiteRefused {
        /// The format's rule broken, if that is why.
        rule: Option<Rule>,
        /// The point, if one is named.
        at: Option<Coord>,
        /// The edge's axis, if one is named.
        axis: Option<usize>,
        /// brodo's error, as it prints it.
        reason: String,
    },
}

impl From<OpError> for EvalError {
    fn from(error: OpError) -> Self {
        match error {
            OpError::UnsupportedTile { level, origin } => Self::UnsupportedTile { level, origin },
            OpError::OffsetOverBudget { regions, most } => Self::OffsetOverBudget { regions, most },
            OpError::NoVolume => Self::NoVolume,
            OpError::NotFinite => Self::NotFinite,
            OpError::SourcesApart => Self::SourcesApart,
            OpError::MeshTooLarge => Self::MeshTooLarge,
            OpError::Grid(e) => Self::Grid(e),
            OpError::Field(e) => Self::Field(e),
            OpError::Tree(e) => Self::Tree(e),
            OpError::Analysis(e) => Self::Analysis(e),
        }
    }
}

impl From<HermiteError> for EvalError {
    fn from(error: HermiteError) -> Self {
        let reason = error.to_string();
        let HermiteError::Violation { at, axis, rule } = error else {
            return Self::HermiteRefused { rule: None, at: None, axis: None, reason };
        };
        Self::HermiteRefused { rule: Some(rule), at, axis: axis.map(Axis::index), reason }
    }
}
