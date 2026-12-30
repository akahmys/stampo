//! Errors in building a shape graph, each naming the node that caused it
//! (ARCHITECTURE.md §7).

use crate::expr::ExprError;
use crate::graph::NodeId;
use crate::node::Kind;

/// What a parameter failed to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// Neither infinite nor NaN.
    Finite,
    /// Greater than zero.
    Positive,
    /// Zero or greater.
    NonNegative,
    /// One or greater.
    AtLeastOne,
    /// A whole number within its type.
    Whole,
    /// An angle of a full turn at most.
    AtMostATurn,
    /// This number at most.
    AtMost(u64),
    /// A closed path's ends meeting in one direction (ADR-0051).
    MeetsSmoothly,
    /// A law's value the same at both ends.
    SameAtBothEnds,
    /// A whole number of turns from end to end.
    WholeTurns,
    /// Fractions increasing from 0 at the first to 1 at the last (ADR-0052).
    FromZeroToOne,
    /// Of the first section's degree, knots and count of control points (ADR-0052).
    Corresponding,
    /// An open path, its ends not meeting (ADR-0052).
    Open,
    /// A law whose slope is bounded by its control values: its weights all one, and the bound
    /// within the largest float (ADR-0059).
    BoundedSlope,
    /// Knots held one time more than the degree at each end, and no more than the degree
    /// between (ADR-0012).
    Clamped,
    /// Of points its parameter tells apart, no two of its neighbouring values farther apart
    /// than 2⁻²⁴ of the curve's size (ADR-0012).
    Resolved,
}

impl core::fmt::Display for Requirement {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Finite => f.write_str("finite"),
            Self::Positive => f.write_str("positive"),
            Self::NonNegative => f.write_str("non-negative"),
            Self::AtLeastOne => f.write_str("at least one"),
            Self::Whole => f.write_str("a whole number within its type"),
            Self::AtMostATurn => f.write_str("at most a full turn from the first angle"),
            Self::AtMost(most) => write!(f, "at most {most}"),
            Self::MeetsSmoothly => f.write_str("closed with its ends in one direction"),
            Self::SameAtBothEnds => f.write_str("the same at both ends of a closed path"),
            Self::WholeTurns => f.write_str("a whole number of turns along a closed path"),
            Self::FromZeroToOne => f.write_str("increasing from 0 at the first to 1 at the last"),
            Self::Corresponding => {
                f.write_str("of the first section's degree, knots and count of control points")
            }
            Self::Open => f.write_str("open, its ends not meeting"),
            Self::BoundedSlope => {
                f.write_str("of weights all one and a slope bounded within the largest float")
            }
            Self::Clamped => f.write_str(
                "held one time more than the degree at each end, and no more than the degree between",
            ),
            Self::Resolved => f.write_str(
                "of points its parameter tells apart: no weights far apart in a span, nor a span narrow beside its knots' size",
            ),
        }
    }
}

/// What a reader's limit bounds (`ReadLimits`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// The bytes read.
    Bytes,
    /// The nodes.
    Nodes,
    /// The entries of one list of numbers: a profile's vertices, a curve's or a law's knots,
    /// control points or weights, a law's values.
    ListEntries,
    /// The copies of one circular or linear pattern.
    PatternCopies,
    /// The control points of one curve.
    CurvePoints,
}

/// A failure to build a shape graph.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum GraphError {
    /// A parameter of a node is not what the node requires.
    #[error("node {node}: `{parameter}` must be {requirement}")]
    InvalidParameter {
        /// The node.
        node: NodeId,
        /// The parameter's name.
        parameter: &'static str,
        /// What the parameter must be.
        requirement: Requirement,
    },
    /// A range of a node is empty: its lower bound is not below its upper bound.
    #[error("node {node}: `{lower}` must be less than `{upper}`")]
    EmptyRange {
        /// The node.
        node: NodeId,
        /// The lower bound's name.
        lower: &'static str,
        /// The upper bound's name.
        upper: &'static str,
    },
    /// A node has fewer operands than it takes.
    #[error("node {node}: {count} operands, fewer than {minimum}")]
    TooFewOperands {
        /// The node.
        node: NodeId,
        /// How many operands it has.
        count: usize,
        /// How many it takes at least.
        minimum: usize,
    },
    /// A node has more operands than it takes.
    #[error("node {node}: {count} operands, more than {most}")]
    TooManyOperands {
        /// The node.
        node: NodeId,
        /// How many operands it has.
        count: usize,
        /// How many it takes at most.
        most: usize,
    },
    /// A profile has fewer vertices than it takes.
    #[error("node {node}: {count} vertices, fewer than {minimum}")]
    TooFewVertices {
        /// The node.
        node: NodeId,
        /// How many vertices it has.
        count: usize,
        /// How many it takes at least.
        minimum: usize,
    },
    /// A loft has fewer sections than it takes.
    #[error("node {node}: {count} sections, fewer than {minimum}")]
    TooFewSections {
        /// The node.
        node: NodeId,
        /// How many sections it has.
        count: usize,
        /// How many it takes at least.
        minimum: usize,
    },
    /// An edge of a profile joins a vertex to an equal one.
    #[error("node {node}: edge {edge} has length zero")]
    ZeroLengthEdge {
        /// The node.
        node: NodeId,
        /// The edge, numbered by the vertex it starts from; the last joins the last vertex
        /// to the first.
        edge: usize,
    },
    /// A profile crosses itself: two of its edges meet other than at the vertex two
    /// neighbours share, a part of the even-odd rule's inside bounded by no edge or by two.
    #[error("node {node}: its profile crosses itself")]
    Crossing {
        /// The node.
        node: NodeId,
    },
    /// A profile's curve crosses itself: the polygon through its points, sixteen parts a span,
    /// does (ADR-0012).
    #[error("node {node}: its profile, curve {operand}, crosses itself")]
    CurveCrossing {
        /// The node.
        node: NodeId,
        /// The curve.
        operand: NodeId,
    },
    /// A turned polygon touches the axis at a vertex neither of whose edges lies on it, so that
    /// its solid touches itself at a point (ADR-0012).
    #[error("node {node}: its profile touches the axis at vertex {vertex} alone")]
    VertexOnAxis {
        /// The node.
        node: NodeId,
        /// The vertex, by its place.
        vertex: usize,
    },
    /// A node's count of something is not the one its other parts call for.
    #[error("node {node}: {found} {what}, not {expected}")]
    Mismatch {
        /// The node.
        node: NodeId,
        /// What is counted.
        what: &'static str,
        /// How many there are.
        found: usize,
        /// How many there should be.
        expected: usize,
    },
    /// A curve's or a law's degree is above the highest taken.
    #[error("node {node}: degree {degree}, more than {most}")]
    DegreeTooHigh {
        /// The node.
        node: NodeId,
        /// Its degree.
        degree: u32,
        /// The highest taken.
        most: u32,
    },
    /// A curve's knot is less than the one before it.
    #[error("node {node}: knot {at} is less than the one before it")]
    DecreasingKnots {
        /// The node.
        node: NodeId,
        /// The knot, by its place.
        at: usize,
    },
    /// An operand makes another kind of thing than the node takes.
    #[error("node {node}: operand {operand} is a {found:?}, not a {expected:?}")]
    WrongKind {
        /// The node.
        node: NodeId,
        /// The operand.
        operand: NodeId,
        /// What the node takes.
        expected: Kind,
        /// What the operand makes.
        found: Kind,
    },
    /// A graph's root asked for a solid makes none, what it makes `found`.
    #[error("node {node} is a {found:?}, not a solid")]
    NotASolid {
        /// The root.
        node: NodeId,
        /// What it makes.
        found: Kind,
    },
    /// A turned profile's curve meets the axis other than along runs of its spans: at a lone
    /// point, or along all of it (ADR-0012).
    #[error(
        "node {node}: its profile, curve {operand}, meets the axis other than along runs of its spans"
    )]
    ProfileOnAxis {
        /// The node.
        node: NodeId,
        /// The curve.
        operand: NodeId,
    },
    /// A profile refers to a curve that is not closed.
    #[error("node {node}: its profile, curve {operand}, is not closed")]
    OpenProfile {
        /// The node.
        node: NodeId,
        /// The curve.
        operand: NodeId,
    },
    /// A node refers to an operand the graph does not hold before it.
    #[error("node {node}: operand {operand} is not in the graph before it")]
    UnknownOperand {
        /// The node.
        node: NodeId,
        /// The operand.
        operand: NodeId,
    },
    /// The graph holds no node with this id.
    #[error("node {0} is not in the graph")]
    UnknownNode(NodeId),
    /// The JSON writer failed while writing the canonical serialization.
    #[error("serializing the graph failed: {message}")]
    Serialization {
        /// The writer's message.
        message: String,
    },
    /// The bytes read are not a graph in the canonical format.
    #[error("reading the graph failed: {message}")]
    Deserialization {
        /// The reader's message.
        message: String,
    },
    /// A template in one unit of length expanded into a graph in another.
    #[error("template {template}: its unit {unit:?} is not the graph's, {graph:?}")]
    UnitMismatch {
        /// The template's name.
        template: String,
        /// The template's unit.
        unit: crate::Unit,
        /// The graph's unit.
        graph: crate::Unit,
    },
    /// The bytes read name a unit of length not in [`Unit`](crate::Unit)'s set.
    #[error("unit {found:?} is not one of the units known")]
    UnknownUnit {
        /// The unit's symbol as written, at most as long as the reader's bytes.
        found: String,
    },
    /// The bytes read are another version of the canonical format.
    #[error("format version {found} is not the one read, {supported}")]
    UnsupportedFormat {
        /// The version found, of any size, so that one no version will reach is another still.
        found: u64,
        /// The version read.
        supported: u32,
    },
    /// The bytes read go past one of the reader's limits.
    #[error("{found} is past the reader's limit of {most} for {limit:?}")]
    OverLimit {
        /// What the limit bounds.
        limit: Limit,
        /// How much was found.
        found: u64,
        /// The most taken.
        most: u64,
    },
    /// The bytes read hold no node, so no root.
    #[error("the graph read holds no node")]
    NoNodes,
    /// A scalar's name is not a letter or `_` then letters, digits and `_`, at most 64
    /// bytes, or is `pi` or a function's.
    #[error("node {node}: {name:?} is no name for a scalar")]
    InvalidName {
        /// The node.
        node: NodeId,
        /// The name, to its first 64 characters.
        name: String,
    },
    /// Two operands of a formula share a name.
    #[error("node {node}: two operands are named {name:?}")]
    DuplicateName {
        /// The node.
        node: NodeId,
        /// The name.
        name: String,
    },
    /// An override names no parameter its template declares.
    #[error("template {template:?} declares no parameter {name:?}")]
    UnknownParameter {
        /// The template.
        template: String,
        /// The name.
        name: String,
    },
    /// A composite's parameter operand is no parameter node.
    #[error("node {node}: operand {operand} is no parameter")]
    NotAParameter {
        /// The node.
        node: NodeId,
        /// The operand.
        operand: NodeId,
    },
    /// A formula's expression is not read, or not evaluated, as the language allows.
    #[error("node {node}: {error}")]
    Expression {
        /// The node.
        node: NodeId,
        /// What went wrong.
        error: ExprError,
    },
    /// A node would hold more shells along one path from it to the nodes it reaches, itself
    /// counted, than [`Shell::MOST_NESTED`](crate::Shell::MOST_NESTED).
    #[error("node {node}: {count} shells nested along a path, more than {most}")]
    NestedShells {
        /// The node.
        node: NodeId,
        /// The shells along its deepest path.
        count: u32,
        /// The most taken.
        most: u32,
    },
    /// The graph already holds as many nodes as a `NodeId` can name.
    #[error("the graph is full: a node id cannot name another node")]
    Full,
}

impl GraphError {
    /// [`GraphError::InvalidParameter`]: `node`'s `parameter` fails `requirement`.
    pub(crate) const fn invalid(
        node: NodeId,
        parameter: &'static str,
        requirement: Requirement,
    ) -> Self {
        Self::InvalidParameter { node, parameter, requirement }
    }
}

/// Why points are not interpolated (ADR-0037).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InterpolationError {
    /// Fewer points than an interpolation takes.
    #[error("{count} points, fewer than {minimum}")]
    TooFewPoints {
        /// The points given.
        count: usize,
        /// The fewest taken.
        minimum: usize,
    },
    /// More points than an interpolation takes.
    #[error("{count} points, more than {most}")]
    TooManyPoints {
        /// The points given.
        count: usize,
        /// The most taken.
        most: usize,
    },
    /// A point, or its parameter, is infinite or NaN.
    #[error("point {index} is not finite")]
    NotFinite {
        /// The point, from 0.
        index: usize,
    },
    /// A point's parameter is not above the one before it.
    #[error("point {index} does not lie past the one before it")]
    NotIncreasing {
        /// The point, from 0.
        index: usize,
    },
    /// The interpolation's system has a leading value too small to divide by.
    #[error("the interpolation's system is singular")]
    Singular,
    /// A knot or a control point is past the largest float, the points' parameters or
    /// values too large for the spline through them.
    #[error("the spline through the points is past the largest float")]
    Overflow,
}
