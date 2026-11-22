//! Q23's cause, part b: how precisely does stampino's search find a thickening's t*? At
//! every Hermite crossing of `main.rs`'s blades, the nearest point's t by
//! `surface::Ruled::nearest` and `Search::DEFAULT` is set against the reference's, and the
//! offset of φ it makes, τ′·δt/2, divided by the central differences' step of 10⁻³ of a
//! voxel, is printed beside the normal's error main.rs measured: the error such noise gives.

#[path = "../main.rs"]
#[allow(dead_code)]
mod q23;

use q23::{BoxError, Reference, blade};
use stampino::brodo::hermite::Hermite;
use stampino::brodo::tree::Axis;
use stampino::curve::Search;
use stampino::surface::Ruled as Surface;
use stampino::{Settings, evaluate};
use stampino_param::Law;

fn main() -> Result<(), BoxError> {
    // The law's largest slope, dτ/dt, for the linear laws main.rs takes: 1 and 1.8.
    for (name, law, slope) in [
        ("linear 0.2 to 1.2", Law::linear(0.2, 1.2), 1.0),
        ("linear 0.2 to 2.0", Law::linear(0.2, 2.0), 1.8),
    ] {
        for k in [0.3, 1.0] {
            for h in [0.5, 0.25] {
                let (graph, root, surface_id) = blade(k, law.clone(), 1.5)?;
                let sdf = evaluate(&graph, root, &Settings::new(h, 3)?.with_hermite(160)?)?;
                let surface = Surface::of(&graph, surface_id)?;
                let reference = Reference::new(Surface::of(&graph, surface_id)?, &law)?;
                let set: Hermite = sdf.hermite.ok_or("no Hermite data")?;
                let t = set.topology();
                let mut offsets = Vec::new();
                for n in t.leaf_numbers() {
                    for (axis, a) in Axis::ALL.into_iter().enumerate() {
                        for (i, v) in t.leaf_voxels(n)?.enumerate() {
                            let Some(c) = set.crossings().get(n, a, i) else { continue };
                            let mut p = v.map(|k| f64::from(k) * h);
                            p[axis] += f64::from(c.fraction) * h;
                            let found = surface.nearest(p, &Search::DEFAULT)?;
                            let (_, t_ref, _) = reference.nearest(p)?;
                            offsets.push((found.t - t_ref).abs());
                        }
                    }
                }
                offsets.sort_by(f64::total_cmp);
                let median = offsets[offsets.len() / 2];
                let largest = offsets[offsets.len() - 1];
                let noise = slope * largest / 2.0 / (1e-3 * h);
                println!(
                    "{name}, k {k}, h {h}: {} crossings, |δt| median {median:e}, largest \
                     {largest:e}; τ′·δt/2 over the step, at most {noise:e}",
                    offsets.len()
                );
            }
        }
    }
    Ok(())
}
