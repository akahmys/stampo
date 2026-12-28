//! A named mesh (ADR-0038): the mesh [`surface_nets`] makes of the SDF [`evaluate`] makes,
//! each triangle's face among the names Hermite data gives its groups, the faces' meshes
//! partitioning it, and each written as binary STL (TESTING.md T8).
//!
//! - **The mesh** is compared whole with `surface_nets` on `evaluate`'s SDF, and the SDF's
//!   grid with `evaluate`'s, both with Hermite data asked for and without.
//! - **The names** of a round union and a shell are their Hermite data's group names, the
//!   blend's `blend<node>:fillet` and the shell's `shell<node>:inner` among them.
//! - **The faces' meshes** hold every triangle once, each triangle's corners those of the
//!   whole mesh, and write as STL of 84 + 50 bytes a triangle.
//! - **The faces and names** are the same whatever the thread count.
//! - **A point not finite** is refused by the faces at points, by its place.
//! - **A TPMS's sheet** names the faces at points across it.
//! - **A tie** between a Boolean's operands is the earlier's.
//! - **A node that is no shape** has no faces' names of its own in [`stampo::internal::FaceNames`]:
//!   a TPMS, a shell, a blend and a union reached from the root, where a shape has them.

use std::collections::BTreeSet;
use std::error::Error;

use brodo::frozen::freeze;
use stampo::internal::Placement;
use stampo::{Sdf, Settings, Unit, evaluate, faces_at, named_mesh, surface_nets, write_stl};
use stampo_param::primitives::cuboid;
use stampo_param::{
    Blend, BlendOperation, Cylinder, Difference, Graph, Intersection, Node, NodeId, Shell, Tpms,
    TpmsKind, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

const H: f64 = 0.5;

/// Two cubes of 10 apart by 5 along x and y, joined by a round union of 2.
fn blend() -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let a = cuboid(&mut graph, [10.0, 10.0, 10.0])?;
    let moved = graph.add(Node::Transform(Transform::new(a).moved([5.0, 5.0, 0.0])))?;
    let root = graph.add(Node::Blend(Blend::new(BlendOperation::Union, a, moved, 2.0)))?;
    Ok((graph, root))
}

/// A cube of 20 shelled 2 thick.
fn shell() -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut graph, [20.0, 20.0, 20.0])?;
    let root = graph.add(Node::Shell(Shell::new(b, 2.0)))?;
    Ok((graph, root))
}

/// The bytes of `sdf`'s grid, frozen.
fn frozen(sdf: &Sdf) -> Result<Vec<u8>, BoxError> {
    Ok(freeze(sdf.grid.topology(), sdf.grid.field())?.as_bytes().to_vec())
}

fn settings(hermite: bool) -> Result<Settings, BoxError> {
    let settings = Settings::new(H, Settings::DEFAULT_BAND)?;
    Ok(if hermite { settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS)? } else { settings })
}

/// A cylinder's face at a point is its side, bottom or top by whichever of the distances in
/// the plane and along z is the larger, the side on a tie (ARCHITECTURE.md §5.4): 0.5 out
/// past its rim both ways is the side; 0.4 out and 0.5 up the top; 0.5 out and 0.4 up the
/// side.
#[test]
fn a_cylinder_s_tie_goes_to_its_side() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(stampo_param::Cylinder::new(5.0, 0.0, 10.0)))?;
    let points = [[5.5, 0.0, 10.5], [5.4, 0.0, 10.5], [5.5, 0.0, 10.4]];
    let names = faces_at(&graph, root, &settings(false)?, &points)?;
    let wanted = ["side", "top", "side"].map(|f| Some(format!("cylinder{root}:{f}")));
    assert_eq!(names, wanted, "the faces at the tie and either side of it");
    Ok(())
}

/// Where two operands' values and their slopes along the probe tie, the earlier decides
/// (ARCHITECTURE.md §5.2), whichever it is: two cylinders of radii 5 and 4 with their
/// bottoms at z = 0, 0.25 below them for a union and 0.25 above for an intersection; and a
/// difference's first, 0.25 above the bottom its second's top lies against.
#[test]
fn a_tie_between_operands_goes_to_the_earlier() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let wide = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 10.0)))?;
    let narrow = graph.add(Node::Cylinder(Cylinder::new(4.0, 0.0, 10.0)))?;
    let below = graph.add(Node::Cylinder(Cylinder::new(4.0, -10.0, 0.0)))?;
    let cases = [
        (Node::Union(Union::new(vec![wide, narrow])), -0.25, wide),
        (Node::Union(Union::new(vec![narrow, wide])), -0.25, narrow),
        (Node::Intersection(Intersection::new(wide, narrow)), 0.25, wide),
        (Node::Intersection(Intersection::new(narrow, wide)), 0.25, narrow),
        (Node::Difference(Difference::new(wide, below)), 0.25, wide),
    ];
    for (node, z, first) in cases {
        let root = graph.add(node)?;
        let names = faces_at(&graph, root, &settings(false)?, &[[0.0, 0.0, z]])?;
        assert_eq!(names, [Some(format!("cylinder{first}:bottom"))], "{root}: the earlier's");
    }
    Ok(())
}

/// A gyroid's sheet in a cube of 10 names the faces at points across it, kept for them
/// though the grid is evaluated only where a mesh is needed (ADR-0055): 18 of these 20
/// points named the sheet when measured (2026-12-10), none where it was not kept.
#[test]
fn a_tpms_s_sheet_names_its_faces_at_points() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = cuboid(&mut graph, [10.0, 10.0, 10.0])?;
    let root = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 10.0, 1.0)))?;
    let points: Vec<[f64; 3]> = (0..20).map(|k| [0.0, 0.5 * f64::from(k) - 4.75, 0.0]).collect();
    let names = faces_at(&graph, root, &settings(false)?, &points)?;
    let sheet = format!("tpms{root}:");
    let named = names.iter().flatten().filter(|n| n.starts_with(&sheet)).count();
    assert!(named >= 10, "the sheet names {named} of 20 points: {names:?}");
    Ok(())
}

/// A point with a coordinate not finite names no face: it is refused by its place, before
/// anything is evaluated (ADR-0055), where a finite point however far is answered.
#[test]
fn a_point_not_finite_is_refused() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(stampo_param::Cylinder::new(5.0, 0.0, 10.0)))?;
    for axis in 0..3 {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut point = [5.5, 0.0, 10.4];
            point[axis] = bad;
            let found = faces_at(&graph, root, &settings(false)?, &[[1e308, 0.0, 0.0], point]);
            let refused = matches!(found, Err(stampo::EvalError::PointNotFinite { index: 1 }));
            assert!(refused, "faces at a point not finite, {point:?}: {found:?}");
        }
    }
    Ok(())
}

#[test]
fn the_named_mesh_is_surface_nets_of_evaluate_s_sdf() -> Result<(), BoxError> {
    let (graph, root) = blend()?;
    for hermite in [false, true] {
        let settings = settings(hermite)?;
        let (sdf, named) = named_mesh(&graph, root, &settings)?;
        let alone = evaluate(&graph, root, &settings)?;
        assert!(frozen(&sdf)? == frozen(&alone)?, "hermite {hermite}: the grid");
        let groups =
            |s: &Sdf| s.hermite.as_ref().map(|h| (h.group_names().to_vec(), h.crossings().len()));
        assert_eq!(groups(&sdf), groups(&alone), "hermite {hermite}: the Hermite data");
        assert_eq!(*named.mesh(), surface_nets(&alone)?, "hermite {hermite}: the mesh");
        assert_eq!(named.faces().len(), named.mesh().triangles.len());
    }
    Ok(())
}

#[test]
fn the_faces_are_hermite_data_s_groups() -> Result<(), BoxError> {
    for (label, (graph, root), own) in [("blend", blend()?, "fillet"), ("shell", shell()?, "inner")]
    {
        let settings = settings(true)?;
        let (sdf, named) = named_mesh(&graph, root, &settings)?;
        let hermite = sdf.hermite.as_ref().ok_or("no Hermite data")?;
        let groups: BTreeSet<&str> = hermite.group_names().iter().map(String::as_str).collect();
        let names: BTreeSet<&str> = named.names().iter().map(String::as_str).collect();
        assert_eq!(names.len(), named.names().len(), "{label}: each name once");
        assert!(names.is_subset(&groups), "{label}: {names:?} among {groups:?}");
        let kind = if label == "blend" { "blend" } else { "shell" };
        assert!(names.contains(format!("{kind}{root}:{own}").as_str()), "{label}: {names:?}");
        let used: BTreeSet<u32> = named.faces().iter().copied().collect();
        assert_eq!(used.len(), named.names().len(), "{label}: every face named a triangle");
    }
    Ok(())
}

#[test]
fn the_faces_partition_the_mesh_and_write_as_stl() -> Result<(), BoxError> {
    let (graph, root) = shell()?;
    let (_, named) = named_mesh(&graph, root, &settings(false)?)?;
    let whole = named.mesh();
    let mut total = 0;
    for k in 0..u32::try_from(named.names().len())? {
        let face = named.face(k).ok_or("a face missing")?;
        let mine = whole.triangles.iter().zip(named.faces()).filter(|(_, f)| **f == k);
        for ((triangle, _), part) in mine.zip(&face.triangles) {
            for (i, j) in triangle.iter().zip(part) {
                let (a, b) = (
                    whole.vertices.get(usize::try_from(*i)?),
                    face.vertices.get(usize::try_from(*j)?),
                );
                assert!(a.is_some() && a == b, "face {k}: a corner");
            }
        }
        total += face.triangles.len();
        assert_eq!(write_stl(&face)?.len(), 84 + 50 * face.triangles.len(), "face {k}: STL");
    }
    assert_eq!(total, whole.triangles.len());
    assert!(named.face(u32::try_from(named.names().len())?).is_none());
    Ok(())
}

/// A cube under a chain of transforms, the transforms' steps of its path, outermost
/// first, counted apart: `moved by #<id>/` each (ADR-0020).
fn chained(transforms: usize) -> Result<(Graph, NodeId, usize), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let mut x = cuboid(&mut graph, [10.0, 10.0, 10.0])?;
    let mut bytes = 0;
    for _ in 0..transforms {
        x = graph.add(Node::Transform(Transform::new(x).moved([0.0, 0.0, 0.0])))?;
        bytes += format!("moved by {x}/").len();
    }
    Ok((graph, x, bytes))
}

/// A path of `MAX_PATH` bytes or fewer names its faces, one transform more past it is
/// refused before any name is made, by the faces' names, Hermite data, a named mesh and
/// the faces at points alike (ADR-0043); the SDF alone, which names nothing, is made.
#[test]
fn a_path_past_the_most_bytes_is_refused() -> Result<(), BoxError> {
    let mut n = 1;
    while chained(n + 1)?.2 <= stampo::MAX_PATH {
        n += 1;
    }
    let (graph, root, bytes) = chained(n)?;
    assert!(bytes <= stampo::MAX_PATH && bytes > stampo::MAX_PATH - 20, "{bytes} bytes");
    assert!(stampo::internal::FaceNames::new(&graph, root).is_ok(), "{bytes} bytes refused");
    let (graph, root, bytes) = chained(n + 1)?;
    assert!(bytes > stampo::MAX_PATH, "{bytes} bytes");
    let refused = |e: &stampo::EvalError| matches!(e, stampo::EvalError::PathTooLong { .. });
    let names = stampo::internal::FaceNames::new(&graph, root).err();
    assert!(names.as_ref().is_some_and(refused), "faces' names: {names:?}");
    let hermite = evaluate(&graph, root, &settings(true)?).err();
    assert!(hermite.as_ref().is_some_and(refused), "Hermite data: {hermite:?}");
    let mesh = named_mesh(&graph, root, &settings(false)?).err();
    assert!(mesh.as_ref().is_some_and(refused), "named mesh: {mesh:?}");
    let at = faces_at(&graph, root, &settings(false)?, &[[5.0, 5.0, 10.0]]).err();
    assert!(at.as_ref().is_some_and(refused), "faces at points: {at:?}");
    evaluate(&graph, root, &settings(false)?)?;
    Ok(())
}

/// A named mesh's faces, a face's number for each triangle, and their names.
type Faces = (Vec<u32>, Vec<String>);

/// The named meshes of the round union, the shell, and a union of a cylinder with five
/// cubes turned about it, made in a pool of `threads` threads: each one's faces and names,
/// each mesh over 16 leaves or more.
fn named_in(threads: usize) -> Result<Vec<Faces>, BoxError> {
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build()?;
    pool.install(|| -> Result<_, BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let cylinder = graph.add(Node::Cylinder(stampo_param::Cylinder::new(3.1, 0.1, 6.1)))?;
        let pin = cuboid(&mut graph, [1.1, 1.1, 3.1])?;
        let pin = graph.add(Node::Transform(Transform::new(pin).moved([3.6, -0.55, 0.1])))?;
        let pattern =
            graph.add(Node::CircularPattern(stampo_param::CircularPattern::new(pin, 5)))?;
        let union = graph.add(Node::Union(stampo_param::Union::new(vec![cylinder, pattern])))?;
        let mut out = Vec::new();
        for (graph, root) in [blend()?, shell()?, (graph, union)] {
            let (sdf, named) = named_mesh(&graph, root, &settings(false)?)?;
            // Leaves enough for the threads to take them out of order.
            let leaves = sdf.grid.topology().leaf_numbers().count();
            assert!(leaves >= 16, "node {root}: {leaves} leaves");
            out.push((named.faces().to_vec(), named.names().to_vec()));
        }
        Ok(out)
    })
}

/// A named mesh's faces and names are the same whatever the thread count (TESTING.md §1,
/// CODING.md Rule 22).
#[test]
fn serial_and_parallel_named_meshes_are_the_same() -> Result<(), BoxError> {
    let serial = named_in(1)?;
    for threads in [1, 2, 8] {
        for run in 0..2 {
            assert!(named_in(threads)? == serial, "{threads} threads, run {run}");
        }
    }
    Ok(())
}

#[test]
fn a_node_that_is_no_shape_names_no_faces() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let body = graph.add(Node::Cylinder(stampo_param::Cylinder::new(5.0, 0.0, 10.0)))?;
    let tpms = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 10.0, 1.0)))?;
    let shell = graph.add(Node::Shell(Shell::new(body, 1.0)))?;
    let blend = graph.add(Node::Blend(Blend::new(BlendOperation::Union, tpms, shell, 1.0)))?;
    let root = graph.add(Node::Union(Union::new(vec![blend, body])))?;
    let names = stampo::internal::FaceNames::new(&graph, root)?;
    let side = format!("cylinder{body}:side");
    let found = names.names(body, &Placement::about_z(0.0))?;
    assert_eq!(found.as_deref().and_then(<[String]>::first), Some(&side), "the cylinder");
    for (node, what) in [(tpms, "TPMS"), (shell, "shell"), (blend, "blend"), (root, "union")] {
        assert_eq!(names.names(node, &Placement::about_z(0.0))?, None, "the {what}");
    }
    Ok(())
}
