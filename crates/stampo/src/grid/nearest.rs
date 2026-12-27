//! A mesh's nearest point to a point, by pentola's search (ADR-0060): what an offset, a
//! shell, a thickness field and a TPMS's sheet take their distance from (ADR-0032).

use brodo::hermite::Hermite;

use super::mesh::Mesh;
use super::{OpError, qef};

/// The least distance an inside voxel or point is given, as pentola's offsets give it, so
/// that one the mesh passes through stays inside.
const LEAST: f64 = f32::MIN_POSITIVE as f64;

/// The search for a mesh's nearest point.
pub(crate) struct Nearest(pentola::nearest::Nearest);

impl Nearest {
    /// The search over `mesh`.
    ///
    /// # Errors
    ///
    /// [`OpError::SdfRefused`] for a vertex not finite or a triangle naming none, which no
    /// mesh made here holds.
    pub(crate) fn new(mesh: Mesh) -> Result<Self, OpError> {
        let mesh = colino::mesh::Mesh::new(mesh.vertices, mesh.triangles);
        Ok(Self(pentola::nearest::Nearest::new(&mesh)?))
    }

    /// The search over the Hermite-QEF surface of `hermite` at voxel spacing `h`
    /// ([`qef::dc_mesh`]), which a solid's distances are taken from (ADR-0045).
    ///
    /// # Errors
    ///
    /// Those of [`qef::dc_mesh`] and [`Nearest::new`].
    pub(crate) fn of_surface(hermite: &Hermite, h: f64) -> Result<Self, OpError> {
        Self::new(qef::dc_mesh(hermite, h)?)
    }

    /// pentola's search itself, for its offsets and shells.
    pub(crate) const fn search(&self) -> &pentola::nearest::Nearest {
        &self.0
    }

    /// The distance from `p` to the nearest triangle, or `cap` if none lies nearer.
    pub(crate) fn distance(&self, p: [f64; 3], cap: f64) -> f64 {
        self.nearest(p, cap).0
    }

    /// The distance from `p` to the nearest triangle and that triangle's point nearest
    /// `p`, or `cap` and none if no triangle lies nearer: a point at `cap` itself, which
    /// pentola finds, is none, or it turned 88 of 40160 normals of M4's housing (ADR-0060).
    pub(crate) fn nearest(&self, p: [f64; 3], cap: f64) -> (f64, Option<[f64; 3]>) {
        match self.0.within(p, cap).filter(|found| found.distance < cap) {
            Some(found) => (found.distance, Some(found.point)),
            None => (cap, None),
        }
    }
}

/// The distance `unsigned` signed as `solid`, the solid's value there, is: negative inside,
/// by at least [`LEAST`], as pentola's offsets sign a voxel's.
pub(crate) fn sided(solid: f64, unsigned: f64) -> f64 {
    if solid < 0.0 { -unsigned.max(LEAST) } else { unsigned }
}

#[cfg(test)]
mod tests {
    use super::{LEAST, Nearest, sided};
    use crate::grid::mesh::Mesh;

    /// A point nearer than the cap is found, one at it or past it is not, against a triangle
    /// in z = 0 whose nearest point is straight below.
    #[test]
    fn a_point_at_the_cap_is_not_found() -> Result<(), Box<dyn std::error::Error>> {
        let vertices = vec![[-4.0, -4.0, 0.0], [8.0, -4.0, 0.0], [-4.0, 8.0, 0.0]];
        let near = Nearest::new(Mesh { vertices, triangles: vec![[0, 1, 2]] })?;
        let p = [0.5, 0.25, 2.0];
        for (cap, want) in
            [(2.5, (2.0, Some([0.5, 0.25, 0.0]))), (2.0, (2.0, None)), (1.5, (1.5, None))]
        {
            assert_eq!(near.nearest(p, cap), want, "within {cap}");
        }
        Ok(())
    }

    /// An inside point on the mesh keeps its side, an outside one its zero.
    #[test]
    fn a_distance_takes_the_solid_s_side() {
        let got = [(-1.0, 0.0), (-1.0, 2.0), (1.0, 0.0), (0.0, 2.0)].map(|(s, d)| sided(s, d));
        assert_eq!(got.map(f64::to_bits), [-LEAST, -2.0, 0.0, 2.0].map(f64::to_bits));
    }
}
