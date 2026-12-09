//! The fixtures the operand nodes' tests share (`operand_kinds*.rs`, `operand_sources*.rs`,
//! `operand_hermite.rs`, `operand_hermite_patterns.rs`): an operand whose field is found
//! numerically, the blade of `hermite.rs`, and operands valued from a mesh, a gyroid's
//! sheet and a shell, each its own as it was in each test, its sizes the test's.

/// The Hermite data's checks the two binaries of `operand_hermite*.rs` share.
pub mod hermite;
/// The law's checks the two binaries of `operand_kinds*.rs` share.
pub mod kinds;
/// The source-node fields' checks the two binaries of `operand_sources*.rs` share.
pub mod sources;

use std::error::Error;

use stampino::Settings;
use stampino_param::{
    Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Ruled, Shell,
    Thickening, Tpms, TpmsKind, Transform,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// The meridional length of the blade's disc, from ρ 1.5 to 6 on z constant: ln 4, its m′.
pub const LENGTH: f64 = 1.386_294_361_119_890_6;

/// Settings of voxels `h` wide and a band of `band` voxels.
pub fn settings(h: f64, band: u32) -> Result<Settings, BoxError> {
    Ok(Settings::new(h, band)?)
}

/// N: the blade of `hermite.rs`, the thickening by `thickness` of the surface between the
/// lines θ = 0.3·m′ on the discs at z = 0 and 3, ρ from 1.5 to 6, its Lipschitz constant 1.5.
pub fn blade(graph: &mut Graph, thickness: f64) -> Result<NodeId, BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(thickness)))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?)
}

/// A box from (x0, y0, z0) to (x1, y1, z1).
pub fn block(
    graph: &mut Graph,
    [x0, y0, z0]: [f64; 3],
    [x1, y1, z1]: [f64; 3],
) -> Result<NodeId, BoxError> {
    let square = vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    Ok(graph.add(Node::Extrusion(Extrusion::new(square, z0, z1)))?)
}

/// A cylinder of `radius` from `z0` to `z1`.
pub fn cylinder(graph: &mut Graph, radius: f64, z0: f64, z1: f64) -> Result<NodeId, BoxError> {
    Ok(graph.add(Node::Cylinder(Cylinder::new(radius, z0, z1)))?)
}

/// M: a gyroid's sheet of period 4 and thickness 1 in the box from `lo` to `hi`.
pub fn sheet(graph: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let cube = block(graph, lo, hi)?;
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 4.0, 1.0)))?)
}

/// M where a sheet cannot be placed: a cylinder of `radius` from z 0 to `height`, moved by
/// `x`, hollowed to a wall of 0.5.
pub fn shell(graph: &mut Graph, radius: f64, height: f64, x: f64) -> Result<NodeId, BoxError> {
    let solid = graph.add(Node::Cylinder(Cylinder::new(radius, 0.0, height)))?;
    let moved = graph.add(Node::Transform(Transform::new(solid).moved([x, 0.0, 0.0])))?;
    Ok(graph.add(Node::Shell(Shell::new(moved, 0.5)))?)
}

/// A gyroid of `period` and `thickness` whose body, from (−8, −8, −4) to (8, 8, 7), is so
/// large that it decides nothing near the shapes: the sheet alone.
pub fn sheet_alone(graph: &mut Graph, period: f64, thickness: f64) -> Result<NodeId, BoxError> {
    let large = block(graph, [-8.0, -8.0, -4.0], [8.0, 8.0, 7.0])?;
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, large, period, thickness)))?)
}

/// Every voxel of the box from (−34, −34, −12) to (34, 34, 28), cells of H: x and y from
/// −8.5 to 8.5, z from −3 to 7, holding every shape and the band past it.
pub fn voxels() -> impl Iterator<Item = [i32; 3]> {
    (-12..28).flat_map(|z| (-34..34).flat_map(move |y| (-34..34).map(move |x| [x, y, z])))
}
