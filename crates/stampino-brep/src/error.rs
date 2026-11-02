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
    /// The B-rep has more faces than it is written with, counted, each instance's, before
    /// any is built; the node is the shape whose faces pass the limit.
    #[error("node {node}: more than {limit} faces")]
    TooManyFaces {
        /// The node.
        node: NodeId,
        /// The most faces a B-rep is written with.
        limit: usize,
    },
    /// The shapes a B-rep's differences are cut from have more faces between them than the
    /// most, counted before any is built; the node is the difference that passes it.
    #[error("node {node}: the differences up to it have more than {limit} faces to cut")]
    TooManyToCut {
        /// The node.
        node: NodeId,
        /// The most faces a B-rep's differences' shapes have between them.
        limit: usize,
    },
    /// The B-rep has more faces than are fused into one solid, counted before any is fused;
    /// the node is its root.
    #[error("node {node}: more than {limit} faces to fuse")]
    TooManyToFuse {
        /// The node.
        node: NodeId,
        /// The most faces a B-rep is fused with.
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
    /// The kernel refused the knots and control points of the node's curve, which the graph
    /// has checked.
    #[error("node {node}: the kernel refused its curve's knots and control points")]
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
    /// arris refused the node's solid: its geometry, its assembly, or its fast check.
    #[error("node {node}: arris refused its solid: {message}")]
    Kernel {
        /// The node.
        node: NodeId,
        /// arris's error, as text.
        message: String,
    },
    /// arris refused to write the B-rep as STEP.
    #[error("arris refused to write the STEP text: {message}")]
    Write {
        /// arris's error, as text.
        message: String,
    },
    /// arris's STEP text lacks what stampino writes into it: the header's `FILE_NAME`, or
    /// one empty face name for each face.
    #[error("arris's STEP text has {found} of {what}, not {expected}")]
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

/// A failure to read a STEP file through OpenCASCADE (ARCHITECTURE.md §6, ADR-0030).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReadError {
    /// The triangulation's deflection is not a positive finite length.
    #[error("the deflection {0} is not a positive finite length")]
    Deflection(f64),
    /// The deflection is finer than a hundred-thousandth of the shape's bounding box's
    /// diagonal, which OpenCASCADE is not asked to triangulate to.
    #[error("the deflection is finer than {least}, a hundred-thousandth of the shape's size")]
    TooFine {
        /// The finest deflection taken for this shape, in the caller's unit.
        least: f64,
    },
    /// The file, or the reader's scratch directory, could not be read or written.
    #[error("{path}: {kind}")]
    File {
        /// The file or directory.
        path: std::path::PathBuf,
        /// What the system said.
        kind: std::io::ErrorKind,
    },
    /// OpenCASCADE's DRAWEXE could not be run: it is not installed, or not where it was
    /// looked for.
    #[error("{program} could not be run ({kind}): reading STEP needs OpenCASCADE's DRAWEXE")]
    NoProgram {
        /// The program run.
        program: std::path::PathBuf,
        /// What the system said.
        kind: std::io::ErrorKind,
    },
    /// DRAWEXE ran and gave back no shape: the file is not STEP it reads.
    #[error("OpenCASCADE read no shape: {said}")]
    NotRead {
        /// DRAWEXE's last line of output, at most 200 characters.
        said: String,
    },
    /// The file, its faces or their triangles pass the reader's limits, or DRAWEXE its
    /// time.
    #[error("more than {limit} {what}")]
    TooLarge {
        /// What was counted.
        what: Size,
        /// The limit.
        limit: u64,
    },
    /// A face's triangulation, as DRAWEXE wrote it, could not be taken.
    #[error("face {face}: {problem}")]
    Face {
        /// The face, numbered from 0 in the order the reader gives them.
        face: usize,
        /// What is wrong with it.
        problem: FaceProblem,
    },
    /// The faces' triangles, joined, do not close one oriented surface.
    #[error(
        "the triangulation is not closed: {unmatched} edges without their reverse, {doubled} more than once"
    )]
    Open {
        /// Directed edges whose reverse is not an edge.
        unmatched: usize,
        /// Directed edges more than once.
        doubled: usize,
    },
}

/// What a reader's limit counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Size {
    /// The file's bytes.
    #[error("bytes")]
    Bytes,
    /// Faces.
    #[error("faces")]
    Faces,
    /// Triangles, all the faces' together.
    #[error("triangles")]
    Triangles,
    /// DRAWEXE's running time.
    #[error("seconds")]
    Seconds,
}

/// What makes a face's triangulation one the reader does not take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FaceProblem {
    /// DRAWEXE wrote no file for it.
    #[error("no triangulation written")]
    Missing,
    /// Its binary STL is not 84 bytes and 50 a triangle, as its count says.
    #[error("a binary STL of the wrong length")]
    Length,
    /// A coordinate is not finite.
    #[error("a coordinate not finite")]
    NotFinite,
    /// Its name is not UTF-8.
    #[error("a name not UTF-8")]
    Name,
}
