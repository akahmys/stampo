//! The node kinds of a shape graph (ARCHITECTURE.md §4.1).

use crate::curve::{Curve, Curve3d};
use crate::error::{GraphError, Requirement};
use crate::graph::NodeId;
use crate::law::Law;
use crate::role::{Joined, Role, Shape};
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
    /// A 3D NURBS curve in space (ADR-0050).
    Curve3d(Curve3d),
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
    /// A plane profile swept along a path, scaled and twisted as it goes (ADR-0051).
    Sweep(Sweep),
    /// Plane sections blended along a path (ADR-0052).
    Loft(Loft),
    /// A sheet of a triply periodic minimal surface, cut by a solid (ADR-0033).
    Tpms(Tpms),
    /// A beam lattice, its struts graded by a law along z, cut by a solid (ADR-0059).
    Lattice(Lattice),
    /// Two solids joined smoothly by a radius, the rolling ball's (ADR-0035).
    Blend(Blend),
    /// Two solids joined by a bevel at its distances from their faces (ADR-0054).
    Chamfer(Chamfer),
    /// A solid hollowed to a wall of a thickness, closed (ADR-0036).
    Shell(Shell),
    /// A solid offset by a signed distance (ADR-0032, ADR-0045).
    Offset(Offset),
    /// A solid opened by a radius: inward then outward offset (ADR-0032, ADR-0045).
    Opening(Opening),
    /// A solid closed by a radius: outward then inward offset (ADR-0032, ADR-0045).
    Closing(Closing),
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
            Self::Sweep(sweep) => sweep.check(id, number),
            Self::Loft(loft) => loft.check(id, number),
            Self::Tpms(tpms) => tpms.check(id, number),
            Self::Lattice(lattice) => lattice.check(id, number),
            Self::Blend(blend) => blend.check(id, number),
            Self::Chamfer(chamfer) => chamfer.check(id, number),
            Self::Shell(shell) => shell.check(id, number),
            Self::Offset(offset) => offset.check(id, number),
            Self::Opening(opening) => opening.check(id, number),
            Self::Closing(closing) => closing.check(id, number),
            Self::Curve(curve) => curve.check(id),
            Self::Curve3d(curve) => curve.check(id),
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
            | Self::Curve3d(_)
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
            | Self::Sweep(_)
            | Self::Loft(_)
            | Self::Tpms(_)
            | Self::Lattice(_)
            | Self::Blend(_)
            | Self::Chamfer(_)
            | Self::Shell(_)
            | Self::Offset(_)
            | Self::Opening(_)
            | Self::Closing(_) => None,
        }
    }

    /// Whether the node has a B-rep, in principle if not yet built: false for an SDF-only
    /// node, whose graphs are [`SdfOnly`](crate::SdfOnly) (ADR-0013), a revolution whose
    /// profile meets the axis along more than one run among them; its operands as `get` finds
    /// them.
    pub(crate) fn has_brep<'g>(&self, get: impl Fn(NodeId) -> Option<&'g Self>) -> bool {
        match self.role() {
            Role::Joined(Joined::Blend(_) | Joined::Chamfer(_)) | Role::Meshed(_) => false,
            Role::Shape(Shape::Revolution(r)) => {
                let curve = match r.profile {
                    Profile::Curve(c) => get(c),
                    Profile::Polygon(_) => None,
                };
                r.is_one_piece(if let Some(Self::Curve(c)) = curve { Some(c) } else { None })
            }
            Role::Shape(_) | Role::Placed(_) | Role::Joined(_) | Role::Other(_) => true,
        }
    }

    /// What the node makes.
    #[must_use]
    pub const fn kind(&self) -> Kind {
        match self.role() {
            Role::Other(kind) => kind,
            Role::Shape(_) | Role::Placed(_) | Role::Joined(_) | Role::Meshed(_) => Kind::Solid,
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
            Some(Self::Law(law)) if !law.is_positive() => {
                Err(GraphError::invalid(id, parameter, Requirement::Positive))
            }
            Some(_) | None => Ok(()),
        };
        if let Self::Thickening(thickening) = self {
            positive(thickening.law(), "law")?;
        }
        if let Self::Scroll(scroll) = self {
            positive(scroll.scale(), "scale")?;
        }
        if let Self::Lattice(lattice) = self {
            positive(lattice.radius(), "radius")?;
            if let Some(Self::Law(law)) = get(lattice.radius())
                && law.slope_bound().is_none()
            {
                return Err(GraphError::invalid(id, "radius", Requirement::BoundedSlope));
            }
        }
        if let Self::Sweep(sweep) = self {
            if let Some(scale) = sweep.scale() {
                positive(scale, "scale")?;
            }
            sweep.check_seam(id, get)?;
        }
        if let Self::Loft(loft) = self {
            loft.check_operands(id, get)?;
        }
        Ok(())
    }

    /// Checks what the node asks of its operands beyond their kind: a profile's curve is
    /// closed, and, turned about z, keeps to ρ ≥ 0 and meets the axis only along runs of its
    /// spans (ADR-0012, amended 2026-12-27); a meridian keeps off the axis, every control
    /// point's ρ above zero; a thickening's law, a scroll's scale and a lattice's radius keep
    /// above zero, every control value above zero (ADR-0012, amended 2026-11-10); a
    /// lattice's radius has a bound on its slope (ADR-0059).
    pub(crate) fn check_operands<'g>(
        &self,
        id: NodeId,
        get: impl Fn(NodeId) -> Option<&'g Node>,
    ) -> Result<(), GraphError> {
        self.check_laws(id, &get)?;
        if let Self::OnMap(on) = self
            && let Some(Self::Curve(curve)) = get(on.curve())
            && !curve.is_resolved()
        {
            return Err(GraphError::invalid(id, "curve", Requirement::Resolved));
        }
        let (curve, turned, closed) = match self {
            Self::Extrusion(Extrusion { profile: Profile::Curve(c), .. })
            | Self::Scroll(Scroll { profile: Profile::Curve(c), .. })
            | Self::Sweep(Sweep { profile: Profile::Curve(c), .. }) => (*c, false, true),
            Self::Revolution(Revolution { profile: Profile::Curve(c) }) => (*c, true, true),
            Self::MeridionalMap(MeridionalMap { meridian: [c] }) => (*c, true, false),
            Self::Cylinder(_)
            | Self::Union(_)
            | Self::Extrusion(_)
            | Self::Revolution(_)
            | Self::CircularPattern(_)
            | Self::Curve(_)
            | Self::Curve3d(_)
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
            | Self::Sweep(_)
            | Self::Loft(_)
            | Self::Tpms(_)
            | Self::Lattice(_)
            | Self::Blend(_)
            | Self::Chamfer(_)
            | Self::Shell(_)
            | Self::Offset(_)
            | Self::Opening(_)
            | Self::Closing(_) => return Ok(()),
            Self::Composite(composite) => return parameters_only(id, composite, &get),
        };
        let Some(Self::Curve(c)) = get(curve) else {
            return Err(GraphError::UnknownOperand { node: id, operand: curve });
        };
        if closed && !c.is_closed() {
            return Err(GraphError::OpenProfile { node: id, operand: curve });
        }
        if turned { turned_curve(id, curve, c, closed) } else { Ok(()) }
    }

    /// The curves its profiles refer to, in its order.
    pub(crate) fn profiles(&self) -> Vec<NodeId> {
        let of = |profile: &Profile| match profile {
            Profile::Curve(c) => Some(*c),
            Profile::Polygon(_) => None,
        };
        match self.role() {
            Role::Shape(Shape::Extrusion(e)) => of(&e.profile).into_iter().collect(),
            Role::Shape(Shape::Revolution(r)) => of(&r.profile).into_iter().collect(),
            Role::Shape(Shape::Scroll(s)) => of(&s.profile).into_iter().collect(),
            Role::Shape(Shape::Sweep(s)) => of(&s.profile).into_iter().collect(),
            Role::Shape(Shape::Loft(l)) => {
                l.sections().iter().filter_map(|s| of(s.profile())).collect()
            }
            Role::Shape(Shape::Cylinder(_) | Shape::Thickening(_))
            | Role::Placed(_)
            | Role::Joined(_)
            | Role::Meshed(_)
            | Role::Other(_) => Vec::new(),
        }
    }

    /// The nodes this node refers to, in its order: its structural operands, then the
    /// scalars its values refer to.
    #[must_use]
    pub fn operands(&self) -> Vec<NodeId> {
        self.typed_operands().into_iter().map(|(id, _)| id).collect()
    }

    /// Each node this node refers to, in [`Node::operands`]' order, with what it must make.
    pub(crate) fn typed_operands(&self) -> Vec<(NodeId, Kind)> {
        let curve = profile_curve;
        let of = |kind: Kind, ids: &[NodeId]| ids.iter().map(|id| (*id, kind)).collect::<Vec<_>>();
        let scalars = |values: &[Value]| -> Vec<(NodeId, Kind)> {
            values.iter().filter_map(|v| v.scalar()).map(|id| (id, Kind::Scalar)).collect()
        };
        let parts: [Vec<(NodeId, Kind)>; 2] = match self {
            Self::Cylinder(c) => [Vec::new(), scalars(&[c.radius, c.z_min, c.z_max])],
            Self::Union(union) => [of(Kind::Solid, union.operands()), Vec::new()],
            Self::Extrusion(e) => [curve(&e.profile), scalars(&[e.z_min, e.z_max])],
            Self::Revolution(r) => [curve(&r.profile), Vec::new()],
            Self::CircularPattern(p) => [of(Kind::Solid, &p.operand), scalars(&[p.count])],
            Self::LinearPattern(p) => {
                let [x, y, z] = p.step;
                [of(Kind::Solid, &p.operand), scalars(&[x, y, z, p.count])]
            }
            Self::Curve(_) | Self::Curve3d(_) | Self::Law(_) | Self::Parameter(_) => {
                [Vec::new(), Vec::new()]
            }
            Self::MeridionalMap(map) => [of(Kind::Curve, &map.meridian), Vec::new()],
            Self::OnMap(on) => [vec![(on.map(), Kind::Map), (on.curve(), Kind::Curve)], Vec::new()],
            Self::Ruled(ruled) => [of(Kind::Path, &ruled.operands), Vec::new()],
            Self::Thickening(t) => {
                [vec![(t.surface(), Kind::Surface), (t.law(), Kind::Law)], scalars(&[t.lipschitz])]
            }
            Self::Formula(formula) => [of(Kind::Scalar, formula.operands()), Vec::new()],
            Self::Composite(composite) => {
                let mut out = of(Kind::Scalar, composite.parameters());
                out.extend(composite.root().map(|root| (root, Kind::Solid)));
                [out, Vec::new()]
            }
            Self::Difference(d) => [of(Kind::Solid, &d.operands), Vec::new()],
            Self::Intersection(i) => [of(Kind::Solid, &i.operands), Vec::new()],
            Self::Transform(t) => [of(Kind::Solid, &t.operand), scalars(&t.values())],
            Self::Scroll(s) => {
                let mut out = curve(&s.profile);
                out.extend(of(Kind::Law, &s.laws));
                [out, scalars(&[s.centre_z, s.from, s.to, s.lipschitz])]
            }
            Self::Sweep(s) => s.operands(&scalars),
            Self::Loft(l) => l.operands(&scalars),
            Self::Tpms(t) => [of(Kind::Solid, &t.body), scalars(&[t.period, t.thickness])],
            Self::Lattice(l) => l.operands(&scalars),
            Self::Blend(b) => [of(Kind::Solid, &b.operands), scalars(&[b.radius])],
            Self::Chamfer(c) => [of(Kind::Solid, &c.operands), scalars(&c.distances)],
            Self::Shell(_) | Self::Offset(_) | Self::Opening(_) | Self::Closing(_) => {
                self.meshed_operands(&of, &scalars)
            }
        };
        parts.into_iter().flatten().collect()
    }

    /// Operands of `Shell`, `Offset`, `Opening`, and `Closing`.
    fn meshed_operands(
        &self,
        of: &impl Fn(Kind, &[NodeId]) -> Vec<(NodeId, Kind)>,
        scalars: &impl Fn(&[Value]) -> Vec<(NodeId, Kind)>,
    ) -> [Vec<(NodeId, Kind)>; 2] {
        use crate::role::Meshed;
        match self.role() {
            Role::Meshed(Meshed::Shell(s)) => {
                [of(Kind::Solid, &s.operand), scalars(&[s.thickness])]
            }
            Role::Meshed(Meshed::Offset(o)) => {
                [of(Kind::Solid, &o.operand), scalars(&[o.distance])]
            }
            Role::Meshed(Meshed::Opening(o)) => [of(Kind::Solid, &o.operand), scalars(&[o.radius])],
            Role::Meshed(Meshed::Closing(c)) => [of(Kind::Solid, &c.operand), scalars(&[c.radius])],
            Role::Meshed(Meshed::Tpms(_) | Meshed::Lattice(_))
            | Role::Shape(_)
            | Role::Placed(_)
            | Role::Joined(_)
            | Role::Other(_) => [Vec::new(), Vec::new()],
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
        let [lipschitz] = finite(node, number, [("lipschitz", self.lipschitz)])?;
        at_least_one_lipschitz(node, lipschitz)?;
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

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        if let Profile::Polygon(polygon) = &self.profile {
            check_profile(node, polygon)?;
        }
        let [_, from, to, lipschitz] = finite(
            node,
            number,
            [
                ("centre_z", self.centre_z),
                ("from", self.from),
                ("to", self.to),
                ("lipschitz", self.lipschitz),
            ],
        )?;
        if from >= to {
            return Err(GraphError::EmptyRange { node, lower: "from", upper: "to" });
        }
        if turn_between(from, to) > core::f64::consts::TAU {
            return Err(GraphError::invalid(node, "to", Requirement::AtMostATurn));
        }
        at_least_one_lipschitz(node, lipschitz)
    }
}

/// The most two directions or two angles of a closed sweep's ends may differ by and still
/// meet, in radians: turned at a distance r, a point moves r·10⁻⁹, within the 10⁻⁹ of the
/// model's box's diagonal that holds f64's geometry (ADR-0051).
pub const SEAM_ANGLE: f64 = 1e-9;

/// How far a scroll turns from the angle `from` to `to`: a full turn where they come within
/// [`SEAM_ANGLE`] of one, 2π added to an angle being rounded.
#[must_use]
pub fn turn_between(from: f64, to: f64) -> f64 {
    let turn = to - from;
    if (turn - core::f64::consts::TAU).abs() <= SEAM_ANGLE { core::f64::consts::TAU } else { turn }
}

/// A closed plane profile swept along a path (ADR-0051): at the path's parameter's fraction
/// t of the way, the profile, scaled by s(t) and turned by τ(t) within the path's
/// rotation-minimizing frame there, s and τ laws over t (each law's domain taken as t's
/// [0, 1]), s ≡ 1 and τ ≡ 0 where none is given. Its field may change faster than the
/// distance, so it declares a Lipschitz constant, at least 1 (ADR-0028). A closed path, a
/// `Curve3d` whose ends meet, must meet smoothly, its scale the same at both ends and its
/// twist a whole number of turns; that the swept profile keeps clear of itself is not
/// checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Sweep {
    profile: Profile,
    path: [NodeId; 1],
    scale: Option<NodeId>,
    twist: Option<NodeId>,
    lipschitz: Value,
}

impl Sweep {
    /// The sweep of `profile` along the path node `path`, unscaled and untwisted, its field
    /// changing at most `lipschitz` times as fast as the distance; not yet checked.
    #[must_use]
    pub fn new(profile: Profile, path: NodeId, lipschitz: impl Into<Value>) -> Self {
        Self { profile, path: [path], scale: None, twist: None, lipschitz: lipschitz.into() }
    }

    /// The sweep scaled along the way by the law node `law`.
    #[must_use]
    pub const fn scaled(mut self, law: NodeId) -> Self {
        self.scale = Some(law);
        self
    }

    /// The sweep twisted along the way by the law node `law`, in radians.
    #[must_use]
    pub const fn twisted(mut self, law: NodeId) -> Self {
        self.twist = Some(law);
        self
    }

    /// The profile, in its local plane.
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }

    /// The path.
    #[must_use]
    pub const fn path(&self) -> NodeId {
        let [path] = self.path;
        path
    }

    /// The law of the scale, if any.
    #[must_use]
    pub const fn scale(&self) -> Option<NodeId> {
        self.scale
    }

    /// The law of the twist, if any.
    #[must_use]
    pub const fn twist(&self) -> Option<NodeId> {
        self.twist
    }

    /// The declared Lipschitz constant.
    #[must_use]
    pub const fn lipschitz(&self) -> Value {
        self.lipschitz
    }

    /// Its operands with their kinds, as [`Node::typed_operands`] gives them: the profile's
    /// curve, the path and the laws, then the scalars of its values.
    fn operands(
        &self,
        scalars: &impl Fn(&[Value]) -> Vec<(NodeId, Kind)>,
    ) -> [Vec<(NodeId, Kind)>; 2] {
        let mut out = match self.profile {
            Profile::Curve(c) => vec![(c, Kind::Curve)],
            Profile::Polygon(_) => Vec::new(),
        };
        out.push((self.path(), Kind::Path));
        out.extend(self.scale.iter().chain(&self.twist).map(|id| (*id, Kind::Law)));
        [out, scalars(&[self.lipschitz])]
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        if let Profile::Polygon(polygon) = &self.profile {
            check_profile(node, polygon)?;
        }
        let [lipschitz] = finite(node, number, [("lipschitz", self.lipschitz)])?;
        at_least_one_lipschitz(node, lipschitz)
    }

    /// Checks a closed path's seam: its ends' directions within [`SEAM_ANGLE`], the scale's
    /// first and last control values equal, and the twist's directions at its ends within
    /// [`SEAM_ANGLE`], as its last less its first a whole number of turns makes them. A curve's
    /// or a law's ends are its first and last control points or values, its knots clamped, its
    /// direction there along its first or last leg between two points apart.
    fn check_seam<'g>(
        &self,
        id: NodeId,
        get: &impl Fn(NodeId) -> Option<&'g Node>,
    ) -> Result<(), GraphError> {
        open_on_map(id, self.path(), get)?;
        let Some(Node::Curve3d(path)) = get(self.path()) else {
            return Ok(());
        };
        if !path.is_closed() {
            return Ok(());
        }
        let points = path.points();
        let leg = |a: &[f64; 3], b: &[f64; 3]| [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let apart = |leg: &[f64; 3]| leg.iter().any(|c| c.abs() > 0.0);
        let first = points.first().and_then(|p| points.iter().map(|q| leg(p, q)).find(apart));
        let last = points.last().and_then(|p| points.iter().rev().map(|q| leg(q, p)).find(apart));
        let (Some(first), Some(last)) = (first, last) else {
            return Err(GraphError::invalid(id, "path", Requirement::MeetsSmoothly));
        };
        if !angle(first, last).is_some_and(|a| a <= SEAM_ANGLE) {
            return Err(GraphError::invalid(id, "path", Requirement::MeetsSmoothly));
        }
        let ends = |law: Option<NodeId>| match law.and_then(get) {
            Some(Node::Law(law)) => law.values().first().zip(law.values().last()),
            Some(_) | None => None,
        };
        if let Some((a, b)) = ends(self.scale)
            && a.to_bits() != b.to_bits()
        {
            return Err(GraphError::invalid(id, "scale", Requirement::SameAtBothEnds));
        }
        if let Some((a, b)) = ends(self.twist)
            && !whole_turns_apart(*a, *b)
        {
            return Err(GraphError::invalid(id, "twist", Requirement::WholeTurns));
        }
        Ok(())
    }
}

/// Whether the angles, finite, point one way within [`SEAM_ANGLE`]: by their directions, so that
/// two whose difference passes the largest float are told apart.
fn whole_turns_apart(a: f64, b: f64) -> bool {
    let ((sin_a, cos_a), (sin_b, cos_b)) = (a.sin_cos(), b.sin_cos());
    (sin_b - sin_a).hypot(cos_b - cos_a) <= SEAM_ANGLE
}

/// Refuses a path on a map whose ends meet in space, their m′ the same and their θ a whole
/// number of turns apart within [`SEAM_ANGLE`]: such a path is taken as open (ADR-0051), and
/// the solid along it would hold a wall of no thickness where its ends meet. Two m′ past the
/// meridian's end, which the map takes as its end, are not seen to meet.
fn open_on_map<'g>(
    id: NodeId,
    path: NodeId,
    get: &impl Fn(NodeId) -> Option<&'g Node>,
) -> Result<(), GraphError> {
    let Some(Node::OnMap(on)) = get(path) else { return Ok(()) };
    let Some(Node::Curve(curve)) = get(on.curve()) else { return Ok(()) };
    let (Some([m0, from]), Some([m1, to])) = (curve.points().first(), curve.points().last()) else {
        return Ok(());
    };
    if m1 - m0 == 0.0 && whole_turns_apart(*from, *to) {
        return Err(GraphError::invalid(id, "path", Requirement::Open));
    }
    Ok(())
}

/// The angle between `a` and `b`, in radians; none where either is of zero length. Each is
/// divided by its greatest component, so that no product passes the largest float.
fn angle(a: [f64; 3], b: [f64; 3]) -> Option<f64> {
    let [a, b] = [a, b].map(|v| {
        let most = v.iter().fold(0.0_f64, |m, c| m.max(c.abs()));
        v.map(|c| c / most)
    });
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let sine = cross[0].hypot(cross[1]).hypot(cross[2]);
    Some(sine.atan2(dot)).filter(|angle| angle.is_finite())
}

/// The fewest sections a loft takes.
pub const MIN_LOFT_SECTIONS: usize = 2;

/// A loft's section: a closed profile at a fraction of the way along its path's parameter.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    at: Value,
    profile: Profile,
}

impl Section {
    /// The section `profile` at the fraction `at` of the way along the path; not yet checked.
    #[must_use]
    pub fn new(at: impl Into<Value>, profile: Profile) -> Self {
        Self { at: at.into(), profile }
    }

    /// The fraction of the way along the path's parameter.
    #[must_use]
    pub const fn at(&self) -> Value {
        self.at
    }

    /// The profile, in its local plane.
    #[must_use]
    pub const fn profile(&self) -> &Profile {
        &self.profile
    }
}

/// Closed plane sections placed along an open path in its rotation-minimizing frame, the
/// solid between them blending each pair of neighbours linearly in the fraction of the way
/// (ADR-0052): their homogeneous control coordinates (w·x, w·y, w), a polygon read as a
/// curve of degree 1 on uniform knots, its first vertex repeated last. The sections
/// correspond control point by control point: every one has the first's degree, knots and
/// count of control points, and turns the same way. The first section lies at 0, the last
/// at 1, the fractions increasing. Its field may change faster than the distance, so it
/// declares a Lipschitz constant, at least 1 (ADR-0028). That it keeps clear of itself is
/// not checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Loft {
    path: [NodeId; 1],
    sections: Vec<Section>,
    lipschitz: Value,
}

impl Loft {
    /// The loft through `sections` along the path node `path`, its field changing at most
    /// `lipschitz` times as fast as the distance; not yet checked.
    #[must_use]
    pub fn new(path: NodeId, sections: Vec<Section>, lipschitz: impl Into<Value>) -> Self {
        Self { path: [path], sections, lipschitz: lipschitz.into() }
    }

    /// The path.
    #[must_use]
    pub const fn path(&self) -> NodeId {
        let [path] = self.path;
        path
    }

    /// The sections, in order along the path.
    #[must_use]
    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    /// The declared Lipschitz constant.
    #[must_use]
    pub const fn lipschitz(&self) -> Value {
        self.lipschitz
    }

    /// Its operands with their kinds, as [`Node::typed_operands`] gives them: the sections'
    /// curves and the path, then the scalars of its values.
    fn operands(
        &self,
        scalars: &impl Fn(&[Value]) -> Vec<(NodeId, Kind)>,
    ) -> [Vec<(NodeId, Kind)>; 2] {
        let mut out: Vec<(NodeId, Kind)> = self
            .sections
            .iter()
            .filter_map(|s| match s.profile {
                Profile::Curve(c) => Some((c, Kind::Curve)),
                Profile::Polygon(_) => None,
            })
            .collect();
        out.push((self.path(), Kind::Path));
        let mut values: Vec<Value> = self.sections.iter().map(|s| s.at).collect();
        values.push(self.lipschitz);
        [out, scalars(&values)]
    }

    /// Checks its sections' count, polygons and fractions, and its Lipschitz constant.
    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let count = self.sections.len();
        if count < MIN_LOFT_SECTIONS {
            return Err(GraphError::TooFewSections { node, count, minimum: MIN_LOFT_SECTIONS });
        }
        let mut before: Option<f64> = None;
        for section in &self.sections {
            if let Profile::Polygon(polygon) = &section.profile {
                check_profile(node, polygon)?;
            }
            let [at] = finite(node, number, [("at", section.at)])?;
            let first = before.is_none();
            if (first && at != 0.0) || before.is_some_and(|b| at <= b) {
                return Err(GraphError::invalid(node, "at", Requirement::FromZeroToOne));
            }
            before = Some(at);
        }
        if before != Some(1.0) {
            return Err(GraphError::invalid(node, "at", Requirement::FromZeroToOne));
        }
        let [lipschitz] = finite(node, number, [("lipschitz", self.lipschitz)])?;
        at_least_one_lipschitz(node, lipschitz)
    }

    /// Checks what it asks of its operands: each section's curve closed, every section of
    /// the first's degree, knots and count of control points, and its path open.
    fn check_operands<'g>(
        &self,
        id: NodeId,
        get: &impl Fn(NodeId) -> Option<&'g Node>,
    ) -> Result<(), GraphError> {
        open_on_map(id, self.path(), get)?;
        if let Some(Node::Curve3d(path)) = get(self.path())
            && path.is_closed()
        {
            return Err(GraphError::invalid(id, "path", Requirement::Open));
        }
        let mut first: Option<(u32, Vec<u64>, usize)> = None;
        for section in &self.sections {
            let reading = match &section.profile {
                Profile::Polygon(polygon) => {
                    let mut closed = polygon.clone();
                    closed.extend(polygon.first().copied());
                    let curve = Curve::polyline(closed);
                    (curve.degree(), knot_bits(curve.knots()), curve.points().len())
                }
                Profile::Curve(c) => {
                    let Some(Node::Curve(curve)) = get(*c) else {
                        return Err(GraphError::UnknownOperand { node: id, operand: *c });
                    };
                    if !curve.is_closed() {
                        return Err(GraphError::OpenProfile { node: id, operand: *c });
                    }
                    (curve.degree(), knot_bits(curve.knots()), curve.points().len())
                }
            };
            match &first {
                None => first = Some(reading),
                Some(f) if *f == reading => {}
                Some(_) => {
                    return Err(GraphError::invalid(id, "sections", Requirement::Corresponding));
                }
            }
        }
        Ok(())
    }
}

/// Knots as bits, −0 as +0, so that equal knots compare equal.
fn knot_bits(knots: &[f64]) -> Vec<u64> {
    knots.iter().map(|k| (k + 0.0).to_bits()).collect()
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
        finite_positive(node, number, ("period", self.period))?;
        finite_positive(node, number, ("thickness", self.thickness)).map(|_| ())
    }
}

/// A beam lattice's unit cell, a cube of the lattice's size with a corner at each multiple
/// of it (ADR-0059).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatticeCell {
    /// Simple cubic: three struts from the cell's corner along +x, +y and +z, six meeting
    /// at each node.
    SimpleCubic,
    /// Body-centred: eight struts from the cell's corners to its centre.
    BodyCentred,
}

/// A beam lattice cut by the solid `body` (ADR-0059): its value the larger of `body`'s and
/// the lattice's, the least over its struts of the distance to the strut's segment less the
/// radius, the law `radius` read at the point's z, constant past its first and last knots.
/// Its cells are cubes of `size`, a corner on the origin. Its size is checked as its value
/// comes to: finite and positive; its law when the graph is: its control values positive,
/// its weights all one and no knot inside repeated past its degree, so that its slope is
/// bounded.
#[derive(Debug, Clone, PartialEq)]
pub struct Lattice {
    cell: LatticeCell,
    operands: [NodeId; 2],
    size: Value,
}

impl Lattice {
    /// A lattice of `cell`s of `size`, its struts' radius the law node `radius` along z, cut
    /// by `body`; not yet checked.
    #[must_use]
    pub fn new(cell: LatticeCell, body: NodeId, radius: NodeId, size: impl Into<Value>) -> Self {
        Self { cell, operands: [body, radius], size: size.into() }
    }

    /// The unit cell.
    #[must_use]
    pub const fn cell(&self) -> LatticeCell {
        self.cell
    }

    /// The solid that cuts the lattice.
    #[must_use]
    pub const fn body(&self) -> NodeId {
        self.operands[0]
    }

    /// The law node of the struts' radius along z.
    #[must_use]
    pub const fn radius(&self) -> NodeId {
        self.operands[1]
    }

    /// A cell's edge.
    #[must_use]
    pub const fn size(&self) -> Value {
        self.size
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        finite_positive(node, number, ("size", self.size)).map(|_| ())
    }

    /// Its body, its law, then the scalar of its size.
    fn operands(
        &self,
        scalars: &impl Fn(&[Value]) -> Vec<(NodeId, Kind)>,
    ) -> [Vec<(NodeId, Kind)>; 2] {
        [vec![(self.body(), Kind::Solid), (self.radius(), Kind::Law)], scalars(&[self.size])]
    }
}

/// A solid hollowed to a closed wall `thickness` thick: the solid less its inward offset by
/// the thickness, the offset's values the distance to the solid's Hermite-QEF surface, so
/// that a union's seams keep the wall as the same solid made whole does, its error stated by
/// the voxel (ADR-0036, ADR-0045). It has no B-rep. Its thickness is checked as its value
/// comes to: finite and positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Shell {
    operand: [NodeId; 1],
    thickness: Value,
}

impl Shell {
    /// The most shells along one path through a graph, each costing its solid's mesh,
    /// search and budget again (ADR-0024).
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
        finite_positive(node, number, ("thickness", self.thickness)).map(|_| ())
    }
}

/// A solid offset by `distance`: positive outwards, negative inwards, zero redistanced
/// (ADR-0032, ADR-0045). It has no B-rep. Its distance is checked as its value comes to:
/// finite.
#[derive(Debug, Clone, PartialEq)]
pub struct Offset {
    operand: [NodeId; 1],
    distance: Value,
}

impl Offset {
    /// `operand` offset by `distance`; not yet checked.
    #[must_use]
    pub fn new(operand: NodeId, distance: impl Into<Value>) -> Self {
        Self { operand: [operand], distance: distance.into() }
    }

    /// The solid offset.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// The signed offset distance.
    #[must_use]
    pub const fn distance(&self) -> Value {
        self.distance
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        finite(node, number, [("distance", self.distance)]).map(|_| ())
    }
}

/// A solid opened by `radius`: offset inwards by `radius` and back outwards, removing
/// features thinner than twice the radius (ADR-0032, ADR-0045). It has no B-rep. Its radius
/// is checked as its value comes to: finite and positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Opening {
    operand: [NodeId; 1],
    radius: Value,
}

impl Opening {
    /// `operand` opened by `radius`; not yet checked.
    #[must_use]
    pub fn new(operand: NodeId, radius: impl Into<Value>) -> Self {
        Self { operand: [operand], radius: radius.into() }
    }

    /// The solid opened.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// The opening radius.
    #[must_use]
    pub const fn radius(&self) -> Value {
        self.radius
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        finite_positive(node, number, ("radius", self.radius)).map(|_| ())
    }
}

/// A solid closed by `radius`: offset outwards by `radius` and back inwards, filling
/// concavities narrower than twice the radius (ADR-0032, ADR-0045). It has no B-rep. Its
/// radius is checked as its value comes to: finite and positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Closing {
    operand: [NodeId; 1],
    radius: Value,
}

impl Closing {
    /// `operand` closed by `radius`; not yet checked.
    #[must_use]
    pub fn new(operand: NodeId, radius: impl Into<Value>) -> Self {
        Self { operand: [operand], radius: radius.into() }
    }

    /// The solid closed.
    #[must_use]
    pub const fn operand(&self) -> NodeId {
        let [operand] = self.operand;
        operand
    }

    /// The closing radius.
    #[must_use]
    pub const fn radius(&self) -> Value {
        self.radius
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        finite_positive(node, number, ("radius", self.radius)).map(|_| ())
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
        finite_positive(node, number, ("radius", self.radius)).map(|_| ())
    }
}

/// Two solids `a` and `b` joined by `operation` with a bevel, its edge on `a`'s face at
/// `c1` from `b`'s and on `b`'s at `c2` from `a`'s: for the union, min(a, b, β),
/// β = (c1·a + c2·b − c1·c2) / √(c1² + c2²), the distance to the bevel's plane where the
/// faces meet at right angles; the difference and the intersection by the same of negated
/// distances, as a [`Blend`]'s (ADR-0054). Along a face meeting the other at an angle α,
/// the bevel's edge lies `c / sin α` from the edge. It has no B-rep. Its distances are
/// checked as their values come to: finite and positive.
#[derive(Debug, Clone, PartialEq)]
pub struct Chamfer {
    operation: BlendOperation,
    operands: [NodeId; 2],
    distances: [Value; 2],
}

impl Chamfer {
    /// `a` and `b` joined by `operation` with a bevel at `c` from each face; not yet checked.
    #[must_use]
    pub fn new(operation: BlendOperation, a: NodeId, b: NodeId, c: impl Into<Value>) -> Self {
        let c = c.into();
        Self { operation, operands: [a, b], distances: [c, c] }
    }

    /// `a` and `b` joined by `operation` with a bevel at `c1` from `b`'s face on `a`'s and
    /// at `c2` from `a`'s on `b`'s; not yet checked.
    #[must_use]
    pub fn asymmetric(
        operation: BlendOperation,
        [a, b]: [NodeId; 2],
        [c1, c2]: [impl Into<Value>; 2],
    ) -> Self {
        Self { operation, operands: [a, b], distances: [c1.into(), c2.into()] }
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

    /// The bevel's distances, `c1` on the first's face and `c2` on the second's.
    #[must_use]
    pub const fn distances(&self) -> [Value; 2] {
        self.distances
    }

    fn check(&self, node: NodeId, number: Numbers<'_>) -> Result<(), GraphError> {
        let [c1, c2] = self.distances;
        finite_positive(node, number, ("c1", c1))?;
        finite_positive(node, number, ("c2", c2)).map(|_| ())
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
        let [radius, z_min, z_max] = finite(
            node,
            number,
            [("radius", self.radius), ("z_min", self.z_min), ("z_max", self.z_max)],
        )?;
        if radius <= 0.0 {
            return Err(GraphError::invalid(node, "radius", Requirement::Positive));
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
/// signed distance is exact for a polygon that does not cross itself, as one added does not
/// (ARCHITECTURE.md §4.1).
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
        let [z_min, z_max] = finite(node, number, [("z_min", self.z_min), ("z_max", self.z_max)])?;
        check_z_range(node, z_min, z_max)
    }
}

/// The fewest vertices a profile takes.
pub const MIN_PROFILE_VERTICES: usize = 3;

/// Refuses a profile of fewer than three vertices, with a coordinate not finite, with an
/// edge of length zero, the last edge joining the last vertex to the first, or crossing
/// itself ([`crosses`](crate::crossing::crosses)).
fn check_profile(node: NodeId, profile: &[[f64; 2]]) -> Result<(), GraphError> {
    let count = profile.len();
    if count < MIN_PROFILE_VERTICES {
        return Err(GraphError::TooFewVertices { node, count, minimum: MIN_PROFILE_VERTICES });
    }
    finite_all(node, "profile", profile.iter().flatten())?;
    for (edge, (a, b)) in profile.iter().zip(profile.iter().cycle().skip(1)).enumerate() {
        if (b[0] - a[0]).abs() + (b[1] - a[1]).abs() <= 0.0 {
            return Err(GraphError::ZeroLengthEdge { node, edge });
        }
    }
    if crate::crossing::crosses(profile) {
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
        let invalid = |parameter, requirement| GraphError::invalid(node, parameter, requirement);
        let [scale] = finite(node, number, [("scale", self.scale)])?;
        let mirror = self
            .mirror
            .map(|normal| finite(node, number, normal.map(|v| ("mirror", v))))
            .transpose()?;
        let axis = finite(node, number, self.axis.map(|v| ("axis", v)))?;
        finite(node, number, [("angle", self.angle)])?;
        finite(node, number, self.translation.map(|v| ("translation", v)))?;
        if scale <= 0.0 {
            return Err(invalid("scale", Requirement::Positive));
        }
        let length = |[x, y, z]: [f64; 3]| x.hypot(y).hypot(z);
        if length(axis) <= 0.0 {
            return Err(invalid("axis", Requirement::Positive));
        }
        if let Some(normal) = mirror
            && length(normal) <= 0.0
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
        let [x, y, z] = finite(node, number, self.step.map(|v| ("step", v)))?;
        if x.hypot(y).hypot(z) <= 0.0 {
            return Err(GraphError::invalid(node, "step", Requirement::Positive));
        }
        copies(node, number(self.count)?)?;
        check_operands(node, &self.operand)
    }
}

/// `value`, the node's `parameter`, refused unless finite: the one check of finiteness every
/// value and list of a node goes through ([`finite`], [`finite_all`]).
pub(crate) fn finite_number(
    node: NodeId,
    parameter: &'static str,
    value: f64,
) -> Result<f64, GraphError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(GraphError::invalid(node, parameter, Requirement::Finite))
    }
}

/// What the node's named values come to, all of them found by `number` before any is
/// checked, then each refused in order unless finite, naming its parameter.
fn finite<const N: usize>(
    node: NodeId,
    number: Numbers<'_>,
    named: [(&'static str, Value); N],
) -> Result<[f64; N], GraphError> {
    let mut out = [0.0; N];
    for (slot, (_, value)) in out.iter_mut().zip(named) {
        *slot = number(value)?;
    }
    for ((parameter, _), value) in named.iter().zip(out) {
        finite_number(node, parameter, value)?;
    }
    Ok(out)
}

/// Refuses the node's list `parameter` unless each of its numbers is finite.
pub(crate) fn finite_all<'a>(
    node: NodeId,
    parameter: &'static str,
    values: impl IntoIterator<Item = &'a f64>,
) -> Result<(), GraphError> {
    values.into_iter().try_for_each(|v| finite_number(node, parameter, *v).map(|_| ()))
}

/// The node's named value, refused unless finite, then unless positive.
fn finite_positive(
    node: NodeId,
    number: Numbers<'_>,
    named: (&'static str, Value),
) -> Result<f64, GraphError> {
    let [value] = finite(node, number, [named])?;
    positive_number(node, named.0, value)
}

/// `value`, the node's `parameter`, refused unless finite, then unless above zero.
pub(crate) fn positive_number(
    node: NodeId,
    parameter: &'static str,
    value: f64,
) -> Result<f64, GraphError> {
    finite_number(node, parameter, value)?;
    if value <= 0.0 {
        return Err(GraphError::invalid(node, parameter, Requirement::Positive));
    }
    Ok(value)
}

/// Checks that each of a composite's parameters, the node `id`'s, is a parameter node.
fn parameters_only<'g>(
    id: NodeId,
    composite: &Composite,
    get: &impl Fn(NodeId) -> Option<&'g Node>,
) -> Result<(), GraphError> {
    for operand in composite.parameters() {
        if !matches!(get(*operand), Some(Node::Parameter(_))) {
            return Err(GraphError::NotAParameter { node: id, operand: *operand });
        }
    }
    Ok(())
}

/// A profile's curve, an operand making a curve; none for a polygon.
fn profile_curve(profile: &Profile) -> Vec<(NodeId, Kind)> {
    match profile {
        Profile::Curve(c) => vec![(*c, Kind::Curve)],
        Profile::Polygon(_) => Vec::new(),
    }
}

/// A declared Lipschitz constant, refused below one: no distance changes more slowly.
fn at_least_one_lipschitz(node: NodeId, lipschitz: f64) -> Result<(), GraphError> {
    if lipschitz < 1.0 {
        return Err(GraphError::invalid(node, "lipschitz", Requirement::AtLeastOne));
    }
    Ok(())
}

/// A count of copies, `count` as a whole number, one or more, within `u32`.
pub(crate) fn copies(node: NodeId, count: f64) -> Result<u32, GraphError> {
    let invalid = |requirement| GraphError::invalid(node, "count", requirement);
    finite_number(node, "count", count)?;
    if count <= 0.0 {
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
/// ρ ≥ 0 and meets the axis only along runs of its spans (ADR-0012, amended 2026-12-27).
fn turned_curve(id: NodeId, curve: NodeId, c: &Curve, closed: bool) -> Result<(), GraphError> {
    let invalid = |parameter, requirement| GraphError::invalid(id, parameter, requirement);
    if !closed {
        if c.points().iter().any(|[rho, _]| *rho <= 0.0) {
            return Err(invalid("meridian", Requirement::Positive));
        }
        return Ok(());
    }
    if c.points().iter().any(|[rho, _]| *rho < 0.0) {
        return Err(invalid("profile", Requirement::NonNegative));
    }
    if !c.meets_axis_along_spans() {
        return Err(GraphError::ProfileOnAxis { node: id, operand: curve });
    }
    Ok(())
}

/// A closed polygon in the (ρ, z) half-plane, ρ the distance from the z axis, turned a full
/// turn about the z axis. Its profile is checked as an extrusion's, every vertex's ρ is at
/// least zero, and a vertex on the axis ends an edge on it.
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
            return Err(GraphError::invalid(node, "profile", Requirement::NonNegative));
        }
        let on = |[rho, _]: &[f64; 2]| *rho <= 0.0;
        let before = polygon.iter().cycle().skip(polygon.len().saturating_sub(1));
        let after = polygon.iter().cycle().skip(1);
        let lone = polygon
            .iter()
            .zip(before.zip(after))
            .position(|(here, (before, after))| on(here) && !on(before) && !on(after));
        match lone {
            Some(vertex) => Err(GraphError::VertexOnAxis { node, vertex }),
            None => Ok(()),
        }
    }

    /// Whether its profile, the curve `curve` where it refers to one, meets the axis along no
    /// more than one run: with more its solid's surface is not in one piece, which no B-rep is
    /// built of (ADR-0012, amended 2026-12-27).
    fn is_one_piece(&self, curve: Option<&crate::Curve>) -> bool {
        let runs = match &self.profile {
            Profile::Polygon(polygon) => {
                let edges = polygon.iter().zip(polygon.iter().cycle().skip(1));
                let on: Vec<bool> = edges.map(|([a, _], [b, _])| *a <= 0.0 && *b <= 0.0).collect();
                crate::curve::runs(&on)
            }
            Profile::Curve(_) => curve.map_or(0, crate::Curve::runs_on_axis),
        };
        runs <= 1
    }
}
