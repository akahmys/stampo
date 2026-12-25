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
use stampo_param::{Graph, NodeId, Role};

use crate::error::EvalError;
use crate::grid::layers::{Edit, Fate, apply, fate, set_tiles, to_f32};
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
                band = band.max(voxels(join.reach(), settings)?);
            }
        }
    }
    if band == settings.band() {
        return Ok(*settings);
    }
    settings.with_band(band)
}

/// ⌈`r`/h⌉, h the settings' voxel, as a band's voxels; one more where that band, as the
/// `f32` a grid holds it in, rounds below `r`, as 0.7 at a voxel of 0.1 does: pentola joins
/// no blend whose reach passes the band held (ADR-0060).
fn voxels(r: f64, settings: &Settings) -> Result<u32, EvalError> {
    let h = settings.voxel_size();
    let v = (r / h).ceil();
    let v = if f64::from(to_f32(v * h)) < r { v + 1.0 } else { v };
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
/// an offset's are, a tile's value the band's inside, the background the band's.
///
/// # Errors
///
/// brodo's errors from reading and building the grids.
pub(crate) fn narrowed(wide: &Grid<f32>, settings: &Settings) -> Result<Grid<f32>, EvalError> {
    let band = to_f32(settings.band_width());
    let t = wide.topology();
    let (mut leaves, mut tiles) = (Vec::new(), Vec::new());
    for n in t.leaf_numbers() {
        let o = t.leaf_origin(n)?;
        match fate(wide.field().leaf(t, n)?, |v| v.abs() < band) {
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
    let mut out = Grid::new(band);
    out.edit(|e| apply(e, &edits))?;
    out.par_update_leaves(|t, n, values| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(values.iter_mut()) {
            *value = wide.value_at(v)?.clamp(-band, band);
        }
        Ok(())
    })?;
    set_tiles(&mut out, |_, _| Ok(-band))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use brodo::grid::Grid;
    use stampo_param::{Cylinder, Extrusion, Graph, Intersection, Node, Transform, Union};

    use super::{narrowed, voxels};
    use crate::grid::csg::Join;
    use crate::{Settings, Unit, sdf_grid};

    type BoxError = Box<dyn Error + Send + Sync>;

    /// The band found for a radius or a bevel, as the grid's `f32` holds it, reaches it, and
    /// is no more than a voxel past the least that does: radii and bevels of whole tenths, a
    /// voxel of 0.1, some of whose bands round below them.
    #[test]
    fn the_band_held_reaches_every_join() -> Result<(), BoxError> {
        let settings = Settings::new(0.1, 3)?;
        let mut rounded = 0;
        for k in 1..=200_u32 {
            let r = f64::from(k) / 10.0;
            for join in [Join::Round(r), Join::Bevel(r, r), Join::Bevel(r, 0.3)] {
                let reach = join.reach();
                let band = voxels(reach, &settings)?;
                let held = f64::from(crate::grid::layers::to_f32(f64::from(band) * 0.1));
                assert!(held >= reach, "{join:?}: a band held of {held}");
                assert!(held < reach + 0.2, "{join:?}: a band held of {held}, too wide");
                rounded += u32::from(f64::from(band) > (reach / 0.1).ceil());
            }
        }
        assert!(rounded > 0, "no band rounds below its join's reach");
        Ok(())
    }

    /// Evaluated at a band of 9 and narrowed to 3, an SDF has the values evaluation at 3
    /// gives, bit for bit, at every voxel; no leaf it keeps lies wholly past the band on one
    /// side. The graph, a box and a cylinder through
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
        let direct = sdf_grid(&graph, root, &narrow, None)?;
        let made = narrowed(&sdf_grid(&graph, root, &wide, None)?, &narrow)?;
        let band = direct.field().background();
        assert_eq!(made.field().background().to_bits(), band.to_bits(), "the background");
        let (mut inside, mut outside, mut within) = (0, 0, 0);
        for z in -12..40 {
            for y in -50..50 {
                for x in -50..50 {
                    let v = [x, y, z];
                    let (a, b) = (direct.value_at(v)?, made.value_at(v)?);
                    assert_eq!(a.to_bits(), b.to_bits(), "{v:?}: {b} instead of {a}");
                    if a.abs() < band {
                        within += 1;
                    } else if a < 0.0 {
                        inside += 1;
                    } else {
                        outside += 1;
                    }
                }
            }
        }
        assert!(inside > 0 && outside > 0 && within > 0, "{inside} {outside} {within}");
        kept_leaves_reach_the_band(&made)?;
        assert!(made.topology().tile_count() > 0, "no tile");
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
