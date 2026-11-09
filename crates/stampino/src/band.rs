//! The band a graph is evaluated at, and the band narrowed back (ADR-0035).
//!
//! A blend of radius r differs from its hard Boolean only where both operands lie within r
//! of their surfaces, and gives one operand's value where the other lies farther: so
//! clamping its operands to any c ≥ r and its result to c commute. Its operands evaluated
//! at a band of at least ⌈r/h⌉ voxels, and of the evaluation's own, give its result exact
//! within that band; a blend among another's operands is so too, so no path needs more
//! than its widest blend. The whole graph is evaluated at the band, or at ⌈r·s/h⌉ for the
//! widest of its blends if wider, r placed at scale s, and the result narrowed to the band
//! once, at the root.

use brodo::grid::Grid;
use stampino_param::{Graph, Node, NodeId};

use crate::csg::Boolean;
use crate::error::EvalError;
use crate::instance::{Place, Placements, uses};
use crate::layers::{Edit, Layers, Sources, to_f32};
use crate::settings::Settings;

/// `settings` with the band `root`'s blends need: its own, or ⌈r·s/h⌉ for the widest blend
/// `root` reaches, a radius r placed at scale s, if wider.
///
/// # Errors
///
/// [`EvalError::BandNotFinite`] if the band passes `u32` or its width an `f32`; those of
/// finding the instances, as [`crate::evaluate`]'s.
pub(crate) fn widened(
    graph: &Graph,
    root: NodeId,
    settings: &Settings,
) -> Result<Settings, EvalError> {
    let mut placements = Placements::new();
    let instances = uses(graph, (root, Place::ROOT), settings, &mut placements)?;
    let mut band = settings.band();
    for &(id, place) in instances.keys() {
        let node = graph.get(id)?;
        if let Node::Blend(_) = node {
            let scale = placements.placement(id, place)?.scale();
            let Boolean::Blend(_, r) = Boolean::of(graph, node, scale)? else {
                return Err(EvalError::BandNotFinite);
            };
            band = band.max(voxels(r, settings.voxel_size())?);
        }
    }
    if band == settings.band() {
        return Ok(*settings);
    }
    settings.with_band(band)
}

/// ⌈`r`/`h`⌉, as a band's voxels.
fn voxels(r: f64, h: f64) -> Result<u32, EvalError> {
    let v = (r / h).ceil();
    if v.is_finite() && v <= f64::from(u32::MAX) {
        // Within u32's range and whole, checked above.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "checked")]
        Ok(v as u32)
    } else {
        Err(EvalError::BandNotFinite)
    }
}

/// `wide`, evaluated at a wider band, narrowed to `settings`' band: every value clamped to
/// it, a leaf holding no voxel within it made a tile inside or left to the background, as
/// an offset's are, a tile's value the band's inside, the background the band's. Sources
/// stay where their region does; a leaf made a tile keeps its first voxel's.
///
/// # Errors
///
/// brodo's errors from reading and building the grids; [`EvalError::SourcesApart`] if the
/// sources no longer match the SDF.
pub(crate) fn narrowed(wide: &Layers, settings: &Settings) -> Result<Layers, EvalError> {
    let band = to_f32(settings.band_width());
    let grid = &wide.sdf;
    let t = grid.topology();
    let (mut leaves, mut tiles) = (Vec::new(), Vec::new());
    for n in t.leaf_numbers() {
        let values = grid.field().leaf(t, n)?;
        let o = t.leaf_origin(n)?;
        if values.iter().any(|v| v.abs() < band) {
            leaves.push(o);
        } else if values.iter().all(|v| *v < 0.0) {
            tiles.push(o);
        } else if !values.iter().all(|v| *v > 0.0) {
            leaves.push(o);
        }
    }
    for n in t.tile_numbers() {
        tiles.push(t.tile(n)?.1);
    }
    let mut edits: Vec<Edit> = leaves.iter().map(|o| Edit::Activate(*o)).collect();
    edits.extend(tiles.iter().map(|o| Edit::AddTile(*o)));
    let sources = match &wide.sources {
        Sources::On(_) => Sources::On(Box::new(Grid::new(0))),
        Sources::Off => Sources::Off,
    };
    let mut out = Layers { sdf: Grid::new(band), sources };
    out.edit(&edits)?;
    out.sdf.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            *value = grid.value_at(v)?.clamp(-band, band);
        }
        Ok(())
    })?;
    let inside: Vec<_> = out.sdf.topology().tile_numbers().collect();
    for n in inside {
        out.sdf.set_tile(n, -band)?;
    }
    if let (Sources::On(narrow), Sources::On(kept)) = (&mut out.sources, &wide.sources) {
        copy_sources(narrow, kept)?;
    }
    Ok(out)
}

/// Every leaf voxel and tile of `narrow` given `kept`'s source there, a tile its origin's.
fn copy_sources(narrow: &mut Grid<u32>, kept: &Grid<u32>) -> Result<(), EvalError> {
    narrow.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            *value = kept.value_at(v)?;
        }
        Ok(())
    })?;
    let numbers: Vec<_> = narrow.topology().tile_numbers().collect();
    for n in numbers {
        let (_, o) = narrow.topology().tile(n)?;
        let source = kept.value_at(o)?;
        narrow.set_tile(n, source)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use brodo::grid::Grid;
    use stampino_param::{Cylinder, Extrusion, Graph, Intersection, Node, Transform, Union};

    use super::narrowed;
    use crate::layers::Sources;
    use crate::{Settings, Unit, layers};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// Evaluated at a band of 9 and narrowed to 3, an SDF has the values evaluation at 3
    /// gives, bit for bit, at every voxel, and the same sources within the band; no leaf it
    /// keeps lies wholly past the band on one side. The graph, a box and a cylinder through
    /// it intersected and united with a cylinder beside them, has tiles, leaves inside and
    /// out, and the background between.
    #[test]
    fn narrowing_gives_the_narrow_band_s_values() -> Result<(), BoxError> {
        let mut graph = Graph::new();
        let square = vec![[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]];
        let cube = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 12.0)))?;
        let through = graph.add(Node::Cylinder(Cylinder::new(9.0, -1.0, 13.0)))?;
        let common = graph.add(Node::Intersection(Intersection::new(cube, through)))?;
        let beside = graph.add(Node::Cylinder(Cylinder::new(3.0, -4.0, 4.0)))?;
        let moved = graph.add(Node::Transform(Transform::new(beside).moved([16.0, 0.0, 6.0])))?;
        let root = graph.add(Node::Union(Union::new(vec![common, moved])))?;
        let narrow = Settings::new(0.5, 3, Unit::Millimetre)?;
        let wide = Settings::new(0.5, 9, Unit::Millimetre)?;
        let direct = layers(&graph, root, &narrow, true, None)?.0;
        let made = narrowed(&layers(&graph, root, &wide, true, None)?.0, &narrow)?;
        let (Sources::On(want), Sources::On(got)) = (&direct.sources, &made.sources) else {
            return Err("no sources".into());
        };
        let band = direct.sdf.field().background();
        assert_eq!(made.sdf.field().background().to_bits(), band.to_bits(), "the background");
        let (mut inside, mut outside, mut within) = (0, 0, 0);
        for z in -12..40 {
            for y in -50..50 {
                for x in -50..50 {
                    let v = [x, y, z];
                    let (a, b) = (direct.sdf.value_at(v)?, made.sdf.value_at(v)?);
                    assert_eq!(a.to_bits(), b.to_bits(), "{v:?}: {b} instead of {a}");
                    if a.abs() < band {
                        within += 1;
                        assert_eq!(want.value_at(v)?, got.value_at(v)?, "{v:?}: the source");
                    } else if a < 0.0 {
                        inside += 1;
                    } else {
                        outside += 1;
                    }
                }
            }
        }
        assert!(inside > 0 && outside > 0 && within > 0, "{inside} {outside} {within}");
        kept_leaves_reach_the_band(&made.sdf)?;
        assert!(made.sdf.topology().tile_count() > 0, "no tile");
        Ok(())
    }

    /// Every leaf holds a voxel within the band, or voxels on both sides of it.
    fn kept_leaves_reach_the_band(grid: &Grid<f32>) -> Result<(), BoxError> {
        let (t, band) = (grid.topology(), grid.field().background());
        for n in t.leaf_numbers() {
            let values = grid.field().leaf(t, n)?;
            let within = values.iter().any(|v| v.abs() < band);
            let both = values.iter().any(|v| *v < 0.0) && values.iter().any(|v| *v > 0.0);
            assert!(within || both, "leaf {n:?} lies wholly past the band");
        }
        Ok(())
    }
}
