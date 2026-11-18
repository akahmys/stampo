//! The node kinds of a shape graph (ARCHITECTURE.md §4.1).

use crate::curve::Curve;
use crate::error::{GraphError, Requirement};
use crate::graph::NodeId;
use crate::law::Law;
use crate::scalar::{Formula, Parameter, Value};
use crate::template::Composite;

/// What a node's values come to: a number as it is, a scalar node as the graph found it.
pub(crate) type Numbers<'a> = &'a dyn Fn(Value) -> Result<f64, GraphError>;

/// What a node makes, so what may refer to it (ADR-0012).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A solid, with a signed distance.
    Solid,
    /// A plane curve.
    Curve,
    /// A law: a value along a parameter.
    Law,
    /// A map from a surface's coordinates into space.
    Map,
    /// A curve in space.
    Path,
    /// A number: a parameter or a formula.
    Scalar,
    /// A surface in space.
    Surface,
}

/// A node of a shape graph. The set of kinds is closed, so that a new kind breaks every
/// `match` that does not handle it (ADR-0012).
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// A solid cylinder on the z axis.
    Cylinder(Cylinder),
    /// The union of other nodes' solids.
    Union(Union),
    /// A closed polygon in the xy plane, extruded along z.
    Extrusion(Extrusion),
    /// A closed polygon in the (ρ, z) half-plane, turned a full turn about the z axis.
    Revolution(Revolution),
    /// Copies of another node's solid, turned about the z axis.
    CircularPattern(CircularPattern),
    /// A solid's copies in a row, each moved one step on.
    LinearPattern(LinearPattern),
    /// A plane NURBS curve.
    Curve(Curve),
    /// A scalar NURBS of a parameter, a law.
    Law(Law),
    /// The conformal map of meridional coordinates (m′, θ) about a meridian curve.
    MeridionalMap(MeridionalMap),
    /// A plane curve read as (m′, θ) and carried into space by a meridional map.
    OnMap(OnMap),
    /// The ruled surface between two paths.
    Ruled(Ruled),
    /// A surface thickened by a law into a solid.
    Thickening(Thickening),
    /// A design variable.
    Parameter(Parameter),
    /// A named expression of other scalars.
    Formula(Formula),
    /// A template's subgraph, as one node.
    Composite(Composite),
    /// One solid with another taken out.
    Difference(Difference),
    /// What two solids have in common.
    Intersection(Intersection),
    /// A solid scaled, mirrored, turned and moved, in that order.
    Transform(Transform),
    /// A plane profile turned about z through an angle, moved and scaled as it turns.
    Scroll(Scroll),
    /// A sheet of a triply periodic minimal surface, cut by a solid (ADR-0033).
    Tpms(Tpms),
    /// Two solids joined smoothly by a radius, the rolling ball's (ADR-0035).
    Blend(Blend),
    /// A solid hollowed to a wall of a thickness, closed (ADR-0036).
    Shell(Shell),
}

impl Node {
    /// Checks the node's parameters, naming it by `id` in the error.
    /// Its values are checked as `number` finds them.
    pub(crate) fn check(&self, id: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        check_operands(id, &self.operands())?;
        match self {
            Self::Cylinder(cylinder) => cylinder.check(id, number),
            Self::Union(union) => union.check(id),
            Self::Extrusion(extrusion) => extrusion.check(id, number),
            Self::Revolution(revolution) => revolution.check(id),
            Self::CircularPattern(pattern) => pattern.check(id, number),
            Self::LinearPattern(pattern) => pattern.check(id, number),
            Self::Transform(transform) => transform.check(id, number),
            Self::Parameter(parameter) => parameter.check(id),
            Self::Formula(formula) => formula.check(id),
            Self::Composite(composite) => composite.check(id),
            Self::Difference(_) | Self::Intersection(_) => Ok(()),
            Self::Scroll(scroll) => scroll.check(id, number),
            Self::Tpms(tpms) => tpms.check(id, number),
            Self::Blend(blend) => blend.check(id, number),
            Self::Shell(shell) => shell.check(id, number),
            Self::Curve(curve) => curve.check(id),
            Self::Law(law) => law.check(id),
            Self::MeridionalMap(map) => check_operands(id, &map.meridian),
            Self::OnMap(on) => check_operands(id, &on.operands),
            Self::Ruled(ruled) => check_operands(id, &ruled.operands),
            Self::Thickening(thickening) => thickening.check(id, number),
        }
    }

    /// A scalar's name; none for another kind.
    #[must_use]
    pub fn scalar_name(&self) -> Option<&str> {
        match self {
            Self::Parameter(parameter) => Some(parameter.name()),
            Self::Formula(formula) => Some(formula.name()),
            Self::Cylinder(_)
            | Self::Union(_)
            | Self::Extrusion(_)
            | Self::Revolution(_)
            | Self::CircularPattern(_)
            | Self::Curve(_)
            | Self::Law(_)
            | Self::MeridionalMap(_)
            | Self::OnMap(_)
            | Self::Ruled(_)
            | Self::Thickening(_)
            | Self::Composite(_)
            | Self::Difference(_)
            | Self::Intersection(_)
            | Self::Transform(_)
            | Self::LinearPattern(_)
            | Self::Scroll(_)
            | Self::Tpms(_)
            | Self::Blend(_)
            | Self::Shell(_) => None,
        }
    }

    /// Whether the node has a B-rep, in principle if not yet built: false for an SDF-only
    /// node, whose graphs are [`SdfOnly`](crate::SdfOnly) (ADR-0013).
    #[must_use]
    pub const fn has_brep(&self) -> bool {
        match self {
            Self::Cylinder(_)
            | Self::Union(_)
            | Self::Extrusion(_)
            | Self::Revolution(_)
            | Self::CircularPattern(_)
            | Self::Curve(_)
            | Self::Law(_)
            | Self::MeridionalMap(_)
            | Self::OnMap(_)
            | Self::Ruled(_)
            | Self::Thickening(_)
            | Self::Parameter(_)
            | Self::Formula(_)
            | Self::Composite(_)
            | Self::Difference(_)
            | Self::Intersection(_)
            | Self::Transform(_)
            | Self::LinearPattern(_)
            | Self::Scroll(_) => true,
            Self::Tpms(_) | Self::Blend(_) | Self::Shell(_) => false,
        }
    }

    /// What the node makes.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self {
            Self::Cylinder(_)
            | Self::Union(_)
            | Self::Extrusion(_)
            | Self::Revolution(_)
            | Self::CircularPattern(_)
            | Self::Thickening(_)
            | Self::Composite(_)
            | Self::Difference(_)
            | Self::Intersection(_)
            | Self::Transform(_)
            | Self::LinearPattern(_)
            | Self::Scroll(_)
            | Self::Tpms(_)
            | Self::Blend(_)
            | Self::Shell(_) => Kind::Solid,
            Self::Curve(_) => Kind::Curve,
            Self::Law(_) => Kind::Law,
            Self::MeridionalMap(_) => Kind::Map,
            Self::OnMap(_) => Kind::Path,
            Self::Ruled(_) => Kind::Surface,
            Self::Parameter(_) | Self::Formula(_) => Kind::Scalar,
        }
    }

    /// What the node's operand at `place`, in [`Node::operands`]' order, must make: its
    /// structural operands come first, then the scalars its values refer to.
    #[must_use]
    pub const fn operand_kind(&self, place: usize) -> Kind {
        match self {
            Self::Extrusion(Extrusion { profile: Profile::Curve(_), .. }) if place == 0 => {
                Kind::Curve
            }
            Self::CircularPattern(_)
            | Self::LinearPattern(_)
            | Self::Tpms(_)
            | Self::Shell(_)
            | Self::Transform(_)
                if place == 0 =>
            {
                Kind::Solid
            }
            Self::Blend(_) if place < 2 => Kind::Solid,
            Self::Scroll(s) => s.operand_kind(place),
            Self::Composite(c) if place + 1 == c.operands().len() => Kind::Solid,
            Self::Thickening(_) if place >= 2 => Kind::Scalar,
            Self::Cylinder(_)
            | Self::Extrusion(_)
            | Self::CircularPattern(_)
            | Self::Formula(_)
            | Self::Parameter(_)
            | Self::Composite(_)
            | Self::Transform(_)
            | Self::LinearPattern(_)
            | Self::Tpms(_)
            | Self::Blend(_)
            | Self::Shell(_) => Kind::Scalar,
            Self::Revolution(_) | Self::MeridionalMap(_) => Kind::Curve,
            Self::Ruled(_) => Kind::Path,
            Self::Thickening(_) => {
                if place == 0 {
                    Kind::Surface
                } else {
                    Kind::Law
                }
            }
            Self::OnMap(_) => {
                if place == 0 {
                    Kind::Map
                } else {
                    Kind::Curve
                }
            }
            Self::Union(_)
            | Self::Curve(_)
            | Self::Law(_)
            | Self::Difference(_)
            | Self::Intersection(_) => Kind::Solid,
        }
    }

    /// Checks that a thickening's law and a scroll's scale keep above zero by every control
    /// value's doing so: with its weights positive, a law lies within its control values'
    /// range (ADR-0012, amended 2026-11-10).
    fn check_laws<'g>(
        &self,
        id: NodeId,
        get: &impl Fn(NodeId) -> Option<&'g Node>,
    ) -> Result<(), GraphError> {
        let positive = |law: NodeId, parameter| match get(law) {
            Some(Self::Law(law)) if !law.values().iter().all(|v| *v > 0.0) => {
                Err(GraphError::InvalidParameter {
                    node: id,
                    parameter,
                    requirement: Requirement::Positive,
                })
            }
            Some(_) | None => Ok(()),
        };
        if let Self::Thickening(thickening) = self {
            positive(thickening.law(), "law")?;
        }
        if let Self::Scroll(scroll) = self {
            positive(scroll.scale(), "scale")?;
        }
        Ok(())
    }

    /// Checks what the node asks of its operands beyond their kind: a profile's curve is
    /// closed, and, turned about z, keeps to ρ ≥ 0 and meets the axis only along one run of
    /// its spans (ADR-0012, amended 2026-11-09); a meridian keeps off the axis, every control
    /// point's ρ above zero; a thickening's law and a scroll's scale keep above zero, every
    /// control value above zero (ADR-0012, amended 2026-11-10).
    pub(crate) fn check_operands<'g>(
        &self,
        id: NodeId,
        get: impl Fn(NodeId) -> Option<&'g Node>,
    ) -> Result<(), GraphError> {
        self.check_laws(id, &get)?;
        let (curve, turned, closed) = match self {
            Self::Extrusion(Extrusion { profile: Profile::Curve(c), .. })
            | Self::Scroll(Scroll { profile: Profile::Curve(c), .. }) => (*c, false, true),
            Self::Revolution(Revolution { profile: Profile::Curve(c) }) => (*c, true, true),
            Self::MeridionalMap(MeridionalMap { meridian: [c] }) => (*c, true, false),
            Self::Cylinder(_)
            | Self::Union(_)
            | Self::Extrusion(_)
            | Self::Revolution(_)
            | Self::CircularPattern(_)
            | Self::Curve(_)
            | Self::Law(_)
            | Self::OnMap(_)
            | Self::Ruled(_)
            | Self::Thickening(_)
            | Self::Parameter(_)
            | Self::Formula(_)
            | Self::Difference(_)
            | Self::Intersection(_)
            | Self::Transform(_)
            | Self::LinearPattern(_)
            | Self::Scroll(_)
            | Self::Tpms(_)
            | Self::Blend(_)
            | Self::Shell(_) => return Ok(()),
            Self::Composite(composite) => {
                for operand in composite.parameters() {
                    if !matches!(get(*operand), Some(Self::Parameter(_))) {
                        return Err(GraphError::NotAParameter { node: id, operand: *operand });
                    }
                }
                return Ok(());
            }
        };
        let Some(Self::Curve(c)) = get(curve) else {
            return Err(GraphError::UnknownOperand { node: id, operand: curve });
        };
        if closed && !c.is_closed() {
            return Err(GraphError::OpenProfile { node: id, operand: curve });
        }
        if turned { turned_curve(id, curve, c, closed) } else { Ok(()) }
    }

    /// The nodes this node refers to, in its order.
    #[must_use]
    pub fn operands(&self) -> Vec<NodeId> {
        let mut out: Vec<NodeId> = match self {
            Self::Extrusion(Extrusion { profile: Profile::Curve(curve), .. })
            | Self::Revolution(Revolution { profile: Profile::Curve(curve) }) => vec![*curve],
            Self::Cylinder(_)
            | Self::Extrusion(_)
            | Self::Revolution(_)
            | Self::Curve(_)
            | Self::Law(_)
            | Self::Parameter(_) => Vec::new(),
            Self::Union(union) => union.operands().to_vec(),
            Self::CircularPattern(pattern) => pattern.operand.to_vec(),
            Self::Transform(transform) => transform.operand.to_vec(),
            Self::LinearPattern(pattern) => pattern.operand.to_vec(),
            Self::MeridionalMap(map) => map.meridian.to_vec(),
            Self::OnMap(on) => on.operands.to_vec(),
            Self::Ruled(ruled) => ruled.operands.to_vec(),
            Self::Thickening(thickening) => thickening.operands.to_vec(),
            Self::Formula(formula) => formula.operands().to_vec(),
            Self::Composite(composite) => composite.operands().to_vec(),
            Self::Difference(difference) => difference.operands.to_vec(),
            Self::Intersection(intersection) => intersection.operands.to_vec(),
            Self::Tpms(tpms) => tpms.body.to_vec(),
            Self::Blend(blend) => blend.operands.to_vec(),
            Self::Shell(shell) => shell.operand.to_vec(),
            Self::Scroll(scroll) => {
                let mut out = match scroll.profile {
                    Profile::Curve(c) => vec![c],
                    Profile::Polygon(_) => Vec::new(),
                };
                out.extend(scroll.laws);
                out
            }
        };
        out.extend(self.value_operands());
        out
    }

    /// The scalars this node's values refer to, in its order.
    fn value_operands(&self) -> Vec<NodeId> {
        let scalars = |values: &[Value]| values.iter().filter_map(|v| v.scalar()).collect();
        match self {
            Self::Cylinder(c) => scalars(&[c.radius, c.z_min, c.z_max]),
            Self::Extrusion(e) => scalars(&[e.z_min, e.z_max]),
            Self::CircularPattern(p) => scalars(&[p.count]),
            Self::Transform(t) => scalars(&t.values()),
            Self::LinearPattern(p) => {
                let [x, y, z] = p.step;
                scalars(&[x, y, z, p.count])
            }
            Self::Thickening(t) => scalars(&[t.lipschitz]),
            Self::Scroll(s) => scalars(&[s.centre_z, s.from, s.to, s.lipschitz]),
            Self::Tpms(t) => scalars(&[t.period, t.thickness]),
            Self::Blend(b) => scalars(&[b.radius]),
            Self::Shell(s) => scalars(&[s.thickness]),
            Self::Union(_)
            | Self::Revolution(_)
            | Self::Curve(_)
            | Self::Law(_)
            | Self::MeridionalMap(_)
            | Self::OnMap(_)
            | Self::Ruled(_)
            | Self::Parameter(_)
            | Self::Formula(_)
            | Self::Composite(_)
            | Self::Difference(_)
            | Self::Intersection(_) => Vec::new(),
        }
    }
}

/// A surface thickened into a solid: its field is φ = d − τ(t*)/2, d the distance to the
/// surface, t* its nearest point's t and τ the law, so the solid is τ thick about the
/// surface. φ may change faster than the distance (ADR-0028): the thickening declares how
/// much faster at most, its Lipschitz constant, at least 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Thickening {
    operands: [NodeId; 2],
    lipschitz: Value,
}

impl Thickening {
    /// The surface node `surface` thickened by the law node `law`, its field changing at
    /// most `lipschitz` times as fast as the distance, not yet checked.
    #[must_use]
    pub fn new(surface: NodeId, law: NodeId, lipschitz: impl Into<Value>) -> Self {
        Self { operands: [surface, law], lipschitz: lipschitz.into() }
    }

    /// The surface's node.
    #[must_use]
    pub const fn surface(&self) -> NodeId {
        let [surface, _] = self.operands;
        surface
    }

    /// The law's node, the thickness along the surface's t.
    #[must_use]
    pub const fn law(&self) -> NodeId {
        let [_, law] = self.operands;
        law
    }

    /// The declared Lipschitz constant.
    #[must_use]
    pub const fn lipschitz(&self) -> Value {
        self.lipschitz
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid = |requirement| GraphError::InvalidParameter {
            node,
            parameter: "lipschitz",
            requirement,
        };
        let lipschitz = number(self.lipschitz)?;
        if !lipschitz.is_finite() {
            return Err(invalid(Requirement::Finite));
        }
        if lipschitz < 1.0 {
            return Err(invalid(Requirement::AtLeastOne));
        }
        check_operands(node, &self.operands)
    }
}

/// The ruled surface between two paths: its point at (s, t), both in [0, 1], is
/// (1 − s)·A(t) + s·B(t), each path's parameter running over its domain as t runs from 0 to
/// 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruled {
    operands: [NodeId; 2],
}

impl Ruled {
    /// The surface from the path node `from` to the path node `to`, not yet checked.
    #[must_use]
    pub const fn new(from: NodeId, to: NodeId) -> Self {
        Self { operands: [from, to] }
    }

    /// The path at s = 0.
    #[must_use]
    pub const fn from(&self) -> NodeId {
        let [from, _] = self.operands;
        from
    }

    /// The path at s = 1.
    #[must_use]
    pub const fn to(&self) -> NodeId {
        let [_, to] = self.operands;
        to
    }
}

/// A plane curve read as meridional coordinates (m′, θ), carried into space by a
/// meridional map: its point at t goes where the map sends (m′, θ), m′ clamped to the
/// meridian's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnMap {
    operands: [NodeId; 2],
}

impl OnMap {
    /// The curve node `curve` on the map node `map`, not yet checked.
    #[must_use]
    pub const fn new(map: NodeId, curve: NodeId) -> Self {
        Self { operands: [map, curve] }
    }

    /// The map's node.
    #[must_use]
    pub const fn map(&self) -> NodeId {
        let [map, _] = self.operands;
        map
    }

    /// The curve's node, in (m′, θ).
    #[must_use]
    pub const fn curve(&self) -> NodeId {
        let [_, curve] = self.operands;
        curve
    }
}

/// The conformal map of meridional coordinates (m′, θ) into space about a meridian, a
/// curve in the (ρ, z) half-plane, every control point's ρ above zero: m′ is the meridian's
/// length divided by ρ, dm′ = dm/ρ, from its start, and θ the angle about z. A point
/// (m′, θ) goes to the meridian's point at m′ turned by θ about z.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeridionalMap {
    meridian: [NodeId; 1],
}

impl MeridionalMap {
    /// The map about the curve node `meridian`, not yet checked.
    #[must_use]
    pub const fn new(meridian: NodeId) -> Self {
        Self { meridian: [meridian] }
    }

    /// The meridian's node.
    #[must_use]
    pub const fn meridian(&self) -> NodeId {
        let [meridian] = self.meridian;
        meridian
    }
}

/// A closed profile in a local plane, turned about the z axis from the angle `from` to `to`,
/// anticlockwise seen from +z, at most a full turn, moved and scaled as it turns: at the
/// angle's fraction t of the way, the profile's point p lies in the (ρ, z) half-plane at
/// (ρc(t), zc) + s(t)·p, ρc and s laws over t (each law's domain taken as t's [0, 1]).
/// Its field (ARCHITECTURE.md §4.1) may change faster than the distance, so it declares a
/// Lipschitz constant, at least 1 (ADR-0028). That the profile keeps off the axis is not
/// checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Scroll {
    profile: Profile,
    /// The laws of ρc and of s.
    laws: [NodeId; 2],
    centre_z: Value,
    from: Value,
    to: Value,
    lipschitz: Value,
}

impl Scroll {
    /// The scroll of `profile`, its centre's ρ by the law node `centre_rho` and its scale by
    /// the law node `scale`, its centre at `centre_z`, from the angle `from` to `to`, its
    /// field changing at most `lipschitz` times as fast as the distance; not yet checked.
    #[must_use]
    pub fn new(
        profile: Profile,
        [centre_rho, scale]: [NodeId; 2],
        centre_z: impl Into<Value>,
        [from, to]: [Value; 2],
        lipschitz: impl Into<Value>,
    ) -> Self {
        Self {
            profile,
            laws: [centre_rho, scale],
            centre_z: centre_z.into(),
            from,
            to,
            lipschitz: lipschitz.into(),
        }
    }

    /// The profile, in its local plane.
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    /// The law of the centre's ρ.
    #[must_use]
    pub const fn centre_rho(&self) -> NodeId {
        let [rho, _] = self.laws;
        rho
    }

    /// The law of the scale.
    #[must_use]
    pub const fn scale(&self) -> NodeId {
        let [_, scale] = self.laws;
        scale
    }

    /// The centre's z.
    #[must_use]
    pub const fn centre_z(&self) -> Value {
        self.centre_z
    }

    /// The angles it turns from and to.
    #[must_use]
    pub const fn angles(&self) -> [Value; 2] {
        [self.from, self.to]
    }

    /// The declared Lipschitz constant.
    #[must_use]
    pub const fn lipschitz(&self) -> Value {
        self.lipschitz
    }

    const fn operand_kind(&self, place: usize) -> Kind {
        let curves = if matches!(self.profile, Profile::Curve(_)) { 1 } else { 0 };
        if place < curves {
            Kind::Curve
        } else if place < curves + 2 {
            Kind::Law
        } else {
            Kind::Scalar
        }
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        if let Profile::Polygon(polygon) = &self.profile {
            check_profile(node, polygon)?;
        }
        let invalid =
            |parameter, requirement| GraphError::InvalidParameter { node, parameter, requirement };
        let [z, from, to, lipschitz] =
            [self.centre_z, self.from, self.to, self.lipschitz].map(number);
        let (z, from, to, lipschitz) = (z?, from?, to?, lipschitz?);
        for (parameter, value) in
            [("centre_z", z), ("from", from), ("to", to), ("lipschitz", lipschitz)]
        {
            if !value.is_finite() {
                return Err(invalid(parameter, Requirement::Finite));
            }
        }
        if from >= to {
            return Err(GraphError::EmptyRange { node, lower: "from", upper: "to" });
        }
        if to - from > core::f64::consts::TAU {
            return Err(invalid("to", Requirement::AtMostATurn));
        }
        if lipschitz < 1.0 {
            return Err(invalid("lipschitz", Requirement::AtLeastOne));
        }
        Ok(())
    }
}

/// Which triply periodic minimal surface a [`Tpms`] is a sheet of: its field f at
/// q = 2π p / period, whose zero set is the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TpmsKind {
    /// Schoen's gyroid: sin qx cos qy + sin qy cos qz + sin qz cos qx.
    Gyroid,
    /// Schwarz's P surface: cos qx + cos qy + cos qz.
    SchwarzP,
    /// Schwarz's D surface, the diamond: sin qx sin qy sin qz + sin qx cos qy cos qz
    /// + cos qx sin qy cos qz + cos qx cos qy sin qz.
    Diamond,
}

/// A sheet `thickness` thick about a triply periodic minimal surface of `period`, its
/// lattice on the origin, cut by the solid `body`: its signed distance the larger of
/// `body`'s and the sheet's, the distance to the surface less half the thickness
/// (ADR-0033). Its parameters are checked as their values come to: finite and positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Tpms {
    kind: TpmsKind,
    body: [NodeId; 1],
    period: Value,
    thickness: Value,
}

impl Tpms {
    /// A sheet of `kind`, of `period` and `thickness`, cut by `body`; not yet checked.
    #[must_use]
    pub fn new(
        kind: TpmsKind,
        body: NodeId,
        period: impl Into<Value>,
        thickness: impl Into<Value>,
    ) -> Self {
        Self { kind, body: [body], period: period.into(), thickness: thickness.into() }
    }

    /// The surface.
    #[must_use]
    pub const fn kind(&self) -> TpmsKind {
        self.kind
    }

    /// The solid that cuts the sheet.
    #[must_use]
    pub const fn body(&self) -> NodeId {
        let [body] = self.body;
        body
    }

    /// The period, along each axis.
    #[must_use]
    pub const fn period(&self) -> Value {
        self.period
    }

    /// The sheet's thickness.
    #[must_use]
    pub const fn thickness(&self) -> Value {
        self.thickness
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid =
            |parameter, requirement| GraphError::InvalidParameter { node, parameter, requirement };
        for (parameter, value) in [("period", self.period), ("thickness", self.thickness)] {
            let value = number(value)?;
            if !value.is_finite() {
                return Err(invalid(parameter, Requirement::Finite));
            }
            if value <= 0.0 {
                return Err(invalid(parameter, Requirement::Positive));
            }
        }
        Ok(())
    }
}

/// A solid hollowed to a closed wall `thickness` thick: the solid less its inward offset by
/// the thickness, the offset's values the distance to the solid's surface as meshed
/// (ADR-0036). It has no B-rep. Its thickness is checked as its value comes to: finite and
/// positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    operand: [NodeId; 1],
    thickness: Value,
}

impl Shell {
    /// The most shells along one path through a graph: each costs its solid's mesh, search
    /// and budget again, and a seventeenth would add no wall of use (ADR-0024).
    pub const MOST_NESTED: u32 = 16;

    /// `operand` hollowed to a wall of `thickness`; not yet checked.
    #[must_use]
    pub fn new(operand: NodeId, thickness: impl Into<Value>) -> Self {
        Self { operand: [operand], thickness: thickness.into() }
    }

    /// The solid hollowed.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// The wall's thickness.
    #[must_use]
    pub const fn thickness(&self) -> Value {
        self.thickness
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid = |requirement| GraphError::InvalidParameter {
            node,
            parameter: "thickness",
            requirement,
        };
        let thickness = number(self.thickness)?;
        if !thickness.is_finite() {
            return Err(invalid(Requirement::Finite));
        }
        if thickness <= 0.0 {
            return Err(invalid(Requirement::Positive));
        }
        Ok(())
    }
}

/// How a [`Blend`] joins its two solids, as the hard Booleans do but smoothly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendOperation {
    /// The union: the smooth minimum of the two distances.
    Union,
    /// The first with the second taken out: the smooth maximum of the first and the
    /// negation of the second.
    Difference,
    /// What the two have in common: the smooth maximum.
    Intersection,
}

/// Two solids `a` and `b` joined by `operation`, smoothly, by the rolling ball of `radius`:
/// for the union, max(r, min(a, b)) − |(max(r − a, 0), max(r − b, 0))|, whose zero set
/// between two planes is the circle of radius r tangent to both; the difference and the
/// intersection by the same of negated distances (ADR-0035). It has no B-rep. Its radius is
/// checked as its value comes to: finite and positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Blend {
    operation: BlendOperation,
    operands: [NodeId; 2],
    radius: Value,
}

impl Blend {
    /// `a` and `b` joined by `operation` with the rolling ball of `radius`; not yet checked.
    #[must_use]
    pub fn new(operation: BlendOperation, a: NodeId, b: NodeId, radius: impl Into<Value>) -> Self {
        Self { operation, operands: [a, b], radius: radius.into() }
    }

    /// How the two are joined.
    #[must_use]
    pub const fn operation(&self) -> BlendOperation {
        self.operation
    }

    /// The two solids, in their order: where both are as near, the first is the source.
    #[must_use]
    pub const fn operands(&self) -> [NodeId; 2] {
        self.operands
    }

    /// The rolling ball's radius.
    #[must_use]
    pub const fn radius(&self) -> Value {
        self.radius
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid =
            |requirement| GraphError::InvalidParameter { node, parameter: "radius", requirement };
        let radius = number(self.radius)?;
        if !radius.is_finite() {
            return Err(invalid(Requirement::Finite));
        }
        if radius <= 0.0 {
            return Err(invalid(Requirement::Positive));
        }
        Ok(())
    }
}

/// The solid `from` with the solid `minus` taken out: its signed distance the larger of
/// `from`'s and the negation of `minus`'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    operands: [NodeId; 2],
}

impl Difference {
    /// `from` less `minus`, not yet checked.
    #[must_use]
    pub const fn new(from: NodeId, minus: NodeId) -> Self {
        Self { operands: [from, minus] }
    }

    /// The solid taken from.
    #[must_use]
    pub const fn from(&self) -> NodeId {
        let [from, _] = self.operands;
        from
    }

    /// The solid taken out.
    #[must_use]
    pub const fn minus(&self) -> NodeId {
        let [_, minus] = self.operands;
        minus
    }
}

/// What the solids `a` and `b` have in common: its signed distance the larger of theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intersection {
    operands: [NodeId; 2],
}

impl Intersection {
    /// What `a` and `b` have in common, not yet checked.
    #[must_use]
    pub const fn new(a: NodeId, b: NodeId) -> Self {
        Self { operands: [a, b] }
    }

    /// The two solids, in their order: where both are as near, the first is the source.
    #[must_use]
    pub const fn operands(&self) -> [NodeId; 2] {
        self.operands
    }
}

/// A solid cylinder whose axis is the z axis, from `z_min` to `z_max`.
///
/// Its parameters are checked, as their values come to, when it is added to a
/// [`Graph`](crate::Graph): all finite, the radius positive and `z_min < z_max`.
#[derive(Debug, Clone, PartialEq)]
pub struct Cylinder {
    radius: Value,
    z_min: Value,
    z_max: Value,
}

impl Cylinder {
    /// A cylinder of `radius` from `z_min` to `z_max`, not yet checked.
    #[must_use]
    pub fn new(radius: impl Into<Value>, z_min: impl Into<Value>, z_max: impl Into<Value>) -> Self {
        Self { radius: radius.into(), z_min: z_min.into(), z_max: z_max.into() }
    }

    /// The radius.
    #[must_use]
    pub const fn radius(&self) -> Value {
        self.radius
    }

    /// The lower end in z.
    #[must_use]
    pub const fn z_min(&self) -> Value {
        self.z_min
    }

    /// The upper end in z.
    #[must_use]
    pub const fn z_max(&self) -> Value {
        self.z_max
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid =
            |parameter, requirement| GraphError::InvalidParameter { node, parameter, requirement };
        let (radius, z_min, z_max) =
            (number(self.radius)?, number(self.z_min)?, number(self.z_max)?);
        for (parameter, value) in [("radius", radius), ("z_min", z_min), ("z_max", z_max)] {
            if !value.is_finite() {
                return Err(invalid(parameter, Requirement::Finite));
            }
        }
        if radius <= 0.0 {
            return Err(invalid("radius", Requirement::Positive));
        }
        check_z_range(node, z_min, z_max)
    }
}

/// Refuses an empty range in z.
fn check_z_range(node: NodeId, z_min: f64, z_max: f64) -> Result<(), GraphError> {
    if z_min >= z_max {
        return Err(GraphError::EmptyRange { node, lower: "z_min", upper: "z_max" });
    }
    Ok(())
}

/// The union of the solids of its operands, two or more nodes added before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Union {
    operands: Vec<NodeId>,
}

impl Union {
    /// The fewest operands a union takes.
    pub const MIN_OPERANDS: usize = 2;

    /// The union of `operands`, not yet checked.
    #[must_use]
    pub const fn new(operands: Vec<NodeId>) -> Self {
        Self { operands }
    }

    /// Its operands, in order.
    #[must_use]
    pub fn operands(&self) -> &[NodeId] {
        &self.operands
    }

    fn check(&self, node: NodeId) -> Result<(), GraphError> {
        let count = self.operands.len();
        if count < Self::MIN_OPERANDS {
            return Err(GraphError::TooFewOperands { node, count, minimum: Self::MIN_OPERANDS });
        }
        check_operands(node, &self.operands)
    }
}

/// Refuses an operand not added before `node`: ids are given in the order nodes are added,
/// so one below `node` is in the graph.
fn check_operands(node: NodeId, operands: &[NodeId]) -> Result<(), GraphError> {
    match operands.iter().find(|operand| **operand >= node) {
        Some(operand) => Err(GraphError::UnknownOperand { node, operand: *operand }),
        None => Ok(()),
    }
}

/// A closed polygon in the xy plane, its last vertex joined to its first, extruded along z
/// from `z_min` to `z_max`.
///
/// Inside is decided by the even-odd rule, and the distance is to the nearest edge: the
/// signed distance is exact for a polygon that does not cross itself, which is not
/// checked (ARCHITECTURE.md §4.1).
#[derive(Debug, Clone, PartialEq)]
pub struct Extrusion {
    profile: Profile,
    z_min: Value,
    z_max: Value,
}

/// A profile: a closed polygon held by its node, or a closed curve node it refers to.
#[derive(Debug, Clone, PartialEq)]
pub enum Profile {
    /// A closed polygon, its last vertex joined to its first.
    Polygon(Vec<[f64; 2]>),
    /// A curve node, closed: its knots clamped at both ends, its first and last control
    /// points equal.
    Curve(NodeId),
}

impl Extrusion {
    /// The extrusion of the polygon `profile` from `z_min` to `z_max`, not yet checked.
    #[must_use]
    pub fn new(profile: Vec<[f64; 2]>, z_min: impl Into<Value>, z_max: impl Into<Value>) -> Self {
        Self { profile: Profile::Polygon(profile), z_min: z_min.into(), z_max: z_max.into() }
    }

    /// The extrusion of `profile` from `z_min` to `z_max`, not yet checked.
    #[must_use]
    pub fn of(profile: Profile, z_min: impl Into<Value>, z_max: impl Into<Value>) -> Self {
        Self { profile, z_min: z_min.into(), z_max: z_max.into() }
    }

    /// The profile.
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    /// The lower end in z.
    #[must_use]
    pub const fn z_min(&self) -> Value {
        self.z_min
    }

    /// The upper end in z.
    #[must_use]
    pub const fn z_max(&self) -> Value {
        self.z_max
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        if let Profile::Polygon(polygon) = &self.profile {
            check_profile(node, polygon)?;
        }
        let (z_min, z_max) = (number(self.z_min)?, number(self.z_max)?);
        for (parameter, value) in [("z_min", z_min), ("z_max", z_max)] {
            if !value.is_finite() {
                return Err(GraphError::InvalidParameter {
                    node,
                    parameter,
                    requirement: Requirement::Finite,
                });
            }
        }
        check_z_range(node, z_min, z_max)
    }
}

/// The fewest vertices a profile takes.
pub const MIN_PROFILE_VERTICES: usize = 3;

/// Refuses a profile of fewer than three vertices, with a coordinate not finite, with an
/// edge of length zero, the last edge joining the last vertex to the first, or crossing
/// itself ([`crosses`](crate::crosses)).
fn check_profile(node: NodeId, profile: &[[f64; 2]]) -> Result<(), GraphError> {
    let count = profile.len();
    if count < MIN_PROFILE_VERTICES {
        return Err(GraphError::TooFewVertices { node, count, minimum: MIN_PROFILE_VERTICES });
    }
    if !profile.iter().flatten().all(|c| c.is_finite()) {
        return Err(GraphError::InvalidParameter {
            node,
            parameter: "profile",
            requirement: Requirement::Finite,
        });
    }
    for (edge, (a, b)) in profile.iter().zip(profile.iter().cycle().skip(1)).enumerate() {
        if (b[0] - a[0]).abs() + (b[1] - a[1]).abs() <= 0.0 {
            return Err(GraphError::ZeroLengthEdge { node, edge });
        }
    }
    if crate::crosses(profile) {
        return Err(GraphError::Crossing { node });
    }
    Ok(())
}

/// `count` copies of its operand's solid, the k-th turned about the z axis by 2πk/`count`,
/// anticlockwise seen from +z. One copy is the operand itself.
#[derive(Debug, Clone, PartialEq)]
pub struct CircularPattern {
    operand: [NodeId; 1],
    count: Value,
}

impl CircularPattern {
    /// `count` copies of `operand`, not yet checked.
    #[must_use]
    pub fn new(operand: NodeId, count: u32) -> Self {
        Self::of(operand, f64::from(count))
    }

    /// As many copies of `operand` as `count` comes to, not yet checked: a whole number, one
    /// or more.
    #[must_use]
    pub fn of(operand: NodeId, count: impl Into<Value>) -> Self {
        Self { operand: [operand], count: count.into() }
    }

    /// The node copied.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// How many copies, as a value.
    #[must_use]
    pub const fn count(&self) -> Value {
        self.count
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        copies(node, number(self.count)?)?;
        check_operands(node, &self.operand)
    }
}

/// Its operand's solid scaled about the origin by `scale`, mirrored in the plane through the
/// origin normal to `mirror` if there is one, turned about the axis through the origin along
/// `axis` by `angle` in radians, anticlockwise seen from the axis's tip, and moved by
/// `translation`, in that order: p ↦ t + R · M · (s · p).
///
/// Its values are checked, as they come to, when it is added to a [`Graph`](crate::Graph):
/// all finite, the scale positive, and the axis and the mirror's normal of a length above
/// zero.
#[derive(Debug, Clone, PartialEq)]
pub struct Transform {
    operand: [NodeId; 1],
    scale: Value,
    mirror: Option<[Value; 3]>,
    axis: [Value; 3],
    angle: Value,
    translation: [Value; 3],
}

impl Transform {
    /// `operand` as it is: scale 1, no mirror, no turn about z, no move; not yet checked.
    #[must_use]
    pub fn new(operand: NodeId) -> Self {
        let zero = Value::Number(0.0);
        Self {
            operand: [operand],
            scale: Value::Number(1.0),
            mirror: None,
            axis: [zero, zero, Value::Number(1.0)],
            angle: zero,
            translation: [zero; 3],
        }
    }

    /// Scaled about the origin by `scale`, first.
    #[must_use]
    pub fn scaled(self, scale: impl Into<Value>) -> Self {
        Self { scale: scale.into(), ..self }
    }

    /// Mirrored in the plane through the origin normal to `normal`, after the scale.
    #[must_use]
    pub fn mirrored(self, normal: [impl Into<Value>; 3]) -> Self {
        Self { mirror: Some(normal.map(Into::into)), ..self }
    }

    /// Turned about the axis through the origin along `axis` by `angle` in radians, after
    /// the mirror.
    #[must_use]
    pub fn turned(self, axis: [impl Into<Value>; 3], angle: impl Into<Value>) -> Self {
        Self { axis: axis.map(Into::into), angle: angle.into(), ..self }
    }

    /// Moved by `translation`, last.
    #[must_use]
    pub fn moved(self, translation: [impl Into<Value>; 3]) -> Self {
        Self { translation: translation.map(Into::into), ..self }
    }

    /// The node placed.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// The scale, a value.
    #[must_use]
    pub const fn scale(&self) -> Value {
        self.scale
    }

    /// The mirror plane's normal, if it is mirrored.
    #[must_use]
    pub const fn mirror(&self) -> Option<[Value; 3]> {
        self.mirror
    }

    /// The axis turned about.
    #[must_use]
    pub const fn axis(&self) -> [Value; 3] {
        self.axis
    }

    /// The angle turned, in radians.
    #[must_use]
    pub const fn angle(&self) -> Value {
        self.angle
    }

    /// The translation.
    #[must_use]
    pub const fn translation(&self) -> [Value; 3] {
        self.translation
    }

    /// Its values in its order: the scale, the mirror's normal if any, the axis, the angle
    /// and the translation.
    fn values(&self) -> Vec<Value> {
        let mut out = vec![self.scale];
        out.extend(self.mirror.iter().flatten());
        out.extend(self.axis);
        out.push(self.angle);
        out.extend(self.translation);
        out
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid =
            |parameter, requirement| GraphError::InvalidParameter { node, parameter, requirement };
        for value in self.values() {
            if !number(value)?.is_finite() {
                return Err(invalid("transform", Requirement::Finite));
            }
        }
        if number(self.scale)? <= 0.0 {
            return Err(invalid("scale", Requirement::Positive));
        }
        let length = |[x, y, z]: [Value; 3]| -> Result<f64, GraphError> {
            Ok(number(x)?.hypot(number(y)?).hypot(number(z)?))
        };
        if length(self.axis)? <= 0.0 {
            return Err(invalid("axis", Requirement::Positive));
        }
        if let Some(normal) = self.mirror
            && length(normal)? <= 0.0
        {
            return Err(invalid("mirror", Requirement::Positive));
        }
        check_operands(node, &self.operand)
    }
}

/// `count` copies of its operand's solid in a row, the k-th moved by k times `step`. One copy
/// is the operand itself.
///
/// Its values are checked, as they come to, when it is added to a [`Graph`](crate::Graph):
/// the step finite and of a length above zero, the count a whole number, one or more.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearPattern {
    operand: [NodeId; 1],
    step: [Value; 3],
    count: Value,
}

impl LinearPattern {
    /// As many copies of `operand` as `count` comes to, each `step` on from the one before,
    /// not yet checked.
    #[must_use]
    pub fn new(operand: NodeId, step: [impl Into<Value>; 3], count: impl Into<Value>) -> Self {
        Self { operand: [operand], step: step.map(Into::into), count: count.into() }
    }

    /// The node copied.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// One copy's move from the one before.
    #[must_use]
    pub const fn step(&self) -> [Value; 3] {
        self.step
    }

    /// How many copies, as a value.
    #[must_use]
    pub const fn count(&self) -> Value {
        self.count
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let invalid =
            |requirement| GraphError::InvalidParameter { node, parameter: "step", requirement };
        let [x, y, z] = self.step;
        let [x, y, z] = [number(x)?, number(y)?, number(z)?];
        if ![x, y, z].iter().all(|e| e.is_finite()) {
            return Err(invalid(Requirement::Finite));
        }
        if x.hypot(y).hypot(z) <= 0.0 {
            return Err(invalid(Requirement::Positive));
        }
        copies(node, number(self.count)?)?;
        check_operands(node, &self.operand)
    }
}

/// A count of copies, `count` as a whole number, one or more, within `u32`.
pub(crate) fn copies(node: NodeId, count: f64) -> Result<u32, GraphError> {
    let invalid =
        |requirement| GraphError::InvalidParameter { node, parameter: "count", requirement };
    if !count.is_finite() {
        return Err(invalid(Requirement::Finite));
    }
    if count < 1.0 {
        return Err(invalid(Requirement::Positive));
    }
    if count.fract() != 0.0 || count > f64::from(u32::MAX) {
        return Err(invalid(Requirement::Whole));
    }
    // A whole number in 1..=u32::MAX, so exactly a u32.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "checked above")]
    Ok(count as u32)
}

/// Checks a curve `c`, the operand `curve` of node `id`, turned about z: a meridian, not
/// `closed`, keeps off the axis, every control point's ρ above zero; a profile keeps to
/// ρ ≥ 0 and meets the axis only along one run of its spans (ADR-0012, amended 2026-11-09).
fn turned_curve(id: NodeId, curve: NodeId, c: &Curve, closed: bool) -> Result<(), GraphError> {
    let invalid =
        |parameter, requirement| GraphError::InvalidParameter { node: id, parameter, requirement };
    if !closed {
        if c.points().iter().any(|[rho, _]| *rho <= 0.0) {
            return Err(invalid("meridian", Requirement::Positive));
        }
        return Ok(());
    }
    if c.points().iter().any(|[rho, _]| *rho < 0.0) {
        return Err(invalid("profile", Requirement::NonNegative));
    }
    if !c.meets_axis_in_one_run() {
        return Err(GraphError::ProfileOnAxis { node: id, operand: curve });
    }
    Ok(())
}

/// A closed polygon in the (ρ, z) half-plane, ρ the distance from the z axis, turned a full
/// turn about the z axis. Its profile is checked as an extrusion's, and every vertex's ρ is
/// at least zero.
#[derive(Debug, Clone, PartialEq)]
pub struct Revolution {
    profile: Profile,
}

impl Revolution {
    /// The revolution of the polygon `profile`, its vertices (ρ, z), not yet checked.
    #[must_use]
    pub const fn new(profile: Vec<[f64; 2]>) -> Self {
        Self { profile: Profile::Polygon(profile) }
    }

    /// The revolution of `profile`, in (ρ, z), not yet checked.
    #[must_use]
    pub const fn of(profile: Profile) -> Self {
        Self { profile }
    }

    /// The profile, in (ρ, z).
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    fn check(&self, node: NodeId) -> Result<(), GraphError> {
        let Profile::Polygon(polygon) = &self.profile else {
            return Ok(());
        };
        check_profile(node, polygon)?;
        if polygon.iter().any(|[rho, _]| *rho < 0.0) {
            return Err(GraphError::InvalidParameter {
                node,
                parameter: "profile",
                requirement: Requirement::NonNegative,
            });
        }
        Ok(())
    }
}
