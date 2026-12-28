//! What a node does in making a solid (ARCHITECTURE.md §4.1): the one `match` over every
//! node kind that the walks of a graph's solids take their cases from (ADR-0012).

use crate::graph::NodeId;
use crate::node::BlendOperation;
use crate::node::{
    Blend, Chamfer, CircularPattern, Closing, Cylinder, Difference, Extrusion, Intersection, Kind,
    Lattice, LinearPattern, Loft, Node, Offset, Opening, Revolution, Scroll, Shell, Sweep,
    Thickening, Tpms, Transform, Union,
};
use crate::template::Composite;

/// What a node does in making a solid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Role<'n> {
    /// A shape: a solid with a field and faces of its own.
    Shape(Shape<'n>),
    /// Its parts united, each placed by the node.
    Placed(Placed<'n>),
    /// Its two parts joined by an operation.
    Joined(Joined<'n>),
    /// A solid made from its operand's grid and mesh.
    Meshed(Meshed<'n>),
    /// No solid: what the node makes instead.
    Other(Kind),
}

/// A shape's node.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape<'n> {
    /// A cylinder.
    Cylinder(&'n Cylinder),
    /// An extrusion.
    Extrusion(&'n Extrusion),
    /// A revolution.
    Revolution(&'n Revolution),
    /// A thickening.
    Thickening(&'n Thickening),
    /// A scroll.
    Scroll(&'n Scroll),
    /// A sweep.
    Sweep(&'n Sweep),
    /// A loft.
    Loft(&'n Loft),
}

/// A node uniting its parts, each placed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placed<'n> {
    /// A union, its operands where they are.
    Union(&'n Union),
    /// Copies turned about the z axis.
    CircularPattern(&'n CircularPattern),
    /// Copies moved along a step.
    LinearPattern(&'n LinearPattern),
    /// A template's instance, its root where it is.
    Composite(&'n Composite),
    /// Its operand moved.
    Transform(&'n Transform),
}

/// A node joining two parts by an operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Joined<'n> {
    /// The second taken out of the first.
    Difference(&'n Difference),
    /// The two intersected.
    Intersection(&'n Intersection),
    /// The two blended.
    Blend(&'n Blend),
    /// The two chamfered.
    Chamfer(&'n Chamfer),
}

impl Joined<'_> {
    /// A blend's or a chamfer's operation and operands: the joins whose operands are
    /// redistanced where they are no exact distance (ADR-0035, ADR-0054); none for another.
    #[must_use]
    pub const fn smooth(&self) -> Option<(BlendOperation, [NodeId; 2])> {
        match self {
            Self::Blend(b) => Some((b.operation(), b.operands())),
            Self::Chamfer(c) => Some((c.operation(), c.operands())),
            Self::Difference(_) | Self::Intersection(_) => None,
        }
    }
}

/// A node made from its operand's grid: from its mesh too, but for a lattice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Meshed<'n> {
    /// A sheet cut by its body.
    Tpms(&'n Tpms),
    /// A beam lattice cut by its body.
    Lattice(&'n Lattice),
    /// A solid's wall.
    Shell(&'n Shell),
    /// A solid offset by a signed distance.
    Offset(&'n Offset),
    /// A solid opened by a radius.
    Opening(&'n Opening),
    /// A solid closed by a radius.
    Closing(&'n Closing),
}

impl Node {
    /// What the node does in making a solid.
    #[doc(hidden)]
    #[must_use]
    pub const fn role(&self) -> Role<'_> {
        match self {
            Self::Cylinder(c) => Role::Shape(Shape::Cylinder(c)),
            Self::Extrusion(e) => Role::Shape(Shape::Extrusion(e)),
            Self::Revolution(r) => Role::Shape(Shape::Revolution(r)),
            Self::Thickening(t) => Role::Shape(Shape::Thickening(t)),
            Self::Scroll(s) => Role::Shape(Shape::Scroll(s)),
            Self::Sweep(s) => Role::Shape(Shape::Sweep(s)),
            Self::Loft(l) => Role::Shape(Shape::Loft(l)),
            Self::Union(u) => Role::Placed(Placed::Union(u)),
            Self::CircularPattern(p) => Role::Placed(Placed::CircularPattern(p)),
            Self::LinearPattern(p) => Role::Placed(Placed::LinearPattern(p)),
            Self::Composite(c) => Role::Placed(Placed::Composite(c)),
            Self::Transform(t) => Role::Placed(Placed::Transform(t)),
            Self::Difference(d) => Role::Joined(Joined::Difference(d)),
            Self::Intersection(i) => Role::Joined(Joined::Intersection(i)),
            Self::Blend(b) => Role::Joined(Joined::Blend(b)),
            Self::Chamfer(c) => Role::Joined(Joined::Chamfer(c)),
            Self::Tpms(t) => Role::Meshed(Meshed::Tpms(t)),
            Self::Lattice(l) => Role::Meshed(Meshed::Lattice(l)),
            Self::Shell(s) => Role::Meshed(Meshed::Shell(s)),
            Self::Offset(o) => Role::Meshed(Meshed::Offset(o)),
            Self::Opening(o) => Role::Meshed(Meshed::Opening(o)),
            Self::Closing(c) => Role::Meshed(Meshed::Closing(c)),
            Self::Curve(_) => Role::Other(Kind::Curve),
            Self::Curve3d(_) => Role::Other(Kind::Path),
            Self::Law(_) => Role::Other(Kind::Law),
            Self::MeridionalMap(_) => Role::Other(Kind::Map),
            Self::OnMap(_) => Role::Other(Kind::Path),
            Self::Ruled(_) => Role::Other(Kind::Surface),
            Self::Parameter(_) | Self::Formula(_) => Role::Other(Kind::Scalar),
        }
    }
}
