//! A curve's derivative (ARCHITECTURE.md §4.1) against derivatives worked out another way
//! (TESTING.md T8).
//!
//! A circle's quarter is the rational quadratic of control points (1, 0), (1, 1), (0, 1),
//! weights 1, w = √2/2, 1, on s in [0, 1]: its point's numerators are
//! Nx = (1−s)² + 2ws(1−s) and Ny = 2ws(1−s) + s², its angle θ = atan2(Ny, Nx), and
//! dθ/ds = (Nx·Ny′ − Ny·Nx′)/(Nx² + Ny²), with Nx′ = −2(1−s) + 2w(1−2s) and
//! Ny′ = 2w(1−2s) + 2s. `Curve::circle`'s parameter is s/4 on each quarter, so its
//! derivative is r·4·dθ/ds along (−sin θ, cos θ), the quarter's turn added to θ.

use std::error::Error;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

use stampino::curve::{Side, tangent};
use stampino_param::Curve;

type BoxError = Box<dyn Error + Send + Sync>;

#[test]
fn a_circle_s_derivative_is_its_angle_s() -> Result<(), BoxError> {
    let (centre, r) = ([2.0, -1.0], 3.7);
    let circle = Curve::circle(centre, r);
    let w = FRAC_1_SQRT_2;
    let mut worst = 0.0_f64;
    for k in 0..400_u32 {
        let u = f64::from(k) / 400.0;
        let quarter = (k / 100) % 4;
        let s = 4.0 * u - f64::from(quarter);
        let (nx, ny) =
            ((1.0 - s).powi(2) + 2.0 * w * s * (1.0 - s), 2.0 * w * s * (1.0 - s) + s * s);
        let (dnx, dny) =
            (-2.0 * (1.0 - s) + 2.0 * w * (1.0 - 2.0 * s), 2.0 * w * (1.0 - 2.0 * s) + 2.0 * s);
        let dtheta = (nx * dny - ny * dnx) / (nx * nx + ny * ny);
        let theta = ny.atan2(nx) + FRAC_PI_2 * f64::from(quarter);
        let speed = r * 4.0 * dtheta;
        let want = [-speed * theta.sin(), speed * theta.cos()];
        for side in [Side::Before, Side::After] {
            let got: [f64; 2] = tangent(&circle, u, side)?;
            let off = (got[0] - want[0]).hypot(got[1] - want[1]) / speed;
            worst = worst.max(off);
        }
    }
    assert!(worst < 1e-12, "the worst relative error is {worst}");
    Ok(())
}

#[test]
fn a_circle_s_speed_is_not_constant() -> Result<(), BoxError> {
    let circle = Curve::circle([0.0, 0.0], 1.0);
    let speed = |u: f64| -> Result<f64, BoxError> {
        let [x, y]: [f64; 2] = tangent(&circle, u, Side::After)?;
        Ok(x.hypot(y))
    };
    // By the module's formula, at a quarter's end (s = 0) dθ/ds = 2w; at its middle
    // (s = ½), Nx = Ny = ¼ + w/2, Nx′ = −1, Ny′ = 1, so dθ/ds = 1/Nx = 4/(1 + 2w). The
    // speeds, 4·dθ/ds, are about 5.657 and 6.627.
    let (end, middle) = (speed(0.0)?, speed(0.125)?);
    assert!((end - 4.0 * 2.0 * FRAC_1_SQRT_2).abs() < 1e-12, "{end}");
    assert!((middle - 16.0 / (1.0 + 2.0 * FRAC_1_SQRT_2)).abs() < 1e-12, "{middle}");
    Ok(())
}

#[test]
fn a_polyline_s_derivatives_are_its_edges_from_either_side() -> Result<(), BoxError> {
    let line = Curve::polyline(vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [1.0, -1.5]]);
    let edges = [[4.0, 0.0], [0.0, 3.0], [-3.0, -4.5]];
    let bits = |v: [f64; 2]| v.map(f64::to_bits);
    for (k, edge) in edges.iter().enumerate() {
        let start = f64::from(u32::try_from(k)?);
        for u in [start + 0.25, start + 0.5] {
            for side in [Side::Before, Side::After] {
                assert_eq!(bits(tangent(&line, u, side)?), bits(*edge), "{u} {side:?}");
            }
        }
        assert_eq!(bits(tangent(&line, start, Side::After)?), bits(*edge), "leaving {start}");
        assert_eq!(
            bits(tangent(&line, start + 1.0, Side::Before)?),
            bits(*edge),
            "coming to {}",
            start + 1.0
        );
    }
    assert_eq!(bits(tangent(&line, 0.0, Side::Before)?), bits(edges[0]), "before the first knot");
    assert_eq!(bits(tangent(&line, 3.0, Side::After)?), bits(edges[2]), "after the last knot");
    Ok(())
}

#[test]
fn a_tangent_in_f32_rounds_the_f64_one() -> Result<(), BoxError> {
    let circle = Curve::circle([0.5, 0.25], 2.0);
    for k in 0..40_u32 {
        let u = f64::from(k) / 40.0;
        let wide: [f64; 2] = tangent(&circle, u, Side::After)?;
        let narrow: [f32; 2] = tangent(&circle, u, Side::After)?;
        for (a, b) in wide.iter().zip(narrow) {
            assert!((a - f64::from(b)).abs() < 1e-5 * a.abs().max(1.0), "{u}: {a} against {b}");
        }
    }
    Ok(())
}
