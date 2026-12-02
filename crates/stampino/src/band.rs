//! The band a graph is evaluated at, and the band narrowed back (ADR-0035).
//!
//! A blend of radius r differs from its hard Boolean only where both operands lie within r
//! of their surfaces, and gives one operand's value where the other lies farther: so
//! clamping its operands to any c ≥ r and its result to c commute. Its operands evaluated
//! at a band of at least ⌈r/h⌉ voxels, and of the evaluation's own, give its result exact
//! within that band; a blend among another's operands is so too, so no path needs more
//! than its widest blend. The whole graph is evaluated at the band, or at ⌈r·s/h⌉ for the
//! widest of its blends if wider, r placed at scale s, and the result narrowed to the band
//! once, at the root. A chamfer is held so by its reach, `Join::reach`, in r's place
//! (ADR-0054).

use brodo::grid::Grid;
use stampino_param::{Graph, NodeId, Role};

use crate::error::EvalError;
use crate::grid::layers::{Edit, Fate, Layers, fate, set_tiles, to_f32};
use crate::instance::{Place, Placements, uses};
use crate::settings::Settings;

/// `settings` with the band `root`'s blends and chamfers need: its own, or ⌈r·s/h⌉ for the
/// widest `root` reaches, a radius or a chamfer's reach r placed at scale s, if wider.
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
        if let Role::Joined(joined) = node.role() {
            let scale = placements.placement(id, place)?.scale();
            if let Some((_, join)) = crate::smooth(graph, joined, scale)? {
                band = band.max(voxels(join.reach(), settings.voxel_size())?);
            }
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
        let o = t.leaf_origin(n)?;
        match fate(grid.field().leaf(t, n)?, |v| v.abs() < band) {
            Fate::Leaf => leaves.push(o),
            Fate::Tile => tiles.push(o),
            Fate::Background => {}
        }
    }
    for n in t.tile_numbers() {
        tiles.push(t.tile(n)?.1);
    }
    let mut edits: Vec<Edit> = leaves.iter().map(|o| Edit::Activate(*o)).collect();
    edits.extend(tiles.iter().map(|o| Edit::AddTile(*o)));
    let mut out = Layers::new(band, wide.sources.is_some())?;
    out.edit(&edits)?;
    out.sdf.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            *value = grid.value_at(v)?.clamp(-band, band);
        }
        Ok(())
    })?;
    set_tiles(&mut out.sdf, |_, _| Ok(-band))?;
    if let (Some(narrow), Some(kept)) = (&mut out.sources, &wide.sources) {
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
    Ok(set_tiles(narrow, |o, _| Ok(kept.value_at(o)?))?)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use brodo::grid::Grid;
    use stampino_param::{Cylinder, Extrusion, Graph, Intersection, Node, Transform, Union};

    use super::narrowed;
    use crate::{Settings, Unit, layers};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// Evaluated at a band of 9 and narrowed to 3, an SDF has the values evaluation at 3
    /// gives, bit for bit, at every voxel, and the same sources within the band; no leaf it
    /// keeps lies wholly past the band on one side. The graph, a box and a cylinder through
    /// it intersected and united with a cylinder beside them, has tiles, leaves inside and
    /// out, and the background between.
    #[test]
    fn narrowing_gives_the_narrow_band_s_values() -> Result<(), BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let square = vec![[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]];
        let cube = graph.add(Node::Extrusion(Extrusion::new(square, 0.0, 12.0)))?;
        let through = graph.add(Node::Cylinder(Cylinder::new(9.0, -1.0, 13.0)))?;
        let common = graph.add(Node::Intersection(Intersection::new(cube, through)))?;
        let beside = graph.add(Node::Cylinder(Cylinder::new(3.0, -4.0, 4.0)))?;
        let moved = graph.add(Node::Transform(Transform::new(beside).moved([16.0, 0.0, 6.0])))?;
        let root = graph.add(Node::Union(Union::new(vec![common, moved])))?;
        let narrow = Settings::new(0.5, 3)?;
        let wide = Settings::new(0.5, 9)?;
        let direct = layers(&graph, root, &narrow, true, None)?.0;
        let evaluated = layers(&graph, root, &wide, true, None)?.0;
        let made = narrowed(&evaluated, &narrow)?;
        let (Some(want), Some(got)) = (&direct.sources, &made.sources) else {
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
        // Deep inside, which operand decides depends on the band, the values clamped to it
        // tying: a tile's source is the wide band's at its origin, not the narrow's.
        let Some(kept) = &evaluated.sources else { return Err("no sources".into()) };
        let t = got.topology();
        for n in t.tile_numbers() {
            let o = t.tile(n)?.1;
            let source = kept.value_at(o)?;
            assert!(source > 0, "{o:?}: no source to keep");
            assert_eq!(got.value_at(o)?, source, "{o:?}: a tile's source");
        }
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
