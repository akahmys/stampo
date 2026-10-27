//! Shape graphs to B-reps built with truck and written as STEP (ARCHITECTURE.md §6).
//!
//! A thickened ruled surface, a blade, is built as one solid, its faces bicubic patches
//! fitted through its zero set; other nodes are refused by
//! [`BrepError::Unsupported`] until they are built.

/// truck's modelling crate, at the version stampino-brep is built with, so that its types
/// are the ones [`Brep::solids`] returns.
pub use truck_modeling;

mod blade;
pub mod error;
mod fit;
mod step;
mod vector;

pub use error::BrepError;

use stampino::Unit;
use stampino_param::{Graph, Node, NodeId, graph_hash};
use truck_modeling::Solid;

/// A shape graph's B-rep: its solids in millimetres, and the names of their faces.
#[derive(Debug, Clone)]
pub struct Brep {
    name: String,
    solids: Vec<Solid>,
    faces: Vec<String>,
}

impl Brep {
    /// The name its STEP file's header gives it: the graph hash, in lower-case hex.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its solids, in millimetres.
    #[must_use]
    pub fn solids(&self) -> &[Solid] {
        &self.solids
    }

    /// The names of its faces, each solid's in its shell's order: `n<node>/f<k>`, the node
    /// the solid was built from and the face's place among its faces.
    #[must_use]
    pub fn face_names(&self) -> &[String] {
        &self.faces
    }

    /// Its STEP text, in millimetres, the same bytes for the same B-rep.
    ///
    /// # Errors
    ///
    /// [`BrepError::Text`] if truck's text lacks the header line or the face names that
    /// stampino writes into it.
    pub fn step(&self) -> Result<String, BrepError> {
        step::text(&self.solids, &self.name, &self.faces)
    }
}

/// The B-rep of the solid `root` of `graph`, whose lengths are in `unit`.
///
/// # Errors
///
/// [`BrepError::Unsupported`] for a node not built as a B-rep yet, and the errors in
/// evaluating its geometry, fitting its faces and joining them as a solid, each naming the
/// node.
pub fn brep(graph: &Graph, root: NodeId, unit: Unit) -> Result<Brep, BrepError> {
    // 1 mm is 1e-3 m: the factor is exactly 1 for the millimetre.
    let scale = unit.metres() * 1000.0;
    let solid = match graph.get(root)? {
        Node::Thickening(thickening) => blade::solid(graph, root, thickening, scale)?,
        Node::Cylinder(_)
        | Node::Union(_)
        | Node::Extrusion(_)
        | Node::Revolution(_)
        | Node::CircularPattern(_)
        | Node::Curve(_)
        | Node::Law(_)
        | Node::MeridionalMap(_)
        | Node::OnMap(_)
        | Node::Ruled(_)
        | Node::Parameter(_)
        | Node::Formula(_)
        | Node::Composite(_)
        | Node::Difference(_)
        | Node::Scroll(_) => return Err(BrepError::Unsupported { node: root }),
    };
    let number = root.to_string();
    let number = number.trim_start_matches('#');
    let count: usize = solid.boundaries().iter().map(|shell| shell.len()).sum();
    let faces = (0..count).map(|k| format!("n{number}/f{k}")).collect();
    let name = graph_hash(graph, root)?.iter().map(|b| format!("{b:02x}")).collect();
    Ok(Brep { name, solids: vec![solid], faces })
}
