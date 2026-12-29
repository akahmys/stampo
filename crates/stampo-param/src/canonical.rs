//! The canonical serialization of a graph and its hash (ARCHITECTURE.md §4.4, ADR-0014).
//!
//! Only the nodes the root reaches are written, numbered afresh in the order a depth-first
//! walk finishes them, operands in their order, so the root is last. Nodes alike in kind,
//! parameters and canonical operands are written once. A float is written as the hex of its
//! bits, −0 as +0, so that its notation is stampo's own. A value is written as its number or
//! its scalar's canonical number, an expression as the text it was read from. The format is
//! JSON, carrying its version.

use std::collections::BTreeMap;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

use crate::curve::{Curve, Curve3d};
use crate::error::{GraphError, Limit};
use crate::graph::{Graph, NodeId};
use crate::law::Law;
use crate::node::{
    Blend, BlendOperation, Chamfer, CircularPattern, Closing, Cylinder, Difference, Extrusion,
    Intersection, Lattice, LatticeCell, LinearPattern, Loft, MeridionalMap, Node, Offset, OnMap,
    Opening, Profile, Revolution, Ruled, Scroll, Section, Shell, Sweep, Thickening, Tpms, TpmsKind,
    Transform, Union,
};
use crate::scalar::{Formula, Parameter, Value};
use crate::template::Composite;
use crate::unit::Unit;

/// The version of the canonical format. A change of the format raises it: 4 writes the
/// graph's unit (ADR-0019, amended 2026-11-22).
pub const FORMAT: u32 = 4;

/// The canonical serialization of the nodes `root` reaches in `graph`.
///
/// # Errors
///
/// [`GraphError::UnknownNode`] if `graph` holds no node `root`;
/// [`GraphError::Serialization`] if the JSON writer fails.
pub fn canonical(graph: &Graph, root: NodeId) -> Result<Vec<u8>, GraphError> {
    let nodes = canonical_nodes(graph, root)?;
    to_json(&Document { format: FORMAT, unit: graph.unit().symbol().to_owned(), nodes })
}

/// The SHA-256 of [`canonical`]: the same for every graph that serializes alike.
///
/// # Errors
///
/// Those of [`canonical`].
pub fn graph_hash(graph: &Graph, root: NodeId) -> Result<[u8; 32], GraphError> {
    Ok(Sha256::digest(canonical(graph, root)?).into())
}

/// Reads a graph in the canonical format, untrusted: its root is its last node. Every node
/// is checked as [`Graph::add`] checks it, so an operand must come before its user. A
/// serialization need not be canonical to be read; written again, it is.
///
/// # Errors
///
/// [`GraphError::Deserialization`] if the bytes are not the format's JSON, a field is
/// unknown or a float is not the hex of 64 bits; [`GraphError::UnsupportedFormat`] for
/// another version; [`GraphError::UnknownUnit`] for a unit not in [`Unit`]'s set;
/// [`GraphError::OverLimit`] past one of [`ReadLimits::DEFAULT`]; [`GraphError::NoNodes`] for no
/// node; any error of [`Graph::add`].
pub fn read(bytes: &[u8]) -> Result<(Graph, NodeId), GraphError> {
    read_with(bytes, &ReadLimits::DEFAULT)
}

/// The most [`read_with`] takes from untrusted bytes; past one it refuses, the bytes before
/// they are parsed, a pattern's copies once its count, which a scalar before it may give, is
/// found, and the rest before a node is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// The most bytes.
    pub bytes: usize,
    /// The most nodes.
    pub nodes: usize,
    /// The most entries in one list of numbers: a profile's vertices, a curve's or a law's
    /// knots, control points or weights, a law's values.
    pub list_entries: usize,
    /// The most copies in one circular or linear pattern.
    pub pattern_copies: u32,
    /// The most control points in one curve: the nearest point of a curve profile is
    /// searched over all its spans at each point evaluated (ADR-0024, M3's review).
    pub curve_points: usize,
}

impl ReadLimits {
    /// What [`read`] takes: 16 MiB, 100 000 nodes, 100 000 entries a list, 10 000
    /// copies a pattern, 256 control points a curve.
    pub const DEFAULT: Self = Self {
        bytes: 16 << 20,
        nodes: 100_000,
        list_entries: 100_000,
        pattern_copies: 10_000,
        curve_points: 256,
    };
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// [`read`], under `limits`.
///
/// # Errors
///
/// Those of [`read`], its limits being `limits`.
pub fn read_with(bytes: &[u8], limits: &ReadLimits) -> Result<(Graph, NodeId), GraphError> {
    over(Limit::Bytes, bytes.len(), limits.bytes)?;
    let header: Header = serde_json::from_slice(bytes)
        .map_err(|e| GraphError::Deserialization { message: e.to_string() })?;
    if header.format != u64::from(FORMAT) {
        return Err(GraphError::UnsupportedFormat { found: header.format, supported: FORMAT });
    }
    let document: Document = serde_json::from_slice(bytes)
        .map_err(|e| GraphError::Deserialization { message: e.to_string() })?;
    let unit = Unit::from_symbol(&document.unit)
        .ok_or_else(|| GraphError::UnknownUnit { found: document.unit.clone() })?;
    within(&document, limits)?;
    let mut graph = Graph::new(unit);
    let mut root = Err(GraphError::NoNodes);
    for entry in document.nodes {
        let id = NodeId::from_index(u32::try_from(graph.len()).map_err(|_| GraphError::Full)?);
        let added = graph.add(node(entry, id)?)?;
        // A pattern's copies cost nothing until it is evaluated, so its count, a value,
        // is held to the limit once the graph has found it.
        if let Node::CircularPattern(pattern) = graph.get(added)? {
            let copies = graph.copies(added, pattern.count())?;
            over(Limit::PatternCopies, copies, limits.pattern_copies)?;
        }
        if let Node::LinearPattern(pattern) = graph.get(added)? {
            let copies = graph.copies(added, pattern.count())?;
            over(Limit::PatternCopies, copies, limits.pattern_copies)?;
        }
        root = Ok(added);
    }
    Ok((graph, root?))
}

/// Refuses a document past `limits` in its nodes or a list's length, before a node is built.
fn within(document: &Document, limits: &ReadLimits) -> Result<(), GraphError> {
    over(Limit::Nodes, document.nodes.len(), limits.nodes)?;
    for entry in &document.nodes {
        match entry {
            Entry::Extrusion { profile: ProfileEntry::Polygon(profile), .. }
            | Entry::Scroll { profile: ProfileEntry::Polygon(profile), .. }
            | Entry::Sweep(SweepEntry { profile: ProfileEntry::Polygon(profile), .. })
            | Entry::Revolution { profile: ProfileEntry::Polygon(profile) } => {
                over(Limit::ListEntries, profile.len(), limits.list_entries)?;
            }
            Entry::Extrusion { profile: ProfileEntry::Curve(_), .. }
            | Entry::Scroll { profile: ProfileEntry::Curve(_), .. }
            | Entry::Sweep(SweepEntry { profile: ProfileEntry::Curve(_), .. })
            | Entry::Revolution { profile: ProfileEntry::Curve(_) } => {}
            Entry::Loft(loft) => loft.within(limits)?,
            Entry::Curve { knots, points, weights, .. } => {
                check_curve_limits(knots.len(), points.len(), weights.len(), limits)?;
            }
            Entry::Curve3d { knots, points, weights, .. } => {
                check_curve_limits(knots.len(), points.len(), weights.len(), limits)?;
            }
            Entry::Law { knots, values, weights, .. } => {
                for count in [knots.len(), values.len(), weights.len()] {
                    over(Limit::ListEntries, count, limits.list_entries)?;
                }
            }
            Entry::Cylinder { .. }
            | Entry::Union { .. }
            | Entry::MeridionalMap { .. }
            | Entry::OnMap { .. }
            | Entry::Ruled { .. }
            | Entry::Thickening { .. }
            | Entry::CircularPattern { .. }
            | Entry::LinearPattern { .. }
            | Entry::Parameter { .. }
            | Entry::Formula { .. }
            | Entry::Composite { .. }
            | Entry::Difference { .. }
            | Entry::Intersection { .. }
            | Entry::Transform { .. }
            | Entry::Tpms { .. }
            | Entry::Lattice { .. }
            | Entry::Blend { .. }
            | Entry::Chamfer { .. }
            | Entry::Shell { .. }
            | Entry::Offset { .. }
            | Entry::Opening { .. }
            | Entry::Closing { .. } => {}
        }
    }
    Ok(())
}

/// Checks list and control-point limits shared by `Entry::Curve` and `Entry::Curve3d`.
fn check_curve_limits(
    knots: usize,
    points: usize,
    weights: usize,
    limits: &ReadLimits,
) -> Result<(), GraphError> {
    for count in [knots, points, weights] {
        over(Limit::ListEntries, count, limits.list_entries)?;
    }
    over(Limit::CurvePoints, points, limits.curve_points)
}

/// Refuses `found` past `most`.
fn over(limit: Limit, found: impl TryInto<u64>, most: impl TryInto<u64>) -> Result<(), GraphError> {
    let (found, most) = (found.try_into().unwrap_or(u64::MAX), most.try_into().unwrap_or(u64::MAX));
    if found > most {
        return Err(GraphError::OverLimit { limit, found, most });
    }
    Ok(())
}

/// Canonical numbers read as ids.
fn ids(numbers: Vec<u32>) -> Vec<NodeId> {
    numbers.into_iter().map(NodeId::from_index).collect()
}

/// Floats read.
fn floats(bits: Vec<Bits>) -> Vec<f64> {
    bits.into_iter().map(|b| b.0).collect()
}

/// A composite read: its parameters', then its root's, numbers taken as ids.
fn composite(template: &str, parameters: Vec<u32>, root: u32) -> Node {
    let mut operands = ids(parameters);
    operands.push(NodeId::from_index(root));
    Node::Composite(Composite::new(template, operands))
}

/// A linear pattern read.
fn linear(operand: u32, step: [ValueEntry; 3], count: ValueEntry) -> Node {
    Node::LinearPattern(LinearPattern::new(
        NodeId::from_index(operand),
        step.map(value),
        value(count),
    ))
}

/// A curve read.
fn curve(degree: u32, knots: Vec<Bits>, points: Vec<[Bits; 2]>, weights: Vec<Bits>) -> Node {
    let points = points.into_iter().map(|v| v.map(|b| b.0)).collect();
    Node::Curve(Curve::new(degree, floats(knots), points, floats(weights)))
}

/// A 3D curve read.
fn curve3d(degree: u32, knots: Vec<Bits>, points: Vec<[Bits; 3]>, weights: Vec<Bits>) -> Node {
    let points = points.into_iter().map(|v| v.map(|b| b.0)).collect();
    Node::Curve3d(Curve3d::new(degree, floats(knots), points, floats(weights)))
}

/// A law read.
fn law_node(degree: u32, knots: Vec<Bits>, values: Vec<Bits>, weights: Vec<Bits>) -> Node {
    Node::Law(Law::new(degree, floats(knots), floats(values), floats(weights)))
}

/// A circular pattern read.
fn circular_node(operand: u32, count: ValueEntry) -> Node {
    Node::CircularPattern(CircularPattern::of(NodeId::from_index(operand), value(count)))
}

/// A transform read: its operand's number taken as an id, its values read.
fn transform(
    operand: u32,
    scale: ValueEntry,
    mirror: Option<[ValueEntry; 3]>,
    (axis, angle): ([ValueEntry; 3], ValueEntry),
    translation: [ValueEntry; 3],
) -> Node {
    let mut t = Transform::new(NodeId::from_index(operand))
        .scaled(value(scale))
        .turned(axis.map(value), value(angle))
        .moved(translation.map(value));
    if let Some(normal) = mirror {
        t = t.mirrored(normal.map(value));
    }
    Node::Transform(t)
}

/// A value read.
const fn value(v: ValueEntry) -> Value {
    match v {
        ValueEntry::Number(b) => Value::Number(b.0),
        ValueEntry::Scalar(k) => Value::Scalar(NodeId::from_index(k)),
    }
}

/// A TPMS as written.
fn tpms_node(kind: TpmsKindEntry, body: u32, period: ValueEntry, thickness: ValueEntry) -> Node {
    let body = NodeId::from_index(body);
    Node::Tpms(Tpms::new(kind.read(), body, value(period), value(thickness)))
}

/// A lattice as written: its body, then its law.
fn lattice_node(cell: LatticeCellEntry, [body, radius]: [u32; 2], size: ValueEntry) -> Node {
    let [body, radius] = [body, radius].map(NodeId::from_index);
    Node::Lattice(Lattice::new(cell.read(), body, radius, value(size)))
}

/// A shell as written.
fn shell(operand: u32, thickness: ValueEntry) -> Node {
    Node::Shell(Shell::new(NodeId::from_index(operand), value(thickness)))
}

/// An offset as written.
fn offset_node(operand: u32, distance: ValueEntry) -> Node {
    Node::Offset(Offset::new(NodeId::from_index(operand), value(distance)))
}

/// An opening as written.
fn opening_node(operand: u32, radius: ValueEntry) -> Node {
    Node::Opening(Opening::new(NodeId::from_index(operand), value(radius)))
}

/// A closing as written.
fn closing_node(operand: u32, radius: ValueEntry) -> Node {
    Node::Closing(Closing::new(NodeId::from_index(operand), value(radius)))
}

/// A thickening as written.
fn thickening_node(surface: u32, law: u32, lipschitz: ValueEntry) -> Node {
    Node::Thickening(Thickening::new(
        NodeId::from_index(surface),
        NodeId::from_index(law),
        value(lipschitz),
    ))
}

/// An extrusion as written.
fn extrusion(profile: ProfileEntry, z_min: ValueEntry, z_max: ValueEntry) -> Node {
    Node::Extrusion(Extrusion::of(read_profile(profile), value(z_min), value(z_max)))
}

/// A blend as written.
fn blend(operation: BlendOperationEntry, [a, b]: [u32; 2], radius: ValueEntry) -> Node {
    let (a, b) = (NodeId::from_index(a), NodeId::from_index(b));
    Node::Blend(Blend::new(operation.read(), a, b, value(radius)))
}

/// A chamfer as written.
fn chamfer(operation: BlendOperationEntry, [a, b]: [u32; 2], [c1, c2]: [ValueEntry; 2]) -> Node {
    let operands = [NodeId::from_index(a), NodeId::from_index(b)];
    Node::Chamfer(Chamfer::asymmetric(operation.read(), operands, [value(c1), value(c2)]))
}

/// A sweep as written: written as a struct variant of [`Entry`] is, `{"Sweep":{…}}`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SweepEntry {
    profile: ProfileEntry,
    path: u32,
    scale: Option<u32>,
    twist: Option<u32>,
    lipschitz: ValueEntry,
}

impl SweepEntry {
    /// The sweep read: its operands' numbers taken as ids, its laws where it has them.
    fn node(self) -> Node {
        let at = NodeId::from_index;
        let mut s = Sweep::new(read_profile(self.profile), at(self.path), value(self.lipschitz));
        if let Some(law) = self.scale {
            s = s.scaled(at(law));
        }
        if let Some(law) = self.twist {
            s = s.twisted(at(law));
        }
        Node::Sweep(s)
    }
}

/// A loft as written: `{"Loft":{"path":…,"sections":[{"at":…,"profile":…},…],…}}`.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LoftEntry {
    path: u32,
    sections: Vec<SectionEntry>,
    lipschitz: ValueEntry,
}

/// A loft's section as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SectionEntry {
    at: ValueEntry,
    profile: ProfileEntry,
}

impl LoftEntry {
    /// Refuses its sections, or a section's polygon, past the limit of a list's entries.
    fn within(&self, limits: &ReadLimits) -> Result<(), GraphError> {
        over(Limit::ListEntries, self.sections.len(), limits.list_entries)?;
        for section in &self.sections {
            if let ProfileEntry::Polygon(profile) = &section.profile {
                over(Limit::ListEntries, profile.len(), limits.list_entries)?;
            }
        }
        Ok(())
    }

    /// The loft read: its operands' numbers taken as ids.
    fn node(self) -> Node {
        let sections = self
            .sections
            .into_iter()
            .map(|s| Section::new(value(s.at), read_profile(s.profile)))
            .collect();
        Node::Loft(Loft::new(NodeId::from_index(self.path), sections, value(self.lipschitz)))
    }
}

/// The node an entry describes, its operands' numbers taken as ids: nodes are added in the
/// entries' order, so number k is the k-th node added; `id` is the one it is to have.
fn node(entry: Entry, id: NodeId) -> Result<Node, GraphError> {
    let at = NodeId::from_index;
    Ok(match entry {
        Entry::Cylinder { radius, z_min, z_max } => {
            Node::Cylinder(Cylinder::new(value(radius), value(z_min), value(z_max)))
        }
        Entry::Parameter { name, value: v } => Node::Parameter(Parameter::new(&name, v.0)),
        Entry::Composite { template, parameters, root } => composite(&template, parameters, root),
        Entry::Formula { name, text, operands } => Node::Formula(
            Formula::new(&name, &text, ids(operands))
                .map_err(|error| GraphError::Expression { node: id, error })?,
        ),
        Entry::Union { operands } => Node::Union(Union::new(ids(operands))),
        Entry::Scroll { profile, centre_rho, scale, centre_z, from, to, lipschitz } => {
            Node::Scroll(Scroll::new(
                read_profile(profile),
                [at(centre_rho), at(scale)],
                value(centre_z),
                [value(from), value(to)],
                value(lipschitz),
            ))
        }
        Entry::Sweep(sweep) => sweep.node(),
        Entry::Loft(loft) => loft.node(),
        Entry::Difference { from, minus } => Node::Difference(Difference::new(at(from), at(minus))),
        Entry::Intersection { operands: [a, b] } => {
            Node::Intersection(Intersection::new(at(a), at(b)))
        }
        Entry::Tpms { kind, body, period, thickness } => tpms_node(kind, body, period, thickness),
        Entry::Lattice { cell, body, radius, size } => lattice_node(cell, [body, radius], size),
        Entry::Blend { operation, operands: [a, b], radius } => blend(operation, [a, b], radius),
        Entry::Chamfer { operation, operands, distances: c } => chamfer(operation, operands, c),
        Entry::Shell { operand, thickness } => shell(operand, thickness),
        Entry::Offset { operand, distance } => offset_node(operand, distance),
        Entry::Opening { operand, radius } => opening_node(operand, radius),
        Entry::Closing { operand, radius } => closing_node(operand, radius),
        Entry::Extrusion { profile: p, z_min, z_max } => extrusion(p, z_min, z_max),
        Entry::Revolution { profile: p } => Node::Revolution(Revolution::of(read_profile(p))),
        Entry::Transform { operand, scale, mirror, axis, angle, translation } => {
            transform(operand, scale, mirror, (axis, angle), translation)
        }
        Entry::Curve { degree, knots, points, weights } => curve(degree, knots, points, weights),
        Entry::Curve3d { degree: d, knots: k, points: p, weights: w } => curve3d(d, k, p, w),
        Entry::MeridionalMap { meridian } => Node::MeridionalMap(MeridionalMap::new(at(meridian))),
        Entry::Thickening { surface, law, lipschitz } => thickening_node(surface, law, lipschitz),
        Entry::Ruled { from, to } => Node::Ruled(Ruled::new(at(from), at(to))),
        Entry::OnMap { map, curve } => Node::OnMap(OnMap::new(at(map), at(curve))),
        Entry::Law { degree, knots, values, weights } => law_node(degree, knots, values, weights),
        Entry::CircularPattern { operand, count } => circular_node(operand, count),
        Entry::LinearPattern { operand, step, count } => linear(operand, step, count),
    })
}

/// A value as written: its number, or its scalar's canonical number.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum ValueEntry {
    Number(Bits),
    Scalar(u32),
}

/// The whole serialization: the format's version, the graph's unit, then the nodes, the
/// root last.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    format: u32,
    unit: String,
    nodes: Vec<Entry>,
}

/// A serialization's version alone, read first, so that another version is refused as
/// such whatever else it holds.
#[derive(Deserialize)]
struct Header {
    format: u64,
}

/// One node as written, its operands by their canonical numbers.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Entry {
    Cylinder {
        radius: ValueEntry,
        z_min: ValueEntry,
        z_max: ValueEntry,
    },
    Union {
        operands: Vec<u32>,
    },
    Extrusion {
        profile: ProfileEntry,
        z_min: ValueEntry,
        z_max: ValueEntry,
    },
    Revolution {
        profile: ProfileEntry,
    },
    Curve {
        degree: u32,
        knots: Vec<Bits>,
        points: Vec<[Bits; 2]>,
        weights: Vec<Bits>,
    },
    CircularPattern {
        operand: u32,
        count: ValueEntry,
    },
    LinearPattern {
        operand: u32,
        step: [ValueEntry; 3],
        count: ValueEntry,
    },
    Transform {
        operand: u32,
        scale: ValueEntry,
        mirror: Option<[ValueEntry; 3]>,
        axis: [ValueEntry; 3],
        angle: ValueEntry,
        translation: [ValueEntry; 3],
    },
    Law {
        degree: u32,
        knots: Vec<Bits>,
        values: Vec<Bits>,
        weights: Vec<Bits>,
    },
    Curve3d {
        degree: u32,
        knots: Vec<Bits>,
        points: Vec<[Bits; 3]>,
        weights: Vec<Bits>,
    },
    MeridionalMap {
        meridian: u32,
    },
    OnMap {
        map: u32,
        curve: u32,
    },
    Ruled {
        from: u32,
        to: u32,
    },
    Thickening {
        surface: u32,
        law: u32,
        lipschitz: ValueEntry,
    },
    Parameter {
        name: String,
        value: Bits,
    },
    Formula {
        name: String,
        text: String,
        operands: Vec<u32>,
    },
    Composite {
        template: String,
        parameters: Vec<u32>,
        root: u32,
    },
    Difference {
        from: u32,
        minus: u32,
    },
    Intersection {
        operands: [u32; 2],
    },
    Scroll {
        profile: ProfileEntry,
        centre_rho: u32,
        scale: u32,
        centre_z: ValueEntry,
        from: ValueEntry,
        to: ValueEntry,
        lipschitz: ValueEntry,
    },
    Sweep(SweepEntry),
    Loft(LoftEntry),
    Tpms {
        kind: TpmsKindEntry,
        body: u32,
        period: ValueEntry,
        thickness: ValueEntry,
    },
    Lattice {
        cell: LatticeCellEntry,
        body: u32,
        radius: u32,
        size: ValueEntry,
    },
    Blend {
        operation: BlendOperationEntry,
        operands: [u32; 2],
        radius: ValueEntry,
    },
    Chamfer {
        operation: BlendOperationEntry,
        operands: [u32; 2],
        distances: [ValueEntry; 2],
    },
    Shell {
        operand: u32,
        thickness: ValueEntry,
    },
    Offset {
        operand: u32,
        distance: ValueEntry,
    },
    Opening {
        operand: u32,
        radius: ValueEntry,
    },
    Closing {
        operand: u32,
        radius: ValueEntry,
    },
}

/// A blend's operation as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum BlendOperationEntry {
    Union,
    Difference,
    Intersection,
}

impl BlendOperationEntry {
    const fn of(operation: BlendOperation) -> Self {
        match operation {
            BlendOperation::Union => Self::Union,
            BlendOperation::Difference => Self::Difference,
            BlendOperation::Intersection => Self::Intersection,
        }
    }

    const fn read(self) -> BlendOperation {
        match self {
            Self::Union => BlendOperation::Union,
            Self::Difference => BlendOperation::Difference,
            Self::Intersection => BlendOperation::Intersection,
        }
    }
}

/// A TPMS's surface as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum TpmsKindEntry {
    Gyroid,
    SchwarzP,
    Diamond,
}

impl TpmsKindEntry {
    const fn of(kind: TpmsKind) -> Self {
        match kind {
            TpmsKind::Gyroid => Self::Gyroid,
            TpmsKind::SchwarzP => Self::SchwarzP,
            TpmsKind::Diamond => Self::Diamond,
        }
    }

    const fn read(self) -> TpmsKind {
        match self {
            Self::Gyroid => TpmsKind::Gyroid,
            Self::SchwarzP => TpmsKind::SchwarzP,
            Self::Diamond => TpmsKind::Diamond,
        }
    }
}

/// A lattice's unit cell as written.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum LatticeCellEntry {
    SimpleCubic,
    BodyCentred,
}

impl LatticeCellEntry {
    const fn of(cell: LatticeCell) -> Self {
        match cell {
            LatticeCell::SimpleCubic => Self::SimpleCubic,
            LatticeCell::BodyCentred => Self::BodyCentred,
        }
    }

    const fn read(self) -> LatticeCell {
        match self {
            Self::SimpleCubic => LatticeCell::SimpleCubic,
            Self::BodyCentred => LatticeCell::BodyCentred,
        }
    }
}

/// A profile as written: its polygon, or its curve's canonical number.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum ProfileEntry {
    Polygon(Vec<[Bits; 2]>),
    Curve(u32),
}

/// A profile read, its curve's number taken as an id.
fn read_profile(entry: ProfileEntry) -> Profile {
    match entry {
        ProfileEntry::Polygon(p) => {
            Profile::Polygon(p.into_iter().map(|v| v.map(|b| b.0)).collect())
        }
        ProfileEntry::Curve(k) => Profile::Curve(NodeId::from_index(k)),
    }
}

/// A float written as the hex of its bits, −0 as +0.
#[derive(Clone, Copy)]
struct Bits(f64);

impl Serialize for Bits {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let value = if self.0 == 0.0 { 0.0 } else { self.0 };
        serializer.serialize_str(&format!("0x{:016x}", value.to_bits()))
    }
}

impl<'de> Deserialize<'de> for Bits {
    /// Reads `0x` and sixteen lower-case hex digits, the notation [`Bits`] writes.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let digits = text
            .strip_prefix("0x")
            .filter(|d| d.len() == 16 && d.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
            .ok_or_else(|| D::Error::custom(format!("{text:?} is not 0x and 16 hex digits")))?;
        let bits = u64::from_str_radix(digits, 16).map_err(D::Error::custom)?;
        Ok(Self(f64::from_bits(bits)))
    }
}

fn to_json<T: Serialize>(value: &T) -> Result<Vec<u8>, GraphError> {
    serde_json::to_vec(value).map_err(|e| GraphError::Serialization { message: e.to_string() })
}

/// The nodes `root` reaches, in canonical order, each written once.
fn canonical_nodes(graph: &Graph, root: NodeId) -> Result<Vec<Entry>, GraphError> {
    let mut number: BTreeMap<NodeId, u32> = BTreeMap::new();
    let mut written: BTreeMap<Vec<u8>, u32> = BTreeMap::new();
    let mut entries = Vec::new();
    // A node is pushed unexpanded, then again expanded above its operands, so that it is
    // written once they all have their numbers.
    let mut stack = vec![(root, false)];
    while let Some((id, expanded)) = stack.pop() {
        if number.contains_key(&id) {
            continue;
        }
        let node = graph.get(id)?;
        if !expanded {
            stack.push((id, true));
            stack.extend(node.operands().iter().rev().map(|operand| (*operand, false)));
            continue;
        }
        let entry = entry(node, &number)?;
        let key = to_json(&entry)?;
        let next = u32::try_from(entries.len()).map_err(|_| GraphError::Full)?;
        let n = *written.entry(key).or_insert(next);
        if n == next {
            entries.push(entry);
        }
        number.insert(id, n);
    }
    Ok(entries)
}

/// A curve as written.
fn curve_entry(c: &Curve) -> Entry {
    Entry::Curve {
        degree: c.degree(),
        knots: bits(c.knots()),
        points: points(c.points()),
        weights: bits(c.weights()),
    }
}

/// A law as written.
fn law_entry(l: &Law) -> Entry {
    Entry::Law {
        degree: l.degree(),
        knots: bits(l.knots()),
        values: bits(l.values()),
        weights: bits(l.weights()),
    }
}

/// A 3D curve as written.
fn curve3d_entry(c: &Curve3d) -> Entry {
    Entry::Curve3d {
        degree: c.degree(),
        knots: bits(c.knots()),
        points: c.points().iter().map(|v| v.map(Bits)).collect(),
        weights: bits(c.weights()),
    }
}

/// Floats as written.
fn bits(values: &[f64]) -> Vec<Bits> {
    values.iter().map(|v| Bits(*v)).collect()
}

/// Canonical numbers, by which a node's operands are written.
struct Numbering<'a>(&'a BTreeMap<NodeId, u32>);

impl Numbering<'_> {
    fn id(&self, id: &NodeId) -> Result<u32, GraphError> {
        self.0.get(id).copied().ok_or(GraphError::UnknownNode(*id))
    }

    fn ids(&self, ids: &[NodeId]) -> Result<Vec<u32>, GraphError> {
        ids.iter().map(|id| self.id(id)).collect()
    }

    fn pair(&self, [a, b]: [NodeId; 2]) -> Result<[u32; 2], GraphError> {
        Ok([self.id(&a)?, self.id(&b)?])
    }

    fn value(&self, v: Value) -> Result<ValueEntry, GraphError> {
        Ok(match v {
            Value::Number(n) => ValueEntry::Number(Bits(n)),
            Value::Scalar(id) => ValueEntry::Scalar(self.id(&id)?),
        })
    }

    fn circular(&self, p: &CircularPattern) -> Result<Entry, GraphError> {
        Ok(Entry::CircularPattern {
            operand: self.id(&p.operand())?,
            count: self.value(p.count())?,
        })
    }

    fn linear(&self, p: &LinearPattern) -> Result<Entry, GraphError> {
        let [x, y, z] = p.step();
        Ok(Entry::LinearPattern {
            operand: self.id(&p.operand())?,
            step: [self.value(x)?, self.value(y)?, self.value(z)?],
            count: self.value(p.count())?,
        })
    }

    fn blend(&self, b: &Blend) -> Result<Entry, GraphError> {
        Ok(Entry::Blend {
            operation: BlendOperationEntry::of(b.operation()),
            operands: self.pair(b.operands())?,
            radius: self.value(b.radius())?,
        })
    }

    fn chamfer(&self, c: &Chamfer) -> Result<Entry, GraphError> {
        let [c1, c2] = c.distances();
        Ok(Entry::Chamfer {
            operation: BlendOperationEntry::of(c.operation()),
            operands: self.pair(c.operands())?,
            distances: [self.value(c1)?, self.value(c2)?],
        })
    }

    fn thickening(&self, t: &Thickening) -> Result<Entry, GraphError> {
        Ok(Entry::Thickening {
            surface: self.id(&t.surface())?,
            law: self.id(&t.law())?,
            lipschitz: self.value(t.lipschitz())?,
        })
    }

    fn lattice(&self, l: &Lattice) -> Result<Entry, GraphError> {
        Ok(Entry::Lattice {
            cell: LatticeCellEntry::of(l.cell()),
            body: self.id(&l.body())?,
            radius: self.id(&l.radius())?,
            size: self.value(l.size())?,
        })
    }

    fn tpms(&self, t: &Tpms) -> Result<Entry, GraphError> {
        Ok(Entry::Tpms {
            kind: TpmsKindEntry::of(t.kind()),
            body: self.id(&t.body())?,
            period: self.value(t.period())?,
            thickness: self.value(t.thickness())?,
        })
    }

    fn shell(&self, s: &Shell) -> Result<Entry, GraphError> {
        Ok(Entry::Shell { operand: self.id(&s.operand())?, thickness: self.value(s.thickness())? })
    }

    fn offset(&self, o: &Offset) -> Result<Entry, GraphError> {
        Ok(Entry::Offset { operand: self.id(&o.operand())?, distance: self.value(o.distance())? })
    }

    fn opening(&self, o: &Opening) -> Result<Entry, GraphError> {
        Ok(Entry::Opening { operand: self.id(&o.operand())?, radius: self.value(o.radius())? })
    }

    fn closing(&self, c: &Closing) -> Result<Entry, GraphError> {
        Ok(Entry::Closing { operand: self.id(&c.operand())?, radius: self.value(c.radius())? })
    }

    fn transform(&self, t: &Transform) -> Result<Entry, GraphError> {
        let three = |v: [Value; 3]| -> Result<[ValueEntry; 3], GraphError> {
            let [x, y, z] = v;
            Ok([self.value(x)?, self.value(y)?, self.value(z)?])
        };
        Ok(Entry::Transform {
            operand: self.id(&t.operand())?,
            scale: self.value(t.scale())?,
            mirror: t.mirror().map(three).transpose()?,
            axis: three(t.axis())?,
            angle: self.value(t.angle())?,
            translation: three(t.translation())?,
        })
    }

    fn scroll(&self, s: &Scroll) -> Result<Entry, GraphError> {
        let [from, to] = s.angles();
        Ok(Entry::Scroll {
            profile: self.profile(s.profile())?,
            centre_rho: self.id(&s.centre_rho())?,
            scale: self.id(&s.scale())?,
            centre_z: self.value(s.centre_z())?,
            from: self.value(from)?,
            to: self.value(to)?,
            lipschitz: self.value(s.lipschitz())?,
        })
    }

    fn sweep(&self, s: &Sweep) -> Result<Entry, GraphError> {
        Ok(Entry::Sweep(SweepEntry {
            profile: self.profile(s.profile())?,
            path: self.id(&s.path())?,
            scale: s.scale().map(|law| self.id(&law)).transpose()?,
            twist: s.twist().map(|law| self.id(&law)).transpose()?,
            lipschitz: self.value(s.lipschitz())?,
        }))
    }

    fn difference(&self, d: &Difference) -> Result<Entry, GraphError> {
        Ok(Entry::Difference { from: self.id(&d.from())?, minus: self.id(&d.minus())? })
    }

    fn loft(&self, l: &Loft) -> Result<Entry, GraphError> {
        let sections = l
            .sections()
            .iter()
            .map(|s| {
                Ok(SectionEntry { at: self.value(s.at())?, profile: self.profile(s.profile())? })
            })
            .collect::<Result<_, GraphError>>()?;
        Ok(Entry::Loft(LoftEntry {
            path: self.id(&l.path())?,
            sections,
            lipschitz: self.value(l.lipschitz())?,
        }))
    }

    fn composite(&self, c: &Composite) -> Result<Entry, GraphError> {
        Ok(Entry::Composite {
            template: c.template().to_owned(),
            parameters: self.ids(c.parameters())?,
            root: self.id(&c.root().ok_or(GraphError::NoNodes)?)?,
        })
    }

    fn profile(&self, p: &Profile) -> Result<ProfileEntry, GraphError> {
        Ok(match p {
            Profile::Polygon(polygon) => ProfileEntry::Polygon(points(polygon)),
            Profile::Curve(id) => ProfileEntry::Curve(self.id(id)?),
        })
    }
}

/// Plane points as written.
fn points(p: &[[f64; 2]]) -> Vec<[Bits; 2]> {
    p.iter().map(|v| v.map(Bits)).collect()
}

/// `node` as written, its operands numbered by `number`.
fn entry(node: &Node, number: &BTreeMap<NodeId, u32>) -> Result<Entry, GraphError> {
    let n = Numbering(number);
    Ok(match node {
        Node::Cylinder(c) => Entry::Cylinder {
            radius: n.value(c.radius())?,
            z_min: n.value(c.z_min())?,
            z_max: n.value(c.z_max())?,
        },
        Node::Parameter(p) => {
            Entry::Parameter { name: p.name().to_owned(), value: Bits(p.value()) }
        }
        Node::Formula(f) => Entry::Formula {
            name: f.name().to_owned(),
            text: f.expression().to_string(),
            operands: n.ids(f.operands())?,
        },
        Node::Union(u) => Entry::Union { operands: n.ids(u.operands())? },
        Node::Composite(c) => n.composite(c)?,
        Node::Scroll(s) => n.scroll(s)?,
        Node::Sweep(s) => n.sweep(s)?,
        Node::Loft(l) => n.loft(l)?,
        Node::Difference(d) => n.difference(d)?,
        Node::Intersection(i) => Entry::Intersection { operands: n.pair(i.operands())? },
        Node::Transform(t) => n.transform(t)?,
        Node::Blend(b) => n.blend(b)?,
        Node::Chamfer(c) => n.chamfer(c)?,
        Node::Shell(s) => n.shell(s)?,
        Node::Offset(o) => n.offset(o)?,
        Node::Opening(o) => n.opening(o)?,
        Node::Closing(c) => n.closing(c)?,
        Node::Tpms(t) => n.tpms(t)?,
        Node::Extrusion(e) => Entry::Extrusion {
            profile: n.profile(e.profile())?,
            z_min: n.value(e.z_min())?,
            z_max: n.value(e.z_max())?,
        },
        Node::Revolution(r) => Entry::Revolution { profile: n.profile(r.profile())? },
        Node::Curve(c) => curve_entry(c),
        Node::Curve3d(c) => curve3d_entry(c),
        Node::CircularPattern(p) => n.circular(p)?,
        Node::LinearPattern(p) => n.linear(p)?,
        Node::Law(l) => law_entry(l),
        Node::MeridionalMap(m) => Entry::MeridionalMap { meridian: n.id(&m.meridian())? },
        Node::OnMap(o) => Entry::OnMap { map: n.id(&o.map())?, curve: n.id(&o.curve())? },
        Node::Ruled(r) => Entry::Ruled { from: n.id(&r.from())?, to: n.id(&r.to())? },
        Node::Thickening(t) => n.thickening(t)?,
        Node::Lattice(l) => n.lattice(l)?,
    })
}

#[cfg(test)]
mod tests {
    use super::{FORMAT, ReadLimits, canonical, graph_hash, read, read_with};
    use crate::Unit;
    use crate::error::GraphError;
    use crate::error::Limit;
    use crate::error::Requirement;
    use crate::graph::Graph;
    use crate::graph::NodeId;
    use crate::law::Law;
    use crate::node::{
        CircularPattern, Cylinder, Extrusion, LinearPattern, Node, Revolution, Union,
    };

    fn cylinder(radius: f64, z_min: f64, z_max: f64) -> Node {
        Node::Cylinder(Cylinder::new(radius, z_min, z_max))
    }

    #[test]
    fn the_order_nodes_were_added_in_and_unreached_nodes_do_not_count() -> Result<(), GraphError> {
        let mut first = Graph::new(Unit::Millimetre);
        let a = first.add(cylinder(1.0, 0.0, 2.0))?;
        let b = first.add(cylinder(3.0, 1.0, 4.0))?;
        let root = first.add(Node::Union(Union::new(vec![a, b])))?;

        let mut second = Graph::new(Unit::Millimetre);
        second.add(cylinder(9.0, 0.0, 1.0))?;
        let b2 = second.add(cylinder(3.0, 1.0, 4.0))?;
        let a2 = second.add(cylinder(1.0, 0.0, 2.0))?;
        let root2 = second.add(Node::Union(Union::new(vec![a2, b2])))?;

        assert_eq!(canonical(&first, root)?, canonical(&second, root2)?);
        assert_eq!(graph_hash(&first, root)?, graph_hash(&second, root2)?);
        Ok(())
    }

    #[test]
    fn alike_nodes_are_written_once() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let a = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let b = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let twice = graph.add(Node::Union(Union::new(vec![a, b])))?;
        let same = graph.add(Node::Union(Union::new(vec![a, a])))?;
        assert_eq!(canonical(&graph, twice)?, canonical(&graph, same)?);
        Ok(())
    }

    #[test]
    fn minus_zero_is_written_as_zero() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let plus = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let minus = graph.add(cylinder(1.0, -0.0, 2.0))?;
        assert_eq!(canonical(&graph, plus)?, canonical(&graph, minus)?);
        Ok(())
    }

    #[test]
    fn one_ulp_or_another_kind_changes_the_hash() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let a = graph.add(cylinder(1.0, 0.0, 2.0))?;
        let b = graph.add(cylinder(f64::from_bits(1.0_f64.to_bits() + 1), 0.0, 2.0))?;
        assert_ne!(graph_hash(&graph, a)?, graph_hash(&graph, b)?);
        let square = vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0]];
        let e = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 2.0)))?;
        let t = graph.add(Node::Revolution(crate::node::Revolution::new(vec![
            [1.0, 0.0],
            [2.0, 0.0],
            [2.0, 1.0],
        ])))?;
        assert_ne!(graph_hash(&graph, e)?, graph_hash(&graph, t)?);
        Ok(())
    }

    #[test]
    fn a_cylinder_is_written_out_so() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let a = graph.add(cylinder(1.0, -0.0, 2.0))?;
        let want = concat!(
            r#"{"format":4,"unit":"mm","nodes":[{"Cylinder":{"radius":{"Number":"0x3ff0000000000000"},"#,
            r#""z_min":{"Number":"0x0000000000000000"},"z_max":{"Number":"0x4000000000000000"}}}]}"#,
        );
        assert_eq!(String::from_utf8_lossy(&canonical(&graph, a)?), want);
        Ok(())
    }

    /// A graph of every kind of node, a node used twice and one not reached.
    fn every_kind() -> Result<(Graph, NodeId), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        graph.add(cylinder(9.0, 0.0, 1.0))?;
        let hub = graph.add(Node::Revolution(Revolution::new(vec![
            [1.0, 0.0],
            [4.0, 0.0],
            [4.0, 2.0],
        ])))?;
        let blade = graph.add(Node::Extrusion(Extrusion::new(
            vec![[4.0, 0.0], [9.0, 0.5], [9.0, 1.0]],
            -0.0,
            3.0,
        )))?;
        let blades = graph.add(Node::CircularPattern(CircularPattern::new(blade, 7)))?;
        let shaft = graph.add(cylinder(1.0, -2.0, 5.0))?;
        let root = graph.add(Node::Union(Union::new(vec![hub, blades, shaft, blades])))?;
        Ok((graph, root))
    }

    fn as_bytes(json: &str) -> Vec<u8> {
        json.as_bytes().to_vec()
    }

    #[test]
    fn a_graph_read_back_writes_the_same_bytes() -> Result<(), GraphError> {
        let (graph, root) = every_kind()?;
        let bytes = canonical(&graph, root)?;
        let (read_back, read_root) = read(&bytes)?;
        assert_eq!(canonical(&read_back, read_root)?, bytes);
        Ok(())
    }

    #[test]
    fn a_serialization_not_canonical_is_read_and_written_canonically() -> Result<(), GraphError> {
        let z = "0x0000000000000000";
        let one = "0x3ff0000000000000";
        let json = format!(
            r#"{{"format":{FORMAT},"unit":"mm","nodes":[{{"Cylinder":{{"radius":{{"Number":"{one}"}},"z_min":{{"Number":"0x8000000000000000"}},"z_max":{{"Number":"{one}"}}}}}},{{"Cylinder":{{"radius":{{"Number":"{one}"}},"z_min":{{"Number":"{z}"}},"z_max":{{"Number":"{one}"}}}}}},{{"Union":{{"operands":[0,1]}}}}]}}"#
        );
        let (graph, root) = read(json.as_bytes())?;
        let mut alike = Graph::new(Unit::Millimetre);
        let a = alike.add(cylinder(1.0, 0.0, 1.0))?;
        let twice = alike.add(Node::Union(Union::new(vec![a, a])))?;
        assert_eq!(canonical(&graph, root)?, canonical(&alike, twice)?);
        Ok(())
    }

    #[test]
    fn what_is_not_the_format_is_refused_by_name() {
        let one = "0x3ff0000000000000";
        let cylinder = |radius: &str| {
            format!(
                r#"{{"Cylinder":{{"radius":{{"Number":"{radius}"}},"z_min":{{"Number":"0x0000000000000000"}},"z_max":{{"Number":"{one}"}}}}}}"#
            )
        };
        let doc = |nodes: &str| {
            as_bytes(&format!(r#"{{"format":{FORMAT},"unit":"mm","nodes":[{nodes}]}}"#))
        };
        let deserialization = |r: Result<(Graph, NodeId), GraphError>| {
            matches!(r, Err(GraphError::Deserialization { .. }))
        };
        assert!(deserialization(read(b"not json")));
        assert!(deserialization(read(&doc(&cylinder("0x3FF0000000000000")))), "upper case");
        assert!(deserialization(read(&doc(&cylinder("0x3ff00000000000")))), "14 digits");
        assert!(deserialization(read(&doc(&cylinder("+x3ff0000000000000")))), "no 0x");
        assert!(deserialization(read(&doc(&cylinder("1.0")))), "a decimal");
        let extra = r#"{"Union":{"operands":[0,0],"extra":1}}"#;
        assert!(
            deserialization(read(&doc(&format!("{},{extra}", cylinder(one))))),
            "an unknown field"
        );
        assert!(
            deserialization(read(&doc(r#"{"Sphere":{"radius":"0x3ff0000000000000"}}"#))),
            "an unknown kind"
        );
        assert!(
            deserialization(read(&doc(
                r#"{"Cylinder":{"radius":{"Number":"0x3ff0000000000000"},"z_min":{"Number":"0x0000000000000000"},"z_max":{"Number":"0x3ff0000000000000"}}}],"root":[0"#
            ))),
            "an unknown top field"
        );
        assert_eq!(
            read(&as_bytes(r#"{"format":2,"nodes":[]}"#)).err(),
            Some(GraphError::UnsupportedFormat { found: 2, supported: FORMAT }),
        );
        assert_eq!(read(&doc("")).err(), Some(GraphError::NoNodes));
    }

    #[test]
    fn every_node_read_is_checked_as_when_added() {
        let doc = |nodes: &str| format!(r#"{{"format":{FORMAT},"unit":"mm","nodes":[{nodes}]}}"#);
        let negative = r#"{"Cylinder":{"radius":{"Number":"0xbff0000000000000"},"z_min":{"Number":"0x0000000000000000"},"z_max":{"Number":"0x3ff0000000000000"}}}"#;
        assert_eq!(
            read(doc(negative).as_bytes()).err(),
            Some(GraphError::InvalidParameter {
                node: NodeId::from_index(0),
                parameter: "radius",
                requirement: Requirement::Positive,
            }),
        );
        let forward =
            r#"{"CircularPattern":{"operand":0,"count":{"Number":"0x4008000000000000"}}}"#;
        assert_eq!(
            read(doc(forward).as_bytes()).err(),
            Some(GraphError::UnknownOperand {
                node: NodeId::from_index(0),
                operand: NodeId::from_index(0)
            }),
        );
    }

    /// A graph of three nodes: an extrusion of four vertices, a pattern of seven, a union.
    fn three_nodes() -> Result<Vec<u8>, GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let square = vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0]];
        let e = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 1.0)))?;
        let p = graph.add(Node::CircularPattern(CircularPattern::new(e, 7)))?;
        let root = graph.add(Node::Union(Union::new(vec![e, p])))?;
        canonical(&graph, root)
    }

    #[test]
    fn each_limit_takes_its_most_and_refuses_one_more() -> Result<(), GraphError> {
        let bytes = three_nodes()?;
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        let at = ReadLimits {
            bytes: bytes.len(),
            nodes: 3,
            list_entries: 4,
            pattern_copies: 7,
            curve_points: 0,
        };
        read_with(&bytes, &at)?;
        let cases = [
            (ReadLimits { bytes: bytes.len() - 1, ..at }, Limit::Bytes, size, size - 1),
            (ReadLimits { nodes: 2, ..at }, Limit::Nodes, 3, 2),
            (ReadLimits { list_entries: 3, ..at }, Limit::ListEntries, 4, 3),
            (ReadLimits { pattern_copies: 6, ..at }, Limit::PatternCopies, 7, 6),
        ];
        for (limits, limit, found, most) in cases {
            assert_eq!(
                read_with(&bytes, &limits).err(),
                Some(GraphError::OverLimit { limit, found, most }),
                "{limit:?}",
            );
        }
        Ok(())
    }

    /// A curve of 256 control points, the default's most, is read; one of 257 is refused
    /// before its node is built, a polyline either way, its points along a circle.
    #[test]
    fn a_curve_s_points_are_held_to_the_limit() -> Result<(), GraphError> {
        let curve = |n: u32| -> Result<Vec<u8>, GraphError> {
            let points = (0..n)
                .map(|k| f64::from(k) * core::f64::consts::TAU / f64::from(n))
                .map(|a| [10.0 + a.cos(), a.sin()])
                .chain([[11.0, 0.0]])
                .collect();
            let mut graph = Graph::new(Unit::Millimetre);
            let root = graph.add(Node::Curve(crate::curve::Curve::polyline(points)))?;
            canonical(&graph, root)
        };
        read(&curve(255)?)?;
        let refused = read(&curve(256)?).err();
        let over = GraphError::OverLimit { limit: Limit::CurvePoints, found: 257, most: 256 };
        assert_eq!(refused, Some(over));
        Ok(())
    }

    /// A curve's and a law's lists are held to the limit a profile's vertices are, each read
    /// at its longest list's length and refused at one less.
    #[test]
    fn a_curve_s_and_a_law_s_lists_are_held_to_the_list_limit() -> Result<(), GraphError> {
        let square = vec![[1.0, 0.0], [2.0, 0.0], [2.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
        let curve = crate::curve::Curve::polyline(square);
        let law = Law::linear(1.0, 2.0);
        let longest = [
            curve.knots().len().max(curve.points().len()),
            law.knots().len().max(law.values().len()),
        ];
        let nodes = [("a curve's lists", Node::Curve(curve)), ("a law's lists", Node::Law(law))];
        for ((what, node), longest) in nodes.into_iter().zip(longest) {
            let mut graph = Graph::new(Unit::Millimetre);
            let root = graph.add(node)?;
            let bytes = canonical(&graph, root)?;
            let at = ReadLimits { list_entries: longest, ..ReadLimits::DEFAULT };
            read_with(&bytes, &at)?;
            let found = u64::try_from(longest).unwrap_or(u64::MAX);
            assert_eq!(
                read_with(&bytes, &ReadLimits { list_entries: longest - 1, ..at }).err(),
                Some(GraphError::OverLimit { limit: Limit::ListEntries, found, most: found - 1 }),
                "{what} at {longest}",
            );
        }
        Ok(())
    }

    /// A linear pattern's copies are held to the limit a circular pattern's are: seven read
    /// at seven, refused at six.
    #[test]
    fn a_linear_pattern_s_copies_are_held_to_the_limit() -> Result<(), GraphError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let c = graph.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 1.0)))?;
        let root = graph.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], 7.0)))?;
        let bytes = canonical(&graph, root)?;
        let at = ReadLimits { pattern_copies: 7, ..ReadLimits::DEFAULT };
        read_with(&bytes, &at)?;
        assert_eq!(
            read_with(&bytes, &ReadLimits { pattern_copies: 6, ..at }).err(),
            Some(GraphError::OverLimit { limit: Limit::PatternCopies, found: 7, most: 6 }),
        );
        Ok(())
    }

    #[test]
    fn read_takes_the_default_limits() {
        let mut big = vec![b' '; ReadLimits::DEFAULT.bytes + 1];
        big.splice(0..2, *b"{}");
        let most = u64::try_from(ReadLimits::DEFAULT.bytes).unwrap_or(u64::MAX);
        assert_eq!(
            read(&big).err(),
            Some(GraphError::OverLimit { limit: Limit::Bytes, found: most + 1, most }),
        );
    }

    /// Nesting a parser descends into, deeper than any graph's: refused, not overflowing the
    /// stack.
    #[test]
    fn deep_nesting_is_refused() {
        for open in [b"[", b"{"] {
            let deep = open.repeat(1_000_000);
            assert!(matches!(read(&deep), Err(GraphError::Deserialization { .. })));
        }
        let nested = format!(r#"{{"format":2,"nodes":{}"#, "[".repeat(100_000));
        assert!(matches!(read(nested.as_bytes()), Err(GraphError::Deserialization { .. })));
    }
}
