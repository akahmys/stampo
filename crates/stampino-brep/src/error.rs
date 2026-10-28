//! Errors in building a B-rep and writing its STEP.

use stampino::EvalError;
use stampino_param::{GraphError, NodeId};

/// A failure to build a shape graph's B-rep or to write it.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum BrepError {
    /// The graph refused a lookup.
    #[error(transparent)]
    Graph(#[from] GraphError),
    /// Evaluating a node's geometry failed.
    #[error(transparent)]
    Eval(#[from] EvalError),
    /// The node is not built as a B-rep yet.
    #[error("node {node}: not built as a B-rep yet")]
    Unsupported {
        /// The node.
        node: NodeId,
    },
    /// A point of the node's surface, or its frame there, is not finite.
    #[error("node {node}: a point of its surface or its frame is not finite")]
    NotFinite {
        /// The node.
        node: NodeId,
    },
    /// The interpolation through the node's points has no unique solution.
    #[error("node {node}: no spline interpolates its points")]
    Fit {
        /// The node.
        node: NodeId,
    },
    /// The root reaches more shape instances than a B-rep is built of; the node is the
    /// pattern whose copies pass the limit, or the root if no pattern is above them.
    #[error("node {node}: more than {limit} solids")]
    TooMany {
        /// The node.
        node: NodeId,
        /// The most solids a B-rep is built of.
        limit: usize,
    },
    /// The B-rep has more points to fit its faces through than it is built from, counted
    /// before any is built; the node is the one whose points pass the limit.
    #[error("node {node}: more than {limit} points to fit its faces through")]
    TooManyPoints {
        /// The node.
        node: NodeId,
        /// The most points a B-rep's faces are fitted through.
        limit: usize,
    },
    /// truck refused the knots and control points of the node's curve, which the graph has
    /// checked.
    #[error("node {node}: truck refused its curve's knots and control points")]
    Spline {
        /// The node.
        node: NodeId,
    },
    /// The node's profile is one no B-rep of the node is built from.
    #[error("node {node}: its profile {problem}")]
    Profile {
        /// The node.
        node: NodeId,
        /// What the polygon does.
        problem: ProfileProblem,
    },
    /// truck refused the node's faces as a solid.
    #[error("node {node}: {source}")]
    Topology {
        /// The node.
        node: NodeId,
        /// truck's error.
        source: truck_modeling::errors::Error,
    },
    /// truck's STEP text lacks what stampino writes into it: the header's `FILE_NAME`, or
    /// one empty face name for each face.
    #[error("truck's STEP text has {found} of {what}, not {expected}")]
    Text {
        /// What was looked for.
        what: &'static str,
        /// How many were found.
        found: usize,
        /// How many were expected.
        expected: usize,
    },
}

/// What makes a profile's polygon one no B-rep is built from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProfileProblem {
    /// Two of its edges meet other than at the vertex two neighbours share: inside, by the
    /// evaluator's even-odd rule, is bounded by no face.
    #[error("crosses itself")]
    Crossing,
    /// A revolution's polygon leaves the z axis by an edge not perpendicular to it: the
    /// apex of a cone, a face meeting the axis at a point.
    #[error("leaves the z axis at a cone's apex")]
    Apex,
    /// A revolution's polygon meets the z axis at a lone vertex, or along more than one
    /// run of edges; a scroll's profile reaches it, or crosses it, at a point its faces are
    /// fitted through.
    #[error("meets the z axis where no B-rep of it is built")]
    Touch,
    /// A scroll's profile is scaled by a law not above zero at a point along the turn its
    /// faces are fitted through.
    #[error("is scaled by a value not above zero")]
    Scale,
    /// A scroll's profile turns a full turn and ends other than where it starts.
    #[error("ends its full turn other than where it starts")]
    Seam,
}
