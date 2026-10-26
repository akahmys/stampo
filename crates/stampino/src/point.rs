//! A graph's field at any point (ARCHITECTURE.md §5.4, ADR-0020): beside the grid joins, for
//! the points Hermite data needs and no grid holds.
//!
//! The instances the root reaches are walked in the order evaluation takes them, each shape's
//! field taken at the point turned back by its angle, a union's or a pattern's parts joined
//! by the smaller in their order, a difference by the larger of the first and the negation
//! of the second, as `csg` joins grids. Each shape's value clamped to the band and rounded
//! to `f32`, it is the SDF's value at a voxel's centre, bit for bit: clamping and rounding
//! keep order, so they commute with the smaller and the larger.

use std::collections::BTreeMap;

use stampino_param::{Graph, GraphError, Node, NodeId};

use crate::error::EvalError;
use crate::scalar::{Dual, Scalar};
use crate::settings::Settings;
use crate::transform::Rotation;
use crate::{Instance, ShapeField, parts, shape_field, uses};

/// One instance's part in the field, its parts by their places among the steps.
enum Step<'g> {
    /// A shape's field, turned by its angle.
    Shape(ShapeField<'g>, Rotation),
    /// The smaller of the parts, in their order.
    Union(Vec<usize>),
    /// The larger of the first and the negation of the second.
    Difference([usize; 2]),
}

/// The field of a graph's root, ready to evaluate at any point.
pub(crate) struct Pointwise<'g> {
    /// The steps, each after those it joins, the root's last, each with its node.
    steps: Vec<(NodeId, Step<'g>)>,
    /// The band's half-width, in world units.
    band: f64,
    /// The root.
    root: NodeId,
}

impl<'g> Pointwise<'g> {
    /// The field of `root` in `graph`, under `settings`.
    ///
    /// # Errors
    ///
    /// Those of [`crate::evaluate`] in finding the instances and the shapes' fields.
    pub(crate) fn new(
        graph: &'g Graph,
        root: NodeId,
        settings: &Settings,
    ) -> Result<Self, EvalError> {
        let order = uses(graph, (root, 0.0_f64.to_bits()), settings)?;
        let mut places: BTreeMap<Instance, usize> = BTreeMap::new();
        let mut steps = Vec::with_capacity(order.len());
        for (k, (id, bits)) in order.into_keys().enumerate() {
            let node = graph.get(id)?;
            let angle = f64::from_bits(bits);
            let joined = |graph: &Graph| -> Result<Vec<usize>, EvalError> {
                let found = parts(graph, id, node, angle)?
                    .into_iter()
                    .map(|part| places.get(&part).copied().ok_or(GraphError::UnknownNode(part.0)));
                Ok(found.collect::<Result<_, _>>()?)
            };
            let step = match node {
                Node::Union(_) | Node::CircularPattern(_) | Node::Composite(_) => {
                    Step::Union(joined(graph)?)
                }
                Node::Difference(_) => {
                    let [from, minus] = joined(graph)?[..] else {
                        return Err(GraphError::UnknownNode(id).into());
                    };
                    Step::Difference([from, minus])
                }
                Node::Cylinder(_)
                | Node::Extrusion(_)
                | Node::Revolution(_)
                | Node::Thickening(_)
                | Node::Scroll(_)
                | Node::Curve(_)
                | Node::Law(_)
                | Node::MeridionalMap(_)
                | Node::OnMap(_)
                | Node::Ruled(_)
                | Node::Parameter(_)
                | Node::Formula(_) => {
                    Step::Shape(shape_field(graph, id, node)?, Rotation::about_z(angle))
                }
            };
            places.insert((id, bits), k);
            steps.push((id, step));
        }
        Ok(Self { steps, band: settings.band_width(), root })
    }

    /// The field at `p`, each shape's value clamped to the band and rounded to `f32`, as the
    /// grids hold it: the SDF's value where `p` is a voxel's centre.
    pub(crate) fn sampled(&self, p: [f64; 3]) -> Result<f32, EvalError> {
        let band = self.band;
        self.join(|field, rotation| {
            Ok(<f32 as Scalar>::from_f64(field.at(rotation.invert(p))?.clamp(-band, band)))
        })
    }

    /// The field at `p`, unclamped.
    pub(crate) fn phi(&self, p: [f64; 3]) -> Result<f64, EvalError> {
        self.join(|field, rotation| field.at(rotation.invert(p)))
    }

    /// The field at `p` and its gradient, of the term the joins chose. A field found
    /// numerically has no gradient here: NaN, so that it is never taken for one.
    pub(crate) fn gradient(&self, p: [f64; 3]) -> Result<Dual, EvalError> {
        self.join(|field, rotation| {
            let q = rotation.invert(p);
            Ok(match field {
                ShapeField::Closed(closed) => {
                    let [x, y, z] = [0, 1, 2].map(|axis| q.get(axis).copied().unwrap_or(0.0));
                    let local = closed.at([
                        Dual::variable(x, 0),
                        Dual::variable(y, 1),
                        Dual::variable(z, 2),
                    ]);
                    // ∇(φ ∘ R⁻¹) = R ∇φ, R a turn.
                    Dual { value: local.value, gradient: rotation.apply(local.gradient) }
                }
                ShapeField::Numeric { .. } => Dual { value: field.at(q)?, gradient: [f64::NAN; 3] },
            })
        })
    }

    /// The root's value, each shape's by `shape`, joined step by step.
    fn join<T: Scalar>(
        &self,
        shape: impl Fn(&ShapeField<'g>, Rotation) -> Result<T, EvalError>,
    ) -> Result<T, EvalError> {
        let mut values: Vec<T> = Vec::with_capacity(self.steps.len());
        let mut root = None;
        for (id, step) in &self.steps {
            let at = |k: &usize| values.get(*k).copied().ok_or(GraphError::UnknownNode(*id));
            let value = match step {
                Step::Shape(field, rotation) => shape(field, *rotation)?,
                Step::Union(parts) => {
                    let mut parts = parts.iter();
                    let first = at(parts.next().ok_or(GraphError::UnknownNode(*id))?)?;
                    parts.try_fold(first, |joined, k| at(k).map(|v| joined.smaller(v)))?
                }
                Step::Difference([from, minus]) => at(from)?.larger(-at(minus)?),
            };
            values.push(value);
            root = Some(value);
        }
        Ok(root.ok_or(GraphError::UnknownNode(self.root))?)
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use brodo::grid::Grid;
    use stampino_param::{
        CircularPattern, Composite, Curve, Cylinder, Difference, Extrusion, Graph, Law,
        MeridionalMap, Node, NodeId, OnMap, Parameter, Profile, Revolution, Ruled, Scroll,
        Thickening, Union, Value,
    };

    use super::Pointwise;
    use crate::{Settings, Unit, evaluate};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// The field at every leaf voxel's centre is the SDF's value there, bit for bit.
    fn matches_the_grid(graph: &Graph, root: NodeId, h: f64) -> Result<usize, BoxError> {
        let settings = Settings::new(h, Settings::DEFAULT_BAND, Unit::Millimetre)?;
        let grid: Grid<f32> = evaluate(graph, root, &settings)?.grid;
        let field = Pointwise::new(graph, root, &settings)?;
        let (t, f) = (grid.topology(), grid.field());
        let mut voxels = 0;
        for n in t.leaf_numbers() {
            for (v, want) in t.leaf_voxels(n)?.zip(f.leaf(t, n)?) {
                let got = field.sampled(settings.centre(v))?;
                assert_eq!(got.to_bits(), want.to_bits(), "{v:?}: {got} instead of {want}");
                voxels += 1;
            }
        }
        Ok(voxels)
    }

    fn square(c: [f64; 2], s: f64) -> Vec<[f64; 2]> {
        let [x, y] = c;
        vec![[x - s, y - s], [x + s, y - s], [x + s, y + s], [x - s, y + s]]
    }

    #[test]
    fn shapes_in_closed_form_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new();
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let triangle = vec![[0.0, 0.0], [4.0, 1.0], [1.0, 3.5]];
        let extrusion = graph.add(Node::Extrusion(Extrusion::new(triangle, -1.0, 2.0)))?;
        let ring = vec![[2.0, 0.0], [4.0, 0.0], [4.0, 2.0], [2.0, 2.0]];
        let revolution = graph.add(Node::Revolution(Revolution::new(ring)))?;
        for root in [cylinder, extrusion, revolution] {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000);
        }
        Ok(())
    }

    #[test]
    fn joins_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new();
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 7.0)))?;
        let union = graph.add(Node::Union(Union::new(vec![block, cylinder, block])))?;
        let difference = graph.add(Node::Difference(Difference::new(block, cylinder)))?;
        let pin = graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0), 0.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
        let hub = graph.add(Node::Union(Union::new(vec![pattern, cylinder])))?;
        let nested = graph.add(Node::CircularPattern(CircularPattern::new(hub, 2)))?;
        let r = graph.add(Node::Parameter(Parameter::new("r", 1.0)))?;
        let composite = graph.add(Node::Composite(Composite::new("ring", vec![r, nested])))?;
        for root in [union, difference, pattern, composite] {
            assert!(matches_the_grid(&graph, root, 0.5)? > 1000);
        }
        Ok(())
    }

    #[test]
    fn fields_found_numerically_match_the_grid() -> Result<(), BoxError> {
        let mut graph = Graph::new();
        let circle = graph.add(Node::Curve(Curve::circle([1.0, 0.5], 2.0)))?;
        let extruded =
            graph.add(Node::Extrusion(Extrusion::of(Profile::Curve(circle), 0.0, 2.0)))?;
        let section = graph.add(Node::Curve(Curve::circle([4.0, 1.0], 1.0)))?;
        let torus = graph.add(Node::Revolution(Revolution::of(Profile::Curve(section))))?;
        let [rho, scale] =
            [Law::linear(6.0, 7.0), Law::linear(1.0, 1.5)].map(|l| graph.add(Node::Law(l)));
        let scroll = graph.add(Node::Scroll(Scroll::new(
            Profile::Curve(circle),
            [rho?, scale?],
            0.0,
            [Value::Number(0.0), Value::Number(4.0)],
            1.5,
        )))?;
        let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.4, 1.0]])))?;
        let mut paths = Vec::new();
        for z in [0.0, 3.0] {
            let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
            let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
            paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
        }
        let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
        let law = graph.add(Node::Law(Law::linear(0.4, 1.2)))?;
        let blade = graph.add(Node::Thickening(Thickening::new(surface, law, 1.3)))?;
        for root in [extruded, torus, scroll, blade] {
            assert!(matches_the_grid(&graph, root, 1.0)? > 1000);
        }
        Ok(())
    }

    /// How far a gradient may be from central differences of step 10⁻⁶: their error, of
    /// the second order in the step, and their rounding, about 10⁻¹⁶/10⁻⁶.
    const DIFFERENCES: f64 = 1e-6;

    /// At points of a lattice through the shapes, off its planes, the gradient's value is
    /// the field's, bit for bit, and its gradient the field's central differences, wherever
    /// the one-sided differences agree: away from the edges, corners and the medial axis,
    /// where the field has no gradient.
    fn gradients_match_differences(field: &Pointwise<'_>) -> Result<usize, BoxError> {
        let e = 1e-6;
        let mut compared = 0;
        for k in 0..(40 * 40 * 20) {
            let p = [k % 40, k / 40 % 40, k / 1600].map(|i| -5.0 + 0.27 * f64::from(i) + 0.013);
            let got = field.gradient(p)?;
            assert_eq!(got.value.to_bits(), field.phi(p)?.to_bits(), "{p:?}");
            let mut smooth = true;
            let mut central = [0.0; 3];
            for (axis, c) in central.iter_mut().enumerate() {
                let moved = |by: f64| {
                    let mut q = p;
                    if let Some(x) = q.get_mut(axis) {
                        *x += by;
                    }
                    field.phi(q)
                };
                let (ahead, here, behind) = (moved(e)?, moved(0.0)?, moved(-e)?);
                smooth &= ((ahead - here) - (here - behind)).abs() < 0.1 * e;
                *c = (ahead - behind) / (2.0 * e);
            }
            if smooth {
                for (g, c) in got.gradient.iter().zip(central) {
                    assert!(
                        (g - c).abs() < DIFFERENCES,
                        "{p:?}: {:?} against {central:?}",
                        got.gradient
                    );
                }
                compared += 1;
            }
        }
        Ok(compared)
    }

    #[test]
    fn gradients_in_closed_form_are_the_field_s() -> Result<(), BoxError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?;
        let mut graph = Graph::new();
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 4.0)))?;
        let block =
            graph.add(Node::Extrusion(Extrusion::new(square([2.0, 1.0], 2.5), 1.0, 3.0)))?;
        let ring = vec![[1.0, -1.0], [4.0, 0.0], [3.0, 2.0], [1.5, 1.0]];
        let revolution = graph.add(Node::Revolution(Revolution::new(ring)))?;
        let union = graph.add(Node::Union(Union::new(vec![block, cylinder])))?;
        let difference = graph.add(Node::Difference(Difference::new(cylinder, block)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(block, 3)))?;
        for root in [cylinder, block, revolution, union, difference, pattern] {
            let compared = gradients_match_differences(&Pointwise::new(&graph, root, &settings)?)?;
            assert!(compared > 20_000, "{compared} points compared");
        }
        Ok(())
    }

    /// Worked out by hand: on a cylinder's side the gradient is (x, y, 0)/ρ; outside the
    /// face x = 5 of a pin it is (1, 0, 0), and turned by a pattern's third copy, 2π/3, the
    /// point and the gradient turn with it.
    #[test]
    fn gradients_worked_out_by_hand() -> Result<(), BoxError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND, Unit::Millimetre)?;
        let mut graph = Graph::new();
        let cylinder = graph.add(Node::Cylinder(Cylinder::new(3.0, 0.0, 6.0)))?;
        let pin = graph.add(Node::Extrusion(Extrusion::new(square([4.0, 0.5], 1.0), 0.0, 3.0)))?;
        let pattern = graph.add(Node::CircularPattern(CircularPattern::new(pin, 3)))?;
        let (s, c) = 0.7_f64.sin_cos();
        let side =
            Pointwise::new(&graph, cylinder, &settings)?.gradient([3.5 * c, 3.5 * s, 2.0])?;
        let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
        assert!(near(side.gradient, [c, s, 0.0]), "{:?}", side.gradient);
        let (s, c) = (std::f64::consts::TAU / 3.0).sin_cos();
        let turn = |[x, y, z]: [f64; 3]| [c * x - s * y, s * x + c * y, z];
        let face = Pointwise::new(&graph, pattern, &settings)?.gradient(turn([5.5, 0.5, 1.5]))?;
        assert!(near(face.gradient, turn([1.0, 0.0, 0.0])), "{:?}", face.gradient);
        assert!((face.value - 0.5).abs() < 1e-12, "{}", face.value);
        Ok(())
    }
}
