//! Q6: does a thickening's φ = d − τ(t*)/2 change faster than the distance? φ is computed
//! from stampino's ruled surface and law, then |∇φ| by central differences and |Δφ|/|Δp| over
//! pairs a voxel apart, at points within the band, |φ| ≤ 1.5.

use stampino::curve::Search;
use stampino::law::value;
use stampino::path::Path;
use stampino::surface::Ruled;
use stampino_param::{Curve, Law};

fn main() {
    let hub = Curve::polyline(vec![[1.5, 0.0], [6.0, 0.0]]);
    let shroud = Curve::polyline(vec![[1.5, 3.0], [6.0, 3.0]]);
    let length = 4.0_f64.ln();
    let line = |k: f64| Curve::polyline(vec![[0.0, 0.0], [length, k * length]]);
    let laws = [
        ("linear 0.4 to 1.2", Law::linear(0.4, 1.2)),
        ("peak 1.0, ends 0.2", Law::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![0.2, 1.8, 0.2], vec![1.0; 3])),
        ("linear 0.2 to 2.0", Law::linear(0.2, 2.0)),
    ];
    for (k_hub, k_shroud) in [(0.7, 0.7), (0.7, 1.1), (1.5, 1.5)] {
        let (a, b) = (line(k_hub), line(k_shroud));
        let surface = Ruled::new(Path::new(&hub, &a).unwrap(), Path::new(&shroud, &b).unwrap());
        for (name, law) in &laws {
            let phi = |p: [f64; 3]| {
                let n = surface.nearest(p, &Search::DEFAULT).unwrap();
                n.distance - 0.5 * value::<f64>(law, n.t).unwrap()
            };
            let (mut grad_max, mut pair_max, mut count, mut over) = (0.0_f64, 0.0_f64, 0, 0);
            let (h, delta) = (0.5, 1e-5);
            let mut worst = [0.0; 3];
            for i in 0..36 {
                for j in 0..36 {
                    for l in 0..10 {
                        let p = [-7.0 + 0.4 * f64::from(i), -7.0 + 0.4 * f64::from(j), -1.0 + 0.5 * f64::from(l)];
                        let v = phi(p);
                        if v.abs() > 1.5 {
                            continue;
                        }
                        count += 1;
                        let mut g2 = 0.0;
                        for axis in 0..3 {
                            let (mut lo, mut hi) = (p, p);
                            lo[axis] -= delta;
                            hi[axis] += delta;
                            g2 += ((phi(hi) - phi(lo)) / (2.0 * delta)).powi(2);
                            let mut q = p;
                            q[axis] += h;
                            pair_max = pair_max.max((phi(q) - v).abs() / h);
                        }
                        let g = g2.sqrt();
                        if g > 1.0 + 1e-6 {
                            over += 1;
                        }
                        if g > grad_max {
                            (grad_max, worst) = (g, p);
                        }
                    }
                }
            }
            println!(
                "k {k_hub}/{k_shroud}, {name}: {count} points; max |grad| {grad_max:.6} at {worst:?}; {over} over 1; max pair ratio {pair_max:.6}"
            );
        }
    }
}
