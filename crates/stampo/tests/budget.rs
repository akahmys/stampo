//! The evaluation's budget of leaf-sized regions (ARCHITECTURE.md §7): counted before
//! anything is allocated, each shape instance once per path from the root to it.
//!
//! Worked out by hand for a cylinder of radius 10 from z = −6 to 14 at h = 0.5, its band
//! 1.5: voxels −23 to 22 across, regions −3 to 2, six; −15 to 30 along z, regions −2 to 3,
//! six; 216 regions. For radius 10⁶: 500 002 regions across, 1 500 012 000 024 in all.

use std::collections::BTreeSet;
use std::error::Error;
use std::time::{Duration, Instant};

use stampo::{EvalError, Settings, Unit, evaluate};
use stampo_param::primitives::cuboid;
use stampo_param::{
    CircularPattern, Closing, Cylinder, Difference, Graph, Lattice, LatticeCell, Law, Node, NodeId,
    Offset, Opening, Requirement, Shell, Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

/// Refusing must take no time to speak of: well under what allocating would.
const REFUSAL_TIME: Duration = Duration::from_secs(1);

fn settings(most: u64) -> Result<Settings, BoxError> {
    Ok(Settings::new(0.5, Settings::DEFAULT_BAND)?.with_max_regions(most)?)
}

fn cylinder(radius: f64) -> Result<(Graph, NodeId), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let root = graph.add(Node::Cylinder(Cylinder::new(radius, -6.0, 14.0)))?;
    Ok((graph, root))
}

#[test]
fn a_cylinder_takes_its_216_regions_and_no_fewer() -> Result<(), BoxError> {
    let (graph, root) = cylinder(10.0)?;
    evaluate(&graph, root, &settings(216)?)?;
    let refused = evaluate(&graph, root, &settings(215)?);
    assert!(
        matches!(refused, Err(EvalError::OverBudget { node, regions: 216, most: 215 }) if node == root),
        "{refused:?}"
    );
    Ok(())
}

/// A TPMS's box, its solid's regions grown by the band, half its thickness and a leaf, is
/// counted against the budget before anything is allocated (ARCHITECTURE.md §5.1): a
/// gyroid cut by the cylinder of 216 regions counts 1944, refused at 1943 by its own node,
/// at once, its solid alone fitting there; with the solid's own 216 the sheet takes 2160.
#[test]
fn a_tpms_s_box_is_counted_before_it_is_made() -> Result<(), BoxError> {
    let (mut graph, body) = cylinder(10.0)?;
    let sheet = graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, body, 5.0, 1.0)))?;
    evaluate(&graph, body, &settings(1943)?)?;
    let start = Instant::now();
    let refused = evaluate(&graph, sheet, &settings(1943)?);
    assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
    assert!(
        matches!(refused, Err(EvalError::OverBudget { node, regions: 1944, most: 1943 }) if node == sheet),
        "{:?}",
        refused.err()
    );
    evaluate(&graph, sheet, &settings(2160)?)?;
    Ok(())
}

/// A TPMS scaled by 2 is counted as the one of twice its period and thickness in the solid
/// of twice the size: at each of twelve thicknesses, the box growing with them. The solid,
/// of 216 regions, fits in the budget of 500 and the sheet does not.
#[test]
fn a_scaled_tpms_is_counted_at_its_scale() -> Result<(), BoxError> {
    let counted = |half: f64, thickness: f64| -> Result<u64, BoxError> {
        let mut graph = Graph::new(Unit::Millimetre);
        let body = graph.add(Node::Cylinder(Cylinder::new(half, -half, half)))?;
        let sheet = Tpms::new(TpmsKind::Gyroid, body, half, thickness);
        let sheet = graph.add(Node::Tpms(sheet))?;
        let root = graph.add(Node::Transform(Transform::new(sheet).scaled(10.0 / half)))?;
        match evaluate(&graph, root, &settings(500)?) {
            Err(EvalError::OverBudget { node, regions, .. }) if node == sheet => Ok(regions),
            other => Err(format!("{:?}", other.err()).into()),
        }
    };
    let mut counts = BTreeSet::new();
    for thickness in (1..=12_u8).map(f64::from) {
        let (scaled, whole) = (counted(5.0, 0.5 * thickness)?, counted(10.0, thickness)?);
        assert_eq!(scaled, whole, "at a thickness of {thickness}");
        counts.insert(whole);
    }
    assert!(counts.len() > 1, "the box does not grow: {counts:?}");
    Ok(())
}

/// A lattice's regions, its body's box's, and its lists are counted against the budget
/// before anything is allocated (ADR-0059). Cut by the cylinder of 216 regions at h = 0.5,
/// a body-centred lattice of cells of 4 and radius 0.5 reaches 1.5 + 4√3·0.5 + 0.5 = 5.464
/// from a region's centre: ⌊10.93 / 4⌋ + 3 = 5 cells along each axis, 1000 struts a region,
/// 216 000 in all, 6750 regions at 32 struts each; 6966 its own, 7182 with the cylinder's,
/// refused at 7181. A cell of 0.05 there would list up to 221³ · 8 struts a region, about
/// 1.9·10¹⁰ in all, refused at once under the default budget.
#[test]
fn a_lattice_s_regions_and_lists_are_counted_before_it_is_made() -> Result<(), BoxError> {
    let (mut graph, body) = cylinder(10.0)?;
    let radius = graph.add(Node::Law(Law::constant(0.5)))?;
    let lattice =
        graph.add(Node::Lattice(Lattice::new(LatticeCell::BodyCentred, body, radius, 4.0)))?;
    let fine =
        graph.add(Node::Lattice(Lattice::new(LatticeCell::BodyCentred, body, radius, 0.05)))?;
    for (root, most, counted) in [(lattice, 7181, 7182), (fine, Settings::DEFAULT_MAX_REGIONS, 0)] {
        let start = Instant::now();
        let refused = evaluate(&graph, root, &settings(most)?);
        assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
        assert!(
            matches!(refused, Err(EvalError::OverBudget { regions, .. }) if counted == 0 || regions == counted),
            "{:?}",
            refused.err()
        );
    }
    evaluate(&graph, lattice, &settings(7182)?)?;
    Ok(())
}

/// What a shell, an offset, an opening and a closing count before anything is made, each
/// with the cylinder's own 216 regions: a shell's inner surface as many again; an offset by
/// 2 the box grown by it, voxels −27 to 26 across and −19 to 34 along z, regions −4 to 3
/// and −3 to 4, eight each, 512; an opening by 2 its operand's twice; a closing by 2 the
/// grown box's twice. Each is refused one below its count.
#[test]
fn a_shell_and_the_offsets_count_their_regions_before_they_are_made() -> Result<(), BoxError> {
    let (mut graph, body) = cylinder(10.0)?;
    let cases = [
        (Node::Shell(Shell::new(body, 1.0)), 216 + 216),
        (Node::Offset(Offset::new(body, 2.0)), 216 + 512),
        (Node::Opening(Opening::new(body, 2.0)), 216 + 2 * 216),
        (Node::Closing(Closing::new(body, 2.0)), 216 + 2 * 512),
    ];
    for (node, counted) in cases {
        let root = graph.add(node)?;
        let refused = evaluate(&graph, root, &settings(counted - 1)?);
        assert!(
            matches!(refused, Err(EvalError::OverBudget { regions, .. }) if regions == counted),
            "counted {counted}: {:?}",
            refused.err()
        );
    }
    Ok(())
}

/// A union of a solid and two offsets of it, nested, is refused at once: each instance's box
/// is made once, from its parts' (ADR-0024). Followed down every path, each level took about
/// three times as long as the one below (2026-12-27).
#[test]
fn branching_offsets_are_refused_at_once() -> Result<(), BoxError> {
    let (mut graph, mut solid) = cylinder(10.0)?;
    for level in 0..14 {
        let d = 0.25 * 0.33_f64.powi(level);
        let far = graph.add(Node::Offset(Offset::new(solid, d)))?;
        let near = graph.add(Node::Offset(Offset::new(solid, 0.7 * d)))?;
        solid = graph.add(Node::Union(Union::new(vec![solid, far, near])))?;
    }
    let start = Instant::now();
    let refused = evaluate(&graph, solid, &settings(1000)?);
    assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
    assert!(matches!(refused, Err(EvalError::OverBudget { .. })), "{:?}", refused.err());
    Ok(())
}

/// A closing grows its solid's box as an offset does, so that what is made of it is counted
/// there: a shell of either by 2 of the cylinder of 216 regions takes 512, as the offset
/// does, the closing taking them twice.
#[test]
fn a_solid_grown_below_is_counted_grown() -> Result<(), BoxError> {
    let (mut graph, body) = cylinder(10.0)?;
    let far = graph.add(Node::Offset(Offset::new(body, 2.0)))?;
    let closed = graph.add(Node::Closing(Closing::new(body, 2.0)))?;
    for (grown, regions) in [(far, 216 + 512 + 512), (closed, 216 + 2 * 512 + 512)] {
        let root = graph.add(Node::Shell(Shell::new(grown, 1.0)))?;
        assert_eq!(counted(&graph, root, regions)?, regions);
    }
    Ok(())
}

/// An offset by 4 and a closing by 4 of the cylinder of half the size, placed twice as
/// large, are counted as those by 8 of the cylinder: a distance grows with its placement.
/// Worked out by hand: 19.5 across, voxels −39 to 38, and −15.5 to 23.5 along z, voxels −31
/// to 46, ten regions each way, 1000.
#[test]
fn a_growth_is_counted_at_its_scale() -> Result<(), BoxError> {
    let (mut graph, _) = cylinder(10.0)?;
    let half = graph.add(Node::Cylinder(Cylinder::new(5.0, -3.0, 7.0)))?;
    let far = graph.add(Node::Offset(Offset::new(half, 4.0)))?;
    let closed = graph.add(Node::Closing(Closing::new(half, 4.0)))?;
    for (grown, regions) in [(far, 216 + 1000), (closed, 216 + 2 * 1000)] {
        let root = graph.add(Node::Transform(Transform::new(grown).scaled(2.0)))?;
        assert_eq!(counted(&graph, root, regions)?, regions);
    }
    Ok(())
}

/// The regions `root` is refused for at one fewer than `regions`: all it is counted to take,
/// where they are no more; 0 where it is not refused.
fn counted(graph: &Graph, root: NodeId, regions: u64) -> Result<u64, BoxError> {
    match evaluate(graph, root, &settings(regions - 1)?) {
        Err(EvalError::OverBudget { regions, .. }) => Ok(regions),
        _ => Ok(0),
    }
}

#[test]
fn a_shape_used_twice_is_counted_once() -> Result<(), BoxError> {
    let (mut graph, a) = cylinder(10.0)?;
    let twice = graph.add(Node::Union(Union::new(vec![a, a])))?;
    evaluate(&graph, twice, &settings(216)?)?;
    Ok(())
}

/// A chain of unions, each of the cylinder and the union before it, copies and combines the
/// cylinder's grid at every link (TESTING.md T10): ten links reach it by ten paths, the
/// first union's two operands, both the cylinder, being one, so it counts 2160 regions. Counted once, ten thousand links took 3.3 s (2026-10-26) within any
/// budget the cylinder fitted.
#[test]
fn a_shape_is_counted_once_per_path_to_it() -> Result<(), BoxError> {
    let (mut graph, a) = cylinder(10.0)?;
    let mut chain = a;
    for _ in 0..10 {
        chain = graph.add(Node::Union(Union::new(vec![a, chain])))?;
    }
    evaluate(&graph, chain, &settings(2160)?)?;
    let refused = evaluate(&graph, chain, &settings(2159)?);
    assert!(
        matches!(refused, Err(EvalError::OverBudget { node, regions: 2160, most: 2159 }) if node == a),
        "{:?}",
        refused.err()
    );
    Ok(())
}

#[test]
fn a_huge_shape_is_refused_before_anything_is_allocated() -> Result<(), BoxError> {
    let (graph, root) = cylinder(1e6)?;
    let start = Instant::now();
    let refused = evaluate(&graph, root, &Settings::new(0.5, 3)?);
    assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
    let most = Settings::DEFAULT_MAX_REGIONS;
    assert!(
        matches!(refused, Err(EvalError::OverBudget { regions: 1_500_012_000_024, most: m, .. }) if m == most),
        "{refused:?}"
    );
    Ok(())
}

/// One pattern of 2 × 10⁸ copies, built by hand past what a graph read holds, is refused as
/// its copies pass the budget, one at a time: listing them first holds 3.2 GB, past the
/// gate's 2 GB (2026-11-04).
#[test]
fn a_pattern_of_many_copies_is_refused_holding_little() -> Result<(), BoxError> {
    let (mut graph, cylinder) = cylinder(1.0)?;
    let pattern = graph.add(Node::CircularPattern(CircularPattern::new(cylinder, 200_000_000)))?;
    let start = Instant::now();
    let refused = evaluate(&graph, pattern, &settings(1000)?);
    assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
    assert_eq!(
        refused.map(|_| ()),
        Err(EvalError::OverBudget { node: pattern, regions: 1001, most: 1000 })
    );
    Ok(())
}

#[test]
fn a_budget_of_none_is_refused() -> Result<(), BoxError> {
    let base = Settings::new(0.5, 3)?;
    assert_eq!(base.max_regions(), 1 << 22);
    assert_eq!(
        base.with_max_regions(0),
        Err(EvalError::InvalidSetting {
            setting: "max_regions",
            requirement: Requirement::Positive
        })
    );
    Ok(())
}

/// A budget past 2³² − 1, the most leaves brodo numbers in a grid, is refused, so that no
/// grid within it exhausts brodo's numbering (ADR-0024); 2³² − 1 itself is taken.
#[test]
fn a_budget_past_brodo_s_leaves_is_refused() -> Result<(), BoxError> {
    let base = Settings::new(0.5, 3)?;
    let most = u64::from(u32::MAX);
    assert_eq!(Settings::MOST_MAX_REGIONS, most);
    assert_eq!(base.with_max_regions(most)?.max_regions(), most);
    let refused = base.with_max_regions(most + 1);
    let past = EvalError::InvalidSetting {
        setting: "max_regions",
        requirement: Requirement::AtMost(most),
    };
    assert_eq!(refused, Err(past.clone()));
    assert_eq!(past.to_string(), "setting `max_regions` must be at most 4294967295");
    Ok(())
}

/// The union of four of the cylinders, moved 40 mm apart along x, 80 voxels, ten regions
/// each, so that each keeps its 216 regions, 864 together. Their box reaches from voxel −23
/// to 262 along x, regions −3 to 32, 36, six across and six along z: 1296, more than the
/// 864, which decide. The cylinder is given too.
fn four_apart() -> Result<(Graph, NodeId, NodeId), BoxError> {
    let (mut graph, a) = cylinder(10.0)?;
    let mut four = vec![a];
    for k in 1..4_u32 {
        let moved = Transform::new(a).moved([40.0 * f64::from(k), 0.0, 0.0]);
        four.push(graph.add(Node::Transform(moved))?);
    }
    let union = graph.add(Node::Union(Union::new(four)))?;
    Ok((graph, union, a))
}

/// The union's four parts are joined in pairs, then the pairs: twice over their 864
/// regions, 1728 (ADR-0024, M4's review). The joins are counted apart from the shapes,
/// whose 864 the budget takes too.
#[test]
fn a_union_s_joins_go_over_its_parts_once_a_round() -> Result<(), BoxError> {
    let (graph, union, _) = four_apart()?;
    evaluate(&graph, union, &settings(1728)?)?;
    let refused = evaluate(&graph, union, &settings(1727)?);
    assert!(
        matches!(refused, Err(EvalError::JoinsOverBudget { node, regions: 1728, most: 1727 }) if node == union),
        "{refused:?}"
    );
    Ok(())
}

/// The union taken from itself reaches it by two paths, so its joins count twice, 3456.
/// The difference joins the union's 864 regions twice over, 1728, but within its box's
/// 1296, which decide, and its grid is those 1296 at most. Joined with a cylinder 400 mm
/// along y, 100 regions, whose 216 lie far outside that box, the root goes over
/// 1296 + 216 = 1512, its box being 36 × 106 × 6 = 22 896: 6264 in all. The shapes count
/// 216 each by two paths and the far one once, 1944.
#[test]
fn joins_are_counted_once_a_path_within_their_box() -> Result<(), BoxError> {
    let (mut graph, union, a) = four_apart()?;
    let itself = graph.add(Node::Difference(Difference::new(union, union)))?;
    let far = graph.add(Node::Transform(Transform::new(a).moved([0.0, 400.0, 0.0])))?;
    let root = graph.add(Node::Union(Union::new(vec![itself, far])))?;
    evaluate(&graph, root, &settings(6264)?)?;
    let refused = evaluate(&graph, root, &settings(6263)?);
    assert!(
        matches!(refused, Err(EvalError::JoinsOverBudget { node, regions: 6264, most: 6263 }) if node == root),
        "{refused:?}"
    );
    Ok(())
}

/// A chain of 4000 unions, each of the last and a cube of 2 moved 1.5 mm further along x,
/// grows its grid with every link and joins over all of it at each: 42 s holding 1.77 GB at
/// 10 000 links, a graph read holding 50 000 (2026-11-17). Its joins pass the budget at
/// about 3340 links, and it is refused before anything is allocated.
#[test]
fn a_chain_growing_its_grid_is_refused_before_anything_is_allocated() -> Result<(), BoxError> {
    let mut graph = Graph::new(Unit::Millimetre);
    let cube = cuboid(&mut graph, [2.0, 2.0, 2.0])?;
    let mut chain = cube;
    for k in 1..=4000_u32 {
        let moved = Transform::new(cube).moved([1.5 * f64::from(k), 0.0, 0.0]);
        let next = graph.add(Node::Transform(moved))?;
        chain = graph.add(Node::Union(Union::new(vec![chain, next])))?;
    }
    let start = Instant::now();
    let refused = evaluate(&graph, chain, &Settings::new(1.0, 3)?);
    assert!(start.elapsed() < REFUSAL_TIME, "took {:?}", start.elapsed());
    let most = Settings::DEFAULT_MAX_REGIONS;
    assert!(
        matches!(refused, Err(EvalError::JoinsOverBudget { most: m, .. }) if m == most),
        "{:?}",
        refused.map(|_| ())
    );
    Ok(())
}
