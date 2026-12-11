//! The lattice a grid operation works on: the voxel size, the band's half-width and the
//! most regions it may add (ADR-0053).

/// What a grid operation needs of the evaluation's settings: voxel `i`'s corner at i·h, the
/// band's half-width in world units, and the most leaf-sized regions it may consider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lattice {
    /// The voxel size h, in world units.
    pub(crate) voxel_size: f64,
    /// The band's half-width, in world units: the background's value, and, negated, the
    /// inside tiles'.
    pub(crate) band_width: f64,
    /// The most leaf-sized regions an operation considers.
    pub(crate) max_regions: u64,
}

impl Lattice {
    /// The voxel size h, in world units.
    pub(crate) const fn voxel_size(&self) -> f64 {
        self.voxel_size
    }

    /// The band's half-width, in world units.
    pub(crate) const fn band_width(&self) -> f64 {
        self.band_width
    }

    /// The most leaf-sized regions an operation considers.
    pub(crate) const fn max_regions(&self) -> u64 {
        self.max_regions
    }

    /// The rows of the affine map from voxel index to world coordinates: voxel `i`'s corner
    /// at i·h (ADR-0016).
    pub(crate) const fn voxel_to_world(&self) -> [[f64; 4]; 3] {
        let h = self.voxel_size;
        [[h, 0.0, 0.0, 0.0], [0.0, h, 0.0, 0.0], [0.0, 0.0, h, 0.0]]
    }
}
