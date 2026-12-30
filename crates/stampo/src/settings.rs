//! Evaluation settings, and where a voxel lies in the world (ARCHITECTURE.md §5.1,
//! ADR-0016).

use std::collections::BTreeMap;

use brodo::meta::GridMeta;
use brodo::tree::Coord;
use stampo_param::Requirement;

use crate::error::EvalError;
use crate::grid::Lattice;
use crate::grid::scalar::Scalar;
use stampo_param::Unit;

/// The settings of an evaluation: the voxel size, in the graph's unit of length, and the
/// band's half-width (ADR-0019, amended 2026-11-22).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    voxel_size: f64,
    band: u32,
    max_regions: u64,
    hermite: Option<u32>,
}

impl Settings {
    /// The band's half-width when none is chosen, in voxels.
    pub const DEFAULT_BAND: u32 = 3;

    /// The most leaf-sized regions an evaluation considers, all its shapes together, when
    /// none is chosen: 2²², about 48 MB of their origins alone.
    pub const DEFAULT_MAX_REGIONS: u64 = 1 << 22;

    /// The most a budget of regions may be: 2³² − 1, the most leaves brodo numbers in a grid.
    /// Each shape's grid has at most a leaf per region it considers, and a Boolean's at most
    /// its operands' leaves and tiles, so no grid within the budget outgrows brodo's
    /// numbering (ADR-0024).
    pub const MOST_MAX_REGIONS: u64 = u32::MAX as u64;

    /// The most bisection steps finding a Hermite crossing, when none is chosen: an edge's
    /// fraction reaches the spacing of an `f32` at it, at worst 2⁻¹⁴⁹ by zero, within 149.
    pub const DEFAULT_HERMITE_STEPS: u32 = 160;

    /// Settings of voxels `voxel_size` wide, in the unit of the graph evaluated, and a band
    /// `band` voxels each side of the surface.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidSetting`] if `voxel_size` is not finite and positive or `band`
    /// is zero; [`EvalError::BandNotFinite`] if `band` voxels overflow an `f32`;
    /// [`EvalError::VoxelTooSmall`] if a voxel is below an `f32`'s least normal number.
    pub fn new(voxel_size: f64, band: u32) -> Result<Self, EvalError> {
        let invalid = |setting, requirement| EvalError::InvalidSetting { setting, requirement };
        if !voxel_size.is_finite() {
            return Err(invalid("voxel_size", Requirement::Finite));
        }
        if voxel_size <= 0.0 {
            return Err(invalid("voxel_size", Requirement::Positive));
        }
        if voxel_size < f64::from(f32::MIN_POSITIVE) {
            return Err(EvalError::VoxelTooSmall);
        }
        if band == 0 {
            return Err(invalid("band", Requirement::Positive));
        }
        let max_regions = Self::DEFAULT_MAX_REGIONS;
        let settings = Self { voxel_size, band, max_regions, hermite: None };
        if !<f32 as Scalar>::from_f64(settings.band_width()).is_finite() {
            return Err(EvalError::BandNotFinite);
        }
        Ok(settings)
    }

    /// These settings with a band of `band` voxels: a blend's operands' (ADR-0035).
    ///
    /// # Errors
    ///
    /// [`EvalError::BandNotFinite`] if `band` voxels overflow an `f32`.
    pub(crate) fn with_band(self, band: u32) -> Result<Self, EvalError> {
        let settings = Self { band, ..self };
        if !<f32 as Scalar>::from_f64(settings.band_width()).is_finite() {
            return Err(EvalError::BandNotFinite);
        }
        Ok(settings)
    }

    /// The voxel size h, in world units.
    #[must_use]
    pub const fn voxel_size(&self) -> f64 {
        self.voxel_size
    }

    /// These settings, allowing at most `most` leaf-sized regions to an evaluation.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidSetting`] if `most` is zero, or past
    /// [`Self::MOST_MAX_REGIONS`].
    pub const fn with_max_regions(self, most: u64) -> Result<Self, EvalError> {
        if most == 0 {
            return Err(EvalError::InvalidSetting {
                setting: "max_regions",
                requirement: Requirement::Positive,
            });
        }
        if most > Self::MOST_MAX_REGIONS {
            return Err(EvalError::InvalidSetting {
                setting: "max_regions",
                requirement: Requirement::AtMost(Self::MOST_MAX_REGIONS),
            });
        }
        Ok(Self { max_regions: most, ..self })
    }

    /// These settings, asking for Hermite data beside the SDF (ADR-0020), each crossing
    /// found by at most `max_steps` steps of bisection.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidSetting`] if `max_steps` is zero.
    pub const fn with_hermite(self, max_steps: u32) -> Result<Self, EvalError> {
        if max_steps == 0 {
            return Err(EvalError::InvalidSetting {
                setting: "hermite_steps",
                requirement: Requirement::Positive,
            });
        }
        Ok(Self { hermite: Some(max_steps), ..self })
    }

    /// The most bisection steps a Hermite crossing takes, if Hermite data is asked for.
    #[must_use]
    pub const fn hermite_steps(&self) -> Option<u32> {
        self.hermite
    }

    /// These settings with Hermite data enabled at [`Self::DEFAULT_HERMITE_STEPS`] when not
    /// already requested.
    #[must_use]
    pub(crate) const fn ensure_hermite(self) -> Self {
        if self.hermite.is_some() {
            self
        } else {
            Self { hermite: Some(Self::DEFAULT_HERMITE_STEPS), ..self }
        }
    }

    /// The most leaf-sized regions an evaluation considers, all its shapes together.
    #[must_use]
    pub const fn max_regions(&self) -> u64 {
        self.max_regions
    }

    /// The band's half-width, in voxels.
    #[must_use]
    pub const fn band(&self) -> u32 {
        self.band
    }

    /// The band's half-width in world units, `band`·h: the value of the background, and,
    /// negated, of the tiles inside.
    #[must_use]
    pub fn band_width(&self) -> f64 {
        f64::from(self.band) * self.voxel_size
    }

    /// The rows of the affine map from voxel index to world coordinates, brodo's
    /// `GridMeta::transform` for the grid evaluated: voxel `i`'s corner at i·h, so that its
    /// sample, at its centre, is the image of i + ½, (i + ½)·h, by brodo's SDF convention
    /// (its `docs/formats.md` §5, ADR-0016).
    #[must_use]
    pub fn voxel_to_world(&self) -> [[f64; 4]; 3] {
        let h = self.voxel_size;
        [[h, 0.0, 0.0, 0.0], [0.0, h, 0.0, 0.0], [0.0, 0.0, h, 0.0]]
    }

    /// The metadata of a grid evaluated with these settings from a graph in `unit`: named
    /// `sdf`, in that unit and their voxel size, voxel `i`'s corner at i·h, `extra` its free
    /// pairs and the key naming brodo's SDF convention, `brodo.sdf.version`, at the version
    /// this brodo states.
    pub(crate) fn meta(
        &self,
        unit: Unit,
        mut extra: BTreeMap<String, String>,
    ) -> Result<GridMeta, EvalError> {
        let h = self.voxel_size;
        let mut meta = GridMeta::new("sdf", [h; 3], unit.symbol())?;
        meta.transform = self.voxel_to_world();
        extra.insert(brodo::meta::SDF_KEY.to_owned(), brodo::meta::SDF_VERSION.to_owned());
        meta.extra = extra;
        meta.check()?;
        Ok(meta)
    }

    /// What the grid operations take of these settings (ADR-0053).
    pub(crate) fn lattice(&self) -> Lattice {
        Lattice {
            voxel_size: self.voxel_size,
            band_width: self.band_width(),
            max_regions: self.max_regions,
        }
    }

    /// The corner of voxel `v`, in world coordinates: Hermite data's point v (ADR-0020).
    pub(crate) fn corner(&self, v: Coord) -> [f64; 3] {
        v.map(|i| f64::from(i) * self.voxel_size)
    }

    /// The centre of voxel `v`, in world coordinates.
    pub(crate) fn centre(&self, v: Coord) -> [f64; 3] {
        v.map(|i| (f64::from(i) + 0.5) * self.voxel_size)
    }
}

#[cfg(test)]
mod tests {
    use super::{EvalError, Requirement, Settings};

    #[test]
    fn an_invalid_setting_is_named() {
        let invalid =
            |setting, requirement| Err(EvalError::InvalidSetting { setting, requirement });
        assert_eq!(Settings::new(0.0, 3), invalid("voxel_size", Requirement::Positive));
        assert_eq!(Settings::new(-1.0, 3), invalid("voxel_size", Requirement::Positive));
        assert_eq!(Settings::new(f64::NAN, 3), invalid("voxel_size", Requirement::Finite));
        assert_eq!(Settings::new(f64::INFINITY, 3), invalid("voxel_size", Requirement::Finite));
        assert_eq!(Settings::new(1.0, 0), invalid("band", Requirement::Positive));
        assert_eq!(Settings::new(1e300, 3), Err(EvalError::BandNotFinite));
        let least = f64::from(f32::MIN_POSITIVE);
        assert!(Settings::new(least, 1).is_ok());
        for small in [least * (1.0 - f64::EPSILON), 1e-45, 1e-300] {
            assert_eq!(Settings::new(small, 3), Err(EvalError::VoxelTooSmall));
        }
    }

    #[test]
    fn a_voxel_lies_at_its_centre() -> Result<(), EvalError> {
        let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;
        let want = [0.25, -0.25, 1.75].map(f64::to_bits);
        assert_eq!(settings.centre([0, -1, 3]).map(f64::to_bits), want);
        let rows = settings.voxel_to_world();
        let [x, y, z] = [0.5, -0.5, 3.5];
        let mapped = rows.map(|[a, b, c, t]| a * x + b * y + c * z + t);
        assert_eq!(mapped.map(f64::to_bits), want);
        Ok(())
    }
}
