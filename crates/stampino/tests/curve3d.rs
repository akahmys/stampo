//! 3D NURBS curves in space (`Curve3d`, `Node::Curve3d`, `Kind::Path`, ADR-0050).

use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, TAU};

use stampino::curve::{Search, Side, nearest_3d, point_3d, tangent_3d};
use stampino::path::Path;
use stampino::surface::Ruled;
use stampino::{EvalError, Settings, evaluate};
use stampino_param::{
    Curve3d, Graph, GraphError, Kind, Law, Limit, MAX_POINTS, Node, ReadLimits, Ruled as RuledNode,
    Thickening, Unit, canonical, read, read_with,
};

type BoxError = Box<dyn std::error::Error>;

/// A 3D rational quadratic arc tilted out of the coordinate planes: quarter circle of radius
/// R = 3 in the plane z = x / √2, y = R sin θ, x = R cos θ / √2? Simpler: exact quarter
/// circle of radius 3 in the plane y = z (normal (0, 1, -1)/√2):
/// C(θ) = (3 cos θ, (3/√2) sin θ, (3/√2) sin θ), θ ∈ [0, π/2].
fn tilted_quarter_circle(r: f64) -> Curve3d {
    let s = r * FRAC_1_SQRT_2;
    Curve3d::new(
        2,
        vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        vec![[r, 0.0, 0.0], [r, s, s], [0.0, s, s]],
        vec![1.0, FRAC_1_SQRT_2, 1.0],
    )
}

#[test]
fn rational_3d_arc_point_tangent_and_nearest_match_closed_form() -> Result<(), BoxError> {
    let r = 3.0;
    let arc = tilted_quarter_circle(r);
    // Exact rational parameterization: at u ∈ [0, 1], radius is r and y == z.
    for k in 0..=20 {
        let u = f64::from(k) / 20.0;
        let [x, y, z]: [f64; 3] = point_3d(&arc, u)?;
        let rad = (x * x + y * y + z * z).sqrt();
        assert!((rad - r).abs() < 1e-13, "u={u}: rad={rad}, expected {r}");
        assert!((y - z).abs() < 1e-13, "u={u}: y={y}, z={z}");

        // Tangent is orthogonal to radius vector and lies in y = z plane.
        let t: [f64; 3] = tangent_3d(&arc, u, Side::After)?;
        let dot = x * t[0] + y * t[1] + z * t[2];
        assert!(dot.abs() < 1e-12, "u={u}: radial dot tangent = {dot}");
        assert!((t[1] - t[2]).abs() < 1e-12, "u={u}: ty={}, tz={}", t[1], t[2]);

        // Compare tangent with central finite difference in the interior.
        if k > 0 && k < 20 {
            let eps = 1e-7;
            let p_hi: [f64; 3] = point_3d(&arc, u + eps)?;
            let p_lo: [f64; 3] = point_3d(&arc, u - eps)?;
            for i in 0..3 {
                let fd = (p_hi[i] - p_lo[i]) / (2.0 * eps);
                assert!((t[i] - fd).abs() < 1e-7, "u={u} axis={i}: tangent={}, fd={fd}", t[i]);
            }
        }
    }

    // Nearest point from a query 2.0 along the tilted radial direction at θ = π/4 and
    // 1.5 normal to the plane y = z (along (0, 1, -1)/√2): distance = √(2² + 1.5²) = 2.5.
    let theta = FRAC_PI_2 * 0.5;
    let on_arc =
        [r * theta.cos(), r * FRAC_1_SQRT_2 * theta.sin(), r * FRAC_1_SQRT_2 * theta.sin()];
    let radial = [on_arc[0] / r, on_arc[1] / r, on_arc[2] / r];
    let normal = [0.0, FRAC_1_SQRT_2, -FRAC_1_SQRT_2];
    let query = [
        on_arc[0] + 2.0 * radial[0] + 1.5 * normal[0],
        on_arc[1] + 2.0 * radial[1] + 1.5 * normal[1],
        on_arc[2] + 2.0 * radial[2] + 1.5 * normal[2],
    ];
    let hit = nearest_3d(&arc, query, &Search::DEFAULT)?;
    assert!(
        (hit.distance - 2.5).abs() < 1e-10,
        "nearest distance = {}, expected 2.5",
        hit.distance
    );
    for (i, (&got, &expected)) in hit.point.iter().zip(&on_arc).enumerate() {
        assert!((got - expected).abs() < 1e-8, "axis {i}: got {got}, expected {expected}");
    }
    Ok(())
}

#[test]
fn curve3d_through_interpolates_3d_helix_and_polyline_has_onesided_corner() -> Result<(), BoxError>
{
    let n = 17;
    let samples: Vec<[f64; 3]> = (0..n)
        .map(|k| {
            let t = f64::from(k) / f64::from(n - 1);
            let theta = TAU * 0.5 * t;
            // Non-uniform z (t^2) so 3D chord lengths differ from 2D xy chord lengths.
            [4.0 * theta.cos(), 4.0 * theta.sin(), 6.0 * t * t]
        })
        .collect();
    let helix = Curve3d::through(&samples)?;
    assert_eq!(helix.degree(), 3);
    assert!(!helix.is_closed());

    // Passes through every sample point within 1e-12.
    let mut chords = vec![0.0];
    let mut sum = 0.0;
    for w in samples.windows(2) {
        let [x0, y0, z0] = w[0];
        let [x1, y1, z1] = w[1];
        sum += (x1 - x0).hypot(y1 - y0).hypot(z1 - z0);
        chords.push(sum);
    }
    for (p, &c) in samples.iter().zip(&chords) {
        let u = c / sum;
        let got: [f64; 3] = point_3d(&helix, u)?;
        let err = (got[0] - p[0]).hypot(got[1] - p[1]).hypot(got[2] - p[2]);
        assert!(err < 1e-12, "interpolation error {err} at u={u}");
    }

    // Closed polyline check and one-sided tangents at a 3D corner.
    let corner = Curve3d::polyline(vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 0.0, 3.0]]);
    assert!(!corner.is_closed());
    let before: [f64; 3] = tangent_3d(&corner, 1.0, Side::Before)?;
    let after: [f64; 3] = tangent_3d(&corner, 1.0, Side::After)?;
    assert!((before[0] - 2.0).abs() < 1e-12 && before[2].abs() < 1e-12, "before={before:?}");
    assert!(after[0].abs() < 1e-12 && (after[2] - 3.0).abs() < 1e-12, "after={after:?}");

    let closed = Curve3d::polyline(vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 1.0],
        [-0.0, 0.0, 0.0],
    ]);
    assert!(closed.is_closed());
    Ok(())
}

#[test]
fn curve3d_is_a_path_for_ruled_surface_and_thickening_sdf() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    // Flat rectangular patch in z = 2.0: x ∈ [1, 5], y ∈ [1, 4], thickened to 1.0
    // (half-thickness 0.5 -> z ∈ [1.5, 2.5]).
    let p0 = g.add(Node::Curve3d(Curve3d::polyline(vec![[1.0, 1.0, 2.0], [5.0, 1.0, 2.0]])))?;
    let p1 = g.add(Node::Curve3d(Curve3d::polyline(vec![[1.0, 4.0, 2.0], [5.0, 4.0, 2.0]])))?;
    assert_eq!(g.get(p0)?.kind(), Kind::Path);

    let path0 = Path::of(&g, p0)?;
    let mid = path0.point(0.5)?;
    assert!(
        (mid[0] - 3.0).abs() < 1e-12
            && (mid[1] - 1.0).abs() < 1e-12
            && (mid[2] - 2.0).abs() < 1e-12
    );

    let surf = g.add(Node::Ruled(RuledNode::new(p0, p1)))?;
    let ruled = Ruled::of(&g, surf)?;
    let center = ruled.point(0.5, 0.5)?;
    assert!(
        (center[0] - 3.0).abs() < 1e-12
            && (center[1] - 2.5).abs() < 1e-12
            && (center[2] - 2.0).abs() < 1e-12
    );

    let law = g.add(Node::Law(Law::constant(1.0)))?;
    let solid = g.add(Node::Thickening(Thickening::new(surf, law, 1.0)))?;
    let settings = Settings::new(0.25, 3)?.with_hermite(160)?;
    let sdf = evaluate(&g, solid, &settings)?;
    // Voxel centre inside plate at (3.125, 2.625, 2.125): distance to z=2 is 0.125, φ = 0.125 - 0.5 = -0.375.
    let val = sdf.grid.value_at([12, 10, 8])?;
    assert!((val - (-0.375_f32)).abs() < 1e-5, "interior voxel value = {val}, expected -0.375");
    assert!(sdf.hermite.is_some(), "hermite data built for Curve3d thickening");

    // Evaluating a Curve3d directly as a solid is refused as NotASolid.
    let err = evaluate(&g, p0, &settings);
    assert!(matches!(err, Err(EvalError::NotASolid { node }) if node == p0), "{err:?}");
    Ok(())
}

#[test]
fn curve3d_canonical_roundtrip_and_limits() -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = g.add(Node::Curve3d(tilted_quarter_circle(3.0)))?;
    let bytes = canonical(&g, c)?;
    let (g2, c2) = read(&bytes)?;
    assert_eq!(canonical(&g2, c2)?, bytes);

    // Over ReadLimits::curve_points is refused before building the node.
    let small = ReadLimits { curve_points: 2, ..ReadLimits::DEFAULT };
    let err = read_with(&bytes, &small);
    assert!(matches!(err, Err(GraphError::OverLimit { limit: Limit::CurvePoints, .. })), "{err:?}");

    // Worst-case ReadLimits::DEFAULT (MAX_POINTS = 256) interpolation and nearest search.
    let pts: Vec<[f64; 3]> = (0..MAX_POINTS)
        .map(|k| {
            let t = f64::from(u32::try_from(k).unwrap())
                / f64::from(u32::try_from(MAX_POINTS - 1).unwrap());
            let th = TAU * t;
            [10.0 * th.cos(), 10.0 * th.sin(), 5.0 * t]
        })
        .collect();
    let big = Curve3d::through(&pts)?;
    let hit = nearest_3d(&big, [11.0, 0.0, 0.0], &Search::DEFAULT)?;
    assert!((hit.distance - 1.0).abs() < 1e-4, "max-points nearest distance = {}", hit.distance);
    Ok(())
}
