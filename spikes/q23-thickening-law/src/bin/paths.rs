//! Q23's noise: is a path's point, the meridional map carried into space, smooth in t at
//! the worst crossings' t? Each second difference of the surface's point at s = 0.5, of a
//! step of 10⁻⁷ in t, over a window of ±10⁻⁵ about t, is set against its median: a smooth
//! curve's second differences stay near |S_tt|·10⁻¹⁴; noise in the point of size ε shows as
//! second differences of about ε.

#[path = "../main.rs"]
#[allow(dead_code)]
mod q23;

use q23::{BoxError, blade};
use stampino::surface::Ruled as Surface;
use stampino_param::Law;

fn main() -> Result<(), BoxError> {
    for (k, ts) in [(0.3, [0.679_998_757, 0.875_120_364, 0.5]), (1.0, [0.347_152_909, 0.520_412_402, 0.5])] {
        let (graph, _, surface_id) = blade(k, Law::constant(0.6), 1.5)?;
        let surface = Surface::of(&graph, surface_id)?;
        for t0 in ts {
            let step = 1e-7;
            let mut second = Vec::new();
            for i in -100..=100 {
                let t = t0 + f64::from(i) * step;
                let (a, m, b) =
                    (surface.point(0.5, t - step)?, surface.point(0.5, t)?, surface.point(0.5, t + step)?);
                let d2 = (0..3).map(|c| (a[c] - 2.0 * m[c] + b[c]).powi(2)).sum::<f64>().sqrt();
                second.push(d2);
            }
            second.sort_by(f64::total_cmp);
            println!(
                "k {k}, t {t0}: second differences of step 1e-7, median {:e}, largest {:e}",
                second[second.len() / 2],
                second[second.len() - 1]
            );
        }
    }
    Ok(())
}
