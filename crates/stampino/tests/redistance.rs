//! Tests of Hermite-QEF Euclidean redistancing (`stampino::redistance`, ARCHITECTURE.md §5.1,
//! ADR-0045).
//!
//! References are worked out independently of the code (TESTING.md T8): exact signed distance
//! to axis-aligned and rotated boxes, exact closed forms for cylinder, sphere and torus, and
//! sign preservation across every kind of field (`Thickening`, `Scroll`, `Blend`, `Tpms`,
//! `Shell`).

use std::error::Error;

use stampino::{Sdf, Settings, Unit, evaluate, redistance};
use stampino_param::primitives::{sphere, torus};
use stampino_param::{
    Blend, BlendOperation, CircularPattern, Curve, Cylinder, Difference, Extrusion, Graph,
    Intersection, Law, MeridionalMap, Node, NodeId, OnMap, Profile, Ruled, Scroll, Shell,
    Thickening, Tpms, TpmsKind, Transform, Union,
};

type BoxError = Box<dyn Error + Send + Sync>;

fn cuboid(g: &mut Graph, lo: [f64; 3], hi: [f64; 3]) -> Result<NodeId, BoxError> {
    let square = vec![[lo[0], lo[1]], [hi[0], lo[1]], [hi[0], hi[1]], [lo[0], hi[1]]];
    Ok(g.add(Node::Extrusion(Extrusion::new(square, lo[2], hi[2])))?)
}

fn voxel_centre(sdf: &Sdf, v: [i32; 3]) -> [f64; 3] {
    let m = sdf.meta.transform;
    let [x, y, z] = [f64::from(v[0]) + 0.5, f64::from(v[1]) + 0.5, f64::from(v[2]) + 0.5];
    [
        m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3],
        m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3],
        m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3],
    ]
}

fn box_sdf(p: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let c = [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1]), 0.5 * (lo[2] + hi[2])];
    let b = [0.5 * (hi[0] - lo[0]), 0.5 * (hi[1] - lo[1]), 0.5 * (hi[2] - lo[2])];
    let q = [(p[0] - c[0]).abs() - b[0], (p[1] - c[1]).abs() - b[1], (p[2] - c[2]).abs() - b[2]];
    let out = (q[0].max(0.0).powi(2) + q[1].max(0.0).powi(2) + q[2].max(0.0).powi(2)).sqrt();
    let inside = q[0].max(q[1]).max(q[2]).min(0.0);
    out + inside
}

fn max_band_error(
    sdf: &Sdf,
    h: f64,
    exact: &dyn Fn([f64; 3]) -> f64,
) -> Result<(f64, usize), BoxError> {
    let band = f64::from(sdf.grid.field().background());
    let mut max_err: f64 = 0.0;
    let mut checked = 0usize;
    let t = sdf.grid.topology();
    for leaf in t.leaf_numbers() {
        for v in t.leaf_voxels(leaf)? {
            let p = voxel_centre(sdf, v);
            let true_d = exact(p);
            if true_d.abs() >= band - h {
                continue;
            }
            let got = f64::from(sdf.grid.value_at(v)?);
            assert_eq!(got < 0.0, true_d < 0.0, "sign mismatch at {v:?}: got {got}, true {true_d}");
            max_err = max_err.max((got - true_d).abs());
            checked += 1;
        }
    }
    Ok((max_err, checked))
}

#[test]
fn a_union_seam_and_coplanar_boxes_match_exact_distance() -> Result<(), BoxError> {
    let h = 0.25;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    // Two touching boxes forming [-2, 2]^3, shifted off the lattice.
    let shift = [0.17 * h, 0.29 * h, 0.41 * h];
    let mut g = Graph::new(Unit::Millimetre);
    let a = cuboid(&mut g, [-2.0, -2.0, -2.0], [2.0, 2.0, 0.0])?;
    let b = cuboid(&mut g, [-2.0, -2.0, 0.0], [2.0, 2.0, 2.0])?;
    let u = g.add(Node::Union(Union::new(vec![a, b])))?;
    let moved = g.add(Node::Transform(Transform::new(u).moved(shift)))?;

    let raw = evaluate(&g, moved, &settings)?;
    let dist = redistance(&g, moved, &settings)?;
    assert!(dist.hermite.is_none());

    let exact = |p: [f64; 3]| {
        box_sdf([p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]], [-2.0; 3], [2.0; 3])
    };
    let (err, checked) = max_band_error(&dist, h, &exact)?;
    assert!(checked > 1000, "too few band voxels checked: {checked}");
    assert!(err <= 1e-5 * h, "axis-aligned union max error {err} > 1e-5*h");

    // Verify raw phi was indeed shallow at the seam (inside at z = 0) while redistance is deep.
    let seam_v = [0, 0, 0];
    let raw_seam = f64::from(raw.grid.value_at(seam_v)?);
    let dist_seam = f64::from(dist.grid.value_at(seam_v)?);
    assert!(raw_seam > -0.5, "expected shallow raw phi at seam, got {raw_seam}");
    assert!(
        dist_seam <= -f64::from(dist.grid.field().background()) + 1e-6,
        "expected deep clamped distance at seam, got {dist_seam}"
    );
    Ok(())
}

#[test]
fn a_ring_and_difference_rim_match_exact_distance() -> Result<(), BoxError> {
    let h = 0.25;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    let shift = [0.23 * h, 0.37 * h, 0.13 * h];

    // Ring: 4-copy circular pattern forming [-2, 2]^2 x [-1, 1]
    let mut g = Graph::new(Unit::Millimetre);
    let block = cuboid(&mut g, [0.0, 0.0, -1.0], [2.0, 2.0, 1.0])?;
    let pat = g.add(Node::CircularPattern(CircularPattern::new(block, 4)))?;
    let moved = g.add(Node::Transform(Transform::new(pat).moved(shift)))?;
    let dist = redistance(&g, moved, &settings)?;
    let exact = |p: [f64; 3]| {
        box_sdf(
            [p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]],
            [-2.0, -2.0, -1.0],
            [2.0, 2.0, 1.0],
        )
    };
    let (err, checked) = max_band_error(&dist, h, &exact)?;
    assert!(checked > 500);
    assert!(err <= 1e-5 * h, "ring max error {err} > 1e-5*h");

    // Coplanar intersection forming [0, 2] x [-2, 2] x [-2, 2]
    let mut gi = Graph::new(Unit::Millimetre);
    let a = cuboid(&mut gi, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let b = cuboid(&mut gi, [0.0, -2.0, -2.0], [4.0, 2.0, 2.0])?;
    let inter = gi.add(Node::Intersection(Intersection::new(a, b)))?;
    let mi = gi.add(Node::Transform(Transform::new(inter).moved(shift)))?;
    let di = redistance(&gi, mi, &settings)?;
    let exact_i = |p: [f64; 3]| {
        box_sdf(
            [p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]],
            [0.0, -2.0, -2.0],
            [2.0, 2.0, 2.0],
        )
    };
    let (ei, _) = max_band_error(&di, h, &exact_i)?;
    assert!(ei <= 1e-5 * h, "coplanar max error {ei} > 1e-5*h");

    // Flush difference pocket: outside the open top at (0, 0, 2.1) must be outside and accurate.
    let mut gf = Graph::new(Unit::Millimetre);
    let outer = cuboid(&mut gf, [-3.0, -3.0, -2.0], [3.0, 3.0, 2.0])?;
    let pocket = cuboid(&mut gf, [-1.0, -1.0, 0.0], [1.0, 1.0, 2.0])?;
    let diff = gf.add(Node::Difference(Difference::new(outer, pocket)))?;
    let mf = gf.add(Node::Transform(Transform::new(diff).moved(shift)))?;
    let df = redistance(&gf, mf, &settings)?;
    let v_pocket = [0, 0, 4]; // centre ~ (0.125, 0.125, 1.125) inside open pocket, dist ~ 1.0 to walls
    let val = f64::from(df.grid.value_at(v_pocket)?);
    assert!(val > 0.5, "expected positive distance inside flush pocket, got {val}");
    Ok(())
}

#[test]
fn curved_solids_converge_quadratically() -> Result<(), BoxError> {
    let shift_frac = [0.17, 0.29, 0.41];
    type SolidCase =
        (&'static str, fn(&mut Graph) -> Result<NodeId, BoxError>, fn([f64; 3]) -> f64);
    let cases: [SolidCase; 3] = [
        (
            "cylinder",
            |g| Ok(g.add(Node::Cylinder(Cylinder::new(5.0, -5.0, 5.0)))?),
            |[x, y, z]| {
                let dr = x.hypot(y) - 5.0;
                let dz = z.abs() - 5.0;
                dr.max(0.0).hypot(dz.max(0.0)) + dr.max(dz).min(0.0)
            },
        ),
        ("sphere", |g| Ok(sphere(g, 5.0)?), |[x, y, z]| (x * x + y * y + z * z).sqrt() - 5.0),
        ("torus", |g| Ok(torus(g, 8.0, 2.0)?), |[x, y, z]| (x.hypot(y) - 8.0).hypot(z) - 2.0),
    ];

    // The tiles a redistanced solid holds, the leaves its pruning made tiles among them.
    let mut tiles = 0usize;
    for (name, build, exact_local) in cases {
        let mut errs = [0.0; 2];
        for (idx, h) in [0.5, 0.25].into_iter().enumerate() {
            let shift = [shift_frac[0] * h, shift_frac[1] * h, shift_frac[2] * h];
            let mut g = Graph::new(Unit::Millimetre);
            let node = build(&mut g)?;
            let moved = g.add(Node::Transform(Transform::new(node).moved(shift)))?;
            let sdf = redistance(&g, moved, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
            let (err, checked) = max_band_error(&sdf, h, &|p| {
                exact_local([p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]])
            })?;
            assert!(checked > 200);
            errs[idx] = err;
            tiles += inside_tiles(&sdf, name)?;
        }
        let ratio = errs[0] / errs[1];
        assert!(
            errs[1] <= 0.05 * 0.25,
            "{name} h=0.25 error {} > 0.05*h ({})",
            errs[1],
            0.05 * 0.25
        );
        assert!(ratio >= 3.5, "{name} convergence ratio {ratio:.2} < 3.5");
    }
    assert!(tiles > 0, "no tile to judge");
    Ok(())
}

/// How many tiles `sdf` holds, each checked to be inside, at the band's depth: a tile lies
/// wholly past the band, and the solids here have no outside tile. A tile made outside
/// would read as empty space within the solid.
fn inside_tiles(sdf: &Sdf, name: &str) -> Result<usize, BoxError> {
    let band = sdf.grid.field().background();
    let t = sdf.grid.topology();
    for n in t.tile_numbers() {
        let value = sdf.grid.field().tile(t, n)?;
        assert!(value.to_bits() == (-band).to_bits(), "{name}: a tile at {value}, not -{band}");
    }
    Ok(t.tile_count())
}

#[test]
fn rotated_box_is_bounded_and_keeps_hermite_when_asked() -> Result<(), BoxError> {
    let h = 0.25;
    let angle = 30.0_f64.to_radians();
    let shift = [0.17 * h, 0.29 * h, 0.41 * h];
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [-2.0, -2.0, -2.0], [2.0, 2.0, 2.0])?;
    let t =
        g.add(Node::Transform(Transform::new(b).turned([0.0, 0.0, 1.0], angle).moved(shift)))?;
    let settings =
        Settings::new(h, Settings::DEFAULT_BAND)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = redistance(&g, t, &settings)?;
    assert!(sdf.hermite.is_some());
    let (s, c) = (-angle).sin_cos();
    let exact = |p: [f64; 3]| {
        let [dx, dy, dz] = [p[0] - shift[0], p[1] - shift[1], p[2] - shift[2]];
        box_sdf([c * dx - s * dy, s * dx + c * dy, dz], [-2.0; 3], [2.0; 3])
    };
    let (err, checked) = max_band_error(&sdf, h, &exact)?;
    assert!(checked > 500);
    assert!(err <= 0.5 * h, "rotated box error {err} > 0.5*h");
    Ok(())
}

fn check_signs(g: &Graph, root: NodeId, settings: &Settings, name: &str) -> Result<(), BoxError> {
    let raw = evaluate(g, root, settings)?;
    let dist = redistance(g, root, settings)?;
    let t = dist.grid.topology();
    assert!(t.leaf_count() > 0, "{name}: empty grid");
    let mut inside = 0usize;
    for leaf in t.leaf_numbers() {
        for v in t.leaf_voxels(leaf)? {
            let d = dist.grid.value_at(v)?;
            let r = raw.grid.value_at(v)?;
            assert!(d.is_finite(), "{name}: non-finite at {v:?}");
            assert_eq!(d < 0.0, r < 0.0, "{name}: sign flipped at {v:?}");
            if d < 0.0 {
                inside += 1;
            }
        }
    }
    assert!(inside > 0, "{name}: no inside voxels");
    Ok(())
}

#[test]
fn every_kind_of_field_redistances_preserving_signs() -> Result<(), BoxError> {
    let settings = Settings::new(0.5, Settings::DEFAULT_BAND)?;

    // 1. Blend
    let mut gb = Graph::new(Unit::Millimetre);
    let a = cuboid(&mut gb, [-3.0, -1.5, -1.5], [1.0, 1.5, 1.5])?;
    let b = cuboid(&mut gb, [-1.5, -3.0, -1.5], [1.5, 1.0, 1.5])?;
    let bl = gb.add(Node::Blend(Blend::new(BlendOperation::Union, a, b, 1.0)))?;
    check_signs(&gb, bl, &settings, "blend")?;

    // 2. Tpms
    let mut gt = Graph::new(Unit::Millimetre);
    let bx = cuboid(&mut gt, [-4.0, -4.0, -4.0], [4.0, 4.0, 4.0])?;
    let tp = gt.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, bx, 4.0, 1.0)))?;
    check_signs(&gt, tp, &settings, "tpms")?;

    // 3. Shell
    let mut gs = Graph::new(Unit::Millimetre);
    let sb = cuboid(&mut gs, [-3.0, -3.0, -3.0], [3.0, 3.0, 3.0])?;
    let sh = gs.add(Node::Shell(Shell::new(sb, 1.2)))?;
    check_signs(&gs, sh, &settings, "shell")?;

    // 4. Thickening
    let mut gth = Graph::new(Unit::Millimetre);
    let m1 = gth.add(Node::Curve(Curve::polyline(vec![[4.0, -2.0], [4.0, 2.0]])))?;
    let m2 = gth.add(Node::Curve(Curve::polyline(vec![[7.0, -2.0], [7.0, 2.0]])))?;
    let map1 = gth.add(Node::MeridionalMap(MeridionalMap::new(m1)))?;
    let map2 = gth.add(Node::MeridionalMap(MeridionalMap::new(m2)))?;
    let c1 = gth.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [1.0, 0.3]])))?;
    let c2 = gth.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [0.57, 0.3]])))?;
    let p1 = gth.add(Node::OnMap(OnMap::new(map1, c1)))?;
    let p2 = gth.add(Node::OnMap(OnMap::new(map2, c2)))?;
    let surf = gth.add(Node::Ruled(Ruled::new(p1, p2)))?;
    let law = gth.add(Node::Law(Law::constant(1.2)))?;
    let th = gth.add(Node::Thickening(Thickening::new(surf, law, 2.0)))?;
    check_signs(&gth, th, &settings, "thickening")?;

    // 5. Scroll
    let mut gsc = Graph::new(Unit::Millimetre);
    let rc = gsc.add(Node::Law(Law::constant(5.0)))?;
    let sc = gsc.add(Node::Law(Law::constant(1.0)))?;
    let prof = Profile::Polygon(vec![[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]);
    let scr =
        gsc.add(Node::Scroll(Scroll::new(prof, [rc, sc], 0.0, [0.0.into(), 2.0.into()], 2.0)))?;
    check_signs(&gsc, scr, &settings, "scroll")?;
    Ok(())
}
