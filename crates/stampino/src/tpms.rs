//! Sheets of triply periodic minimal surfaces, cut by a solid (ARCHITECTURE.md §5.1,
//! ADR-0033).
//!
//! A sheet of thickness T is the distance to the surface less T/2, the surface being the
//! zero set of a periodic field f. f is no distance, so the sheet is made from the
//! surface's mesh: f scaled down, g = f(kp)/(k√3), is rasterized with every leaf-sized
//! region of a box a leaf, meshed by surface nets, and the sheet's value at a voxel is the
//! distance to that mesh less T/2. g's scale only keeps its values near the band's; no
//! region is classified by it. The box reaches past the solid's leaves and tiles by the
//! band, T/2 and a leaf, so that the mesh's false surface where g's leaves meet its
//! background lies beyond the reach of every voxel the sheet is valued at.
//!
//! The mesh is kept, as a [`SheetField`], where Hermite data is asked for: the sheet's
//! value at any point is the same distance, and its normal the surface's own (ADR-0020).

use std::f64::consts::TAU;

use brodo::grid::Grid;
use brodo::topology::Topology;
use brodo::tree::Coord;
use stampino_param::{NodeId, TpmsKind};

use crate::Face;
use crate::error::EvalError;
use crate::foot;
use crate::grid::csg;
use crate::grid::layers::{
    self, Edit, LEAF_EDGE, Layers, Tag, apply, region_origin, sampled, to_f32,
};
use crate::grid::mesh::grid_mesh;
use crate::grid::nearest::Nearest;
use crate::raster::Bounds;
use crate::scalar::{self, Dual, Probe};
use crate::settings::Settings;
use crate::transform::Rotation;
use crate::vector::{SQRT_3, sub, unit};

/// √3, by which g is scaled below f's change: the largest |∇f|/k sampled over a period on
/// all three surfaces (`spikes/q10-tpms`), a bound on Schwarz P alone. It sets no region's
/// class, so it need not be one.
const SCALE: f64 = SQRT_3;

/// A sheet's parameters, as its graph's values came to.
#[derive(Clone, Copy)]
pub(crate) struct Sheet {
    /// The surface.
    pub(crate) kind: TpmsKind,
    /// The period along each axis.
    pub(crate) period: f64,
    /// The thickness.
    pub(crate) thickness: f64,
}

impl Sheet {
    /// f at `p`, unturned: the surface's field at 2π p / period.
    pub(crate) fn field(&self, p: [f64; 3]) -> f64 {
        let [x, y, z] = p.map(|c| c * TAU / self.period);
        let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
        match self.kind {
            TpmsKind::Gyroid => sx * cy + sy * cz + sz * cx,
            TpmsKind::SchwarzP => cx + cy + cz,
            TpmsKind::Diamond => sx * sy * sz + sx * cy * cz + cx * sy * cz + cx * cy * sz,
        }
    }

    /// ∇f at `p`, unturned, in closed form.
    fn gradient(&self, p: [f64; 3]) -> [f64; 3] {
        let k = TAU / self.period;
        let [x, y, z] = p.map(|c| c * k);
        let ((sx, cx), (sy, cy), (sz, cz)) = (x.sin_cos(), y.sin_cos(), z.sin_cos());
        let g = match self.kind {
            TpmsKind::Gyroid => [cx * cy - sz * sx, cy * cz - sx * sy, cz * cx - sy * sz],
            TpmsKind::SchwarzP => [-sx, -sy, -sz],
            TpmsKind::Diamond => [
                cx * sy * sz + cx * cy * cz - sx * sy * cz - sx * cy * sz,
                sx * cy * sz - sx * sy * cz + cx * cy * cz - cx * sy * sz,
                sx * sy * cz - sx * cy * sz - cx * sy * sz + cx * cy * cz,
            ],
        };
        g.map(|c| c * k)
    }

    /// The point of the surface f = 0 nearest `p`, unturned, found from `start` near it by
    /// [`foot::foot`], its stop a part of the period; none where it finds none.
    fn foot(&self, p: [f64; 3], start: [f64; 3]) -> Option<[f64; 3]> {
        let surface =
            |x| Ok::<_, std::convert::Infallible>(Some((self.field(x), self.gradient(x))));
        foot::foot(surface, p, start, self.period).unwrap_or_else(|never| match never {})
    }

    /// How far past a solid's regions the box of g's leaves reaches: the band, half the
    /// thickness and a leaf.
    pub(crate) fn margin(&self, settings: &Settings) -> f64 {
        settings.band_width() + 0.5 * self.thickness + LEAF_EDGE as f64 * settings.voxel_size()
    }
}

/// `body` cut to the sheet `sheet` turned by `angle`: at every voxel of its leaves and
/// tiles the larger of its value and the sheet's. The sheet's source, if `tag` keeps it, is
/// its number where its value decides.
///
/// The sheet is held as its negation in a grid with a leaf at each of `body`'s leaves and
/// tiles, and taken out of `body` (`csg::join`'s difference): the larger of `body`'s value and the
/// sheet's. Where `body` is the background so is the result, so the grid's background is
/// never read.
///
/// # Errors
///
/// The sheet's field is handed back too, its mesh with it, unless `body` has no regions.
///
/// # Errors
///
/// [`EvalError::OutOfRange`] if the box of g's leaves passes brodo's coordinates; those of
/// [`surface_nets`]; brodo's errors from editing and reading the grids.
pub(crate) fn cut(
    node: NodeId,
    body: Layers,
    (sheet, angle): (Sheet, f64),
    settings: &Settings,
    tag: Tag,
) -> Result<(Layers, Option<SheetField>), EvalError> {
    let Some(origins) = regions_of(body.sdf.topology())? else {
        return Ok((body, None));
    };
    let (band, rotation) = (settings.band_width(), Rotation::about_z(angle));
    let g = mid_surface(node, &origins, sheet, rotation, settings)?;
    let mesh = grid_mesh(&g, &settings.voxel_to_world())?;
    let reach = band + 0.5 * sheet.thickness;
    // Cubes of half the reach, which set the search's speed and no value: of eight voxels,
    // two, one, the reach and half of it, the fastest across five sheets (ADR-0033).
    let nearest = Nearest::new(mesh, 0.5 * reach);
    let mut negated = Layers::new(to_f32(band), tag.is_some())?;
    let edits: Vec<Edit> = origins.iter().copied().map(Edit::Activate).collect();
    negated.edit(&edits)?;
    if let (Some(sources), Some(number)) = (&mut negated.sources, tag) {
        sources.par_update_leaves(|_, _, out| -> Result<(), EvalError> {
            out.fill(number);
            Ok(())
        })?;
    }
    let field = SheetField { sheet, rotation, nearest, reach };
    negated.sdf.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            *value = sampled(-field.signed(settings.centre(v)), band)?;
        }
        Ok(())
    })?;
    Ok((csg::join(csg::Boolean::Difference, body, &negated)?, Some(field)))
}

/// A sheet's field at any point, from the mesh its voxels were valued from: the same
/// distance less half the thickness, out to the same reach (ADR-0020).
pub(crate) struct SheetField {
    sheet: Sheet,
    rotation: Rotation,
    nearest: Nearest,
    reach: f64,
}

impl SheetField {
    /// The field at `p`, as the sheet's voxels have it before clamping.
    pub(crate) fn at(&self, p: [f64; 3]) -> f64 {
        self.nearest.distance(p, self.reach) - 0.5 * self.sheet.thickness
    }

    /// The field at `p` as a shape's is taken (ADR-0044 item 1): where it is zero, ±ε by its
    /// slope along the probe, the sheet being in place.
    pub(crate) fn signed(&self, p: [f64; 3]) -> f64 {
        let value = self.at(p);
        if value != 0.0 {
            return value;
        }
        scalar::signed(value, self.dual(p, &scalar::probe()).slopes)
    }

    /// The field at `p`, as evaluated, and as its gradient the sheet's as defined, the
    /// distance to the surface f = 0 less T/2: the unit direction from the surface's point
    /// nearest `p` to `p` (ADR-0020). That point is found from the mesh's nearest point;
    /// NaN where it is not found, or `p` lies on the surface.
    pub(crate) fn dual(&self, p: [f64; 3], probe: &Probe) -> Dual {
        let (d, foot) = self.nearest.nearest(p, self.reach);
        let value = d - 0.5 * self.sheet.thickness;
        let local = self.rotation.invert(p);
        let found = foot.and_then(|q| self.sheet.foot(local, self.rotation.invert(q)));
        let gradient = found.map_or([f64::NAN; 3], |x| self.rotation.apply(unit(sub(local, x))));
        Dual::new(value, gradient, probe)
    }

    /// The face deciding at `p`: the side of the surface it lies on, `side +` where f ≥ 0,
    /// `side −` where f < 0. Its normal is the field's gradient as evaluated, the direction
    /// from the mesh's nearest point to `p`, which points the way the field grows wherever
    /// the surface's normal does not (ADR-0020); NaN where there is none.
    pub(crate) fn face(&self, p: [f64; 3]) -> Face {
        let (d, foot) = self.nearest.nearest(p, self.reach);
        let normal = match foot {
            Some(q) if d > 0.0 => sub(p, q).map(|c| c / d),
            _ => [f64::NAN; 3],
        };
        let positive = self.sheet.field(self.rotation.invert(p)) >= 0.0;
        Face { ordinal: if positive { 0 } else { 1 }, normal }
    }
}

/// The origins of `t`'s leaves and tiles, all leaf-sized; none if it has neither.
fn regions_of(t: &Topology) -> Result<Option<Vec<Coord>>, EvalError> {
    let origins = layers::origins(t)?;
    Ok(if origins.is_empty() { None } else { Some(origins) })
}

/// g turned by `rotation`, rasterized with a leaf at every leaf-sized region of the box of
/// `origins`' regions grown by the sheet's margin, a grid to mesh.
fn mid_surface(
    node: NodeId,
    origins: &[Coord],
    sheet: Sheet,
    rotation: Rotation,
    settings: &Settings,
) -> Result<Grid<f32>, EvalError> {
    let (h, band) = (settings.voxel_size(), settings.band_width());
    let steps = (sheet.margin(settings) / (LEAF_EDGE as f64 * h)).ceil();
    #[expect(clippy::cast_possible_truncation, reason = "a margin of a few leaves")]
    let grow = steps as i64 * LEAF_EDGE;
    let (mut lo, mut hi) = ([i64::MAX; 3], [i64::MIN; 3]);
    for o in origins {
        for axis in 0..3 {
            lo[axis] = lo[axis].min(i64::from(o[axis]) - grow);
            hi[axis] = hi[axis].max(i64::from(o[axis]) + grow);
        }
    }
    // Each origin is a leaf's, and so is `grow`: the regions are those of leaf-sized steps.
    let [lo, hi] = [lo, hi].map(|c| c.map(|c| c.div_euclid(LEAF_EDGE)));
    let mut edits = Vec::new();
    for z in lo[2]..=hi[2] {
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                let o = [x, y, z].map(|r| r * LEAF_EDGE);
                let origin = region_origin(o).ok_or(EvalError::OutOfRange { node })?;
                edits.push(Edit::Activate(origin));
            }
        }
    }
    let mut grid = Grid::new(to_f32(band));
    grid.edit(|e| apply(e, &edits))?;
    let k = TAU / sheet.period;
    grid.par_update_leaves(|t, n, out| -> Result<(), EvalError> {
        for (v, value) in t.leaf_voxels(n)?.zip(out.iter_mut()) {
            let g = sheet.field(rotation.invert(settings.centre(v))) / (k * SCALE);
            *value = sampled(g, band)?;
        }
        Ok(())
    })?;
    Ok(grid)
}

/// The box of g's leaves for a solid within `body`, the turned box of the shapes it
/// reaches: `body` grown by the sheet's margin, to count before anything is allocated.
pub(crate) fn mesh_bounds(body: &Bounds, sheet: Sheet, settings: &Settings) -> Bounds {
    let m = sheet.margin(settings) + LEAF_EDGE as f64 * settings.voxel_size();
    Bounds { lo: body.lo.map(|c| c - m), hi: body.hi.map(|c| c + m) }
}
