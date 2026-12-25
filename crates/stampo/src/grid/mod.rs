//! Operations on brodo's grids, Hermite data and meshes, knowing no shape graph (ADR-0053):
//! Booleans by pentola's (ADR-0060), offsets and shells, meshing and its repair,
//! measurements, binary STL, and the scalar and vector arithmetic they share.
//!
//! Its production code names nothing of the crate outside this module and no crate but
//! `std`, `brodo`, `colino`, `pentola` and `thiserror`, so that it can move to brodo as it is (CODING.md Rule 23,
//! `scripts/audit/source.py`). What takes a graph, the settings or an evaluated SDF stays
//! outside it and calls it, with the settings' [`Lattice`], its errors taken by the
//! crate's public error variant for variant.

pub(crate) mod csg;
mod error;
mod lattice;
pub(crate) mod layers;
pub(crate) mod mass;
pub(crate) mod mesh;
pub(crate) mod nearest;
pub(crate) mod offset;
pub(crate) mod qef;
mod repair;
pub mod scalar;
pub(crate) mod shell;
pub(crate) mod sight;
pub(crate) mod stl;
pub(crate) mod thickness;
pub mod vector;

pub(crate) use error::OpError;
pub(crate) use lattice::Lattice;
