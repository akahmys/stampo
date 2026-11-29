//! Mass properties and surface area of a B-rep, integrated over its faces by arris
//! (ARCHITECTURE.md §6, ADR-0047).

use arris::math::Control;
use arris::ops::measure::mass_properties as arris_mass_properties;
use arris::topo::{Body, Model};
use stampino::{EvalError, MassProperties};

use crate::Brep;
use crate::error::BrepError;

/// One body's measured mass properties and surface area from arris.
struct Part {
    volume: f64,
    area: f64,
    centroid: [f64; 3],
    inertia: [[f64; 3]; 3],
}

/// Measures `brep`'s mass properties and surface area in millimetres.
///
/// When `brep` holds more than one solid, it is fused first so overlapping operands are not
/// double-counted; disjoint lumps after fusion are combined by the parallel-axis theorem.
pub(crate) fn measure(brep: &Brep) -> Result<(MassProperties, f64), BrepError> {
    if brep.bodies.len() >= 2 {
        let fused = brep.fused()?;
        measure_bodies(&fused.model, &fused.bodies, brep.root)
    } else {
        measure_bodies(&brep.model, &brep.bodies, brep.root)
    }
}

/// Measures pairwise-disjoint `bodies` in `model` and combines them about their common
/// centroid.
fn measure_bodies(
    model: &Model,
    bodies: &[Body],
    root: stampino_param::NodeId,
) -> Result<(MassProperties, f64), BrepError> {
    if bodies.is_empty() {
        return Err(BrepError::Eval(EvalError::NoVolume));
    }
    let mut parts = Vec::with_capacity(bodies.len());
    for &body in bodies {
        let p = arris_mass_properties(model, body, &Control::NONE)
            .map_err(|e| BrepError::Kernel { node: root, message: e.to_string() })?;
        let m = &p.inertia;
        let inertia = [[m.m11, m.m12, m.m13], [m.m21, m.m22, m.m23], [m.m31, m.m32, m.m33]];
        parts.push(Part {
            volume: p.volume,
            area: p.area,
            centroid: [p.centroid.x, p.centroid.y, p.centroid.z],
            inertia,
        });
    }
    combine(&parts)
}

/// Combines pairwise-disjoint `parts` by the parallel-axis theorem.
fn combine(parts: &[Part]) -> Result<(MassProperties, f64), BrepError> {
    let mut volume = 0.0;
    let mut area = 0.0;
    let mut first = [0.0; 3];
    for p in parts {
        volume += p.volume;
        area += p.area;
        for (f, c) in first.iter_mut().zip(p.centroid) {
            *f += p.volume * c;
        }
    }
    if volume <= 0.0 {
        return Err(BrepError::Eval(EvalError::NoVolume));
    }
    let [cx, cy, cz] = first.map(|f| f / volume);
    let centroid = [cx, cy, cz];
    let mut inertia = [[0.0; 3]; 3];
    for p in parts {
        let [px, py, pz] = p.centroid;
        let d = [px - cx, py - cy, pz - cz];
        let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        for ((row, prow), (i, di)) in
            inertia.iter_mut().zip(p.inertia).zip(d.into_iter().enumerate())
        {
            for ((cell, pcell), (j, dj)) in row.iter_mut().zip(prow).zip(d.into_iter().enumerate())
            {
                let shift = if i == j { d2 } else { 0.0 } - di * dj;
                *cell += pcell + p.volume * shift;
            }
        }
    }
    Ok((MassProperties { volume, centroid, inertia }, area))
}
