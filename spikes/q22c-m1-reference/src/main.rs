//! Q22c: a reference for M1's impeller's mass properties made apart from its SDF, and the
//! error of `corrected`, Q22's means, against it.
//!
//! The reference is arris's `mass_properties`, integrated over the faces of the B-rep
//! `stampino-brep` builds. M1 is a hub and seven blades in a union; the reference takes it
//! (a) fused into one solid by `Brep::fused`, and (b) by its parts, the hub and each blade
//! less the hub, arris's `cut`: M1 = hub + Σₖ (bladeₖ − hub), each quantity a sum of the
//! parts' moments. The area by (b) is the hub's and each blade-less-hub's, less twice the
//! face the cut leaves on the hub's top, F: once as the cut's own face, once as the hub's top
//! the blade covers. That holds where every blade's foot lies on the hub's flat top and the
//! blades do not meet each other, which the program measures: the blades' boundary points,
//! by arris's tessellation, below z = 0 lie within the top's range of ρ, none below the hub's
//! bottom or past its rim, and no blade's boundary point lies inside another blade.
//!
//! The reference's own error, per quantity: the hub's faces are exact (planes and cylinders),
//! checked against Pappus's theorem; each blade's faces are fitted (ADR-0030), off the
//! blade's own definition by d, measured as the largest |φ| at its tessellation's points, φ
//! the thickening's distance to the ruled surface less half the law's thickness at the
//! nearest point's t. A boundary moved by at most d moves the volume by at most d·A, the first
//! moment by d·A·r, the second moments by d·A·r², A a blade's area and r the farthest of its
//! points from the origin; the bounds below carry those through to the centroid and the
//! inertia about it.

use std::f64::consts::PI;

use stampino::curve::Search;
use stampino::{Sdf, Settings, evaluate, surface_nets};
use stampino_brep::arris::math::Control;
use stampino_brep::arris::mesh::tessellate;
use stampino_brep::arris::ops::{cut, measure::mass_properties};
use stampino_brep::arris::topo::{Body, Model};
use stampino_param::{Node, Profile, Representation};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type M3 = [[f64; 3]; 3];

/// Moments about the origin: volume, ∫ x dV, ∫ x xᵀ dV; and the area.
#[derive(Clone, Copy, Debug, Default)]
struct Moments {
    volume: f64,
    first: [f64; 3],
    second: M3,
    area: f64,
}

impl Moments {
    fn add(&mut self, sign: f64, o: &Self) {
        self.volume += sign * o.volume;
        self.area += sign * o.area;
        for i in 0..3 {
            self.first[i] += sign * o.first[i];
            for j in 0..3 {
                self.second[i][j] += sign * o.second[i][j];
            }
        }
    }

    fn centroid(&self) -> [f64; 3] {
        self.first.map(|f| f / self.volume)
    }

    /// The inertia tensor about the centroid, ∫ (|r|² I − r rᵀ) dV.
    fn inertia(&self) -> M3 {
        let c = self.centroid();
        let mut about = self.second;
        for i in 0..3 {
            for j in 0..3 {
                about[i][j] -= self.volume * c[i] * c[j];
            }
        }
        let trace = about[0][0] + about[1][1] + about[2][2];
        let mut out = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                out[i][j] = if i == j { trace } else { 0.0 } - about[i][j];
            }
        }
        out
    }
}

/// A body's moments by arris: its mass properties carried back to the origin.
fn arris_moments(m: &Model, body: Body) -> Result<Moments, BoxError> {
    let p = mass_properties(m, body, &Control::NONE)?;
    let c = [p.centroid.x, p.centroid.y, p.centroid.z];
    let v = p.volume;
    // ∫ (r−c)(r−c)ᵀ dV from the inertia: S = tr(I)/2 · I − I.
    let inertia = |i: usize, j: usize| p.inertia[(i, j)];
    let half = 0.5 * (inertia(0, 0) + inertia(1, 1) + inertia(2, 2));
    let mut second = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let s = if i == j { half } else { 0.0 } - inertia(i, j);
            second[i][j] = s + v * c[i] * c[j];
        }
    }
    Ok(Moments { volume: v, first: c.map(|x| v * x), second, area: p.area })
}

/// ∫∫ ρ^a z^b dA over the polygon, exactly, by Green's theorem along each edge with
/// Gauss–Legendre's four points (degree seven).
fn polygon_integral(profile: &[[f64; 2]], a: i32, b: i32) -> f64 {
    let nodes = [-0.861_136_311_594_052_6, -0.339_981_043_584_856_3, 0.339_981_043_584_856_3, 0.861_136_311_594_052_6];
    let weights = [0.347_854_845_137_453_9, 0.652_145_154_862_546_1, 0.652_145_154_862_546_1, 0.347_854_845_137_453_9];
    let mut sum = 0.0;
    for k in 0..profile.len() {
        let (p, q) = (profile[k], profile[(k + 1) % profile.len()]);
        for (x, w) in nodes.iter().zip(weights) {
            let s = 0.5 * (x + 1.0);
            let rho = p[0] + s * (q[0] - p[0]);
            let z = p[1] + s * (q[1] - p[1]);
            // ∮ F dz with ∂F/∂ρ = ρ^a z^b, anticlockwise in (ρ, z).
            sum += 0.5 * w * rho.powi(a + 1) / f64::from(a + 1) * z.powi(b) * (q[1] - p[1]);
        }
    }
    sum
}

/// The hub's moments by Pappus's theorem, from its profile in (ρ, z).
fn pappus(profile: &[[f64; 2]]) -> Moments {
    let v = 2.0 * PI * polygon_integral(profile, 1, 0);
    let fz = 2.0 * PI * polygon_integral(profile, 1, 1);
    let rr = 2.0 * PI * polygon_integral(profile, 3, 0); // ∫ ρ² dV
    let zz = 2.0 * PI * polygon_integral(profile, 1, 2);
    let mut second = [[0.0; 3]; 3];
    second[0][0] = 0.5 * rr;
    second[1][1] = 0.5 * rr;
    second[2][2] = zz;
    // Its area: each edge turned, 2π times its length times its mean ρ.
    let mut area = 0.0;
    for k in 0..profile.len() {
        let (p, q) = (profile[k], profile[(k + 1) % profile.len()]);
        area += 2.0 * PI * (q[0] - p[0]).hypot(q[1] - p[1]) * 0.5 * (p[0] + q[0]);
    }
    // A profile wound clockwise gives every integral negated.
    let s = v.signum();
    Moments { volume: s * v, first: [0.0, 0.0, s * fz], second: second.map(|r| r.map(|x| s * x)), area }
}

/// The relative error of `got` against `want`: volume, centroid over `size`, inertia in the
/// Frobenius norm, area.
fn errors(got: &Moments, want: &Moments, size: f64) -> [f64; 4] {
    let (gc, wc) = (got.centroid(), want.centroid());
    let dc = (0..3).map(|i| (gc[i] - wc[i]).powi(2)).sum::<f64>().sqrt() / size;
    let (gi, wi) = (got.inertia(), want.inertia());
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..3 {
        for j in 0..3 {
            num += (gi[i][j] - wi[i][j]).powi(2);
            den += wi[i][j].powi(2);
        }
    }
    [(got.volume - want.volume).abs() / want.volume, dc, (num / den).sqrt(), (got.area - want.area).abs() / want.area]
}

/// The blade's own definition: φ = d − τ(t*)/2.
struct Blade<'g> {
    surface: stampino::surface::Ruled<'g>,
    law: &'g stampino_param::Law,
}

impl Blade<'_> {
    fn phi(&self, p: [f64; 3]) -> Result<f64, BoxError> {
        let near = self.surface.nearest(p, &Search::DEFAULT)?;
        let tau: f64 = stampino::law::value(self.law, near.t)?;
        Ok(near.distance - 0.5 * tau)
    }
}

/// `corrected`'s moments of `sdf` at a voxel of `h`, with the mesh's area and delta's, as
/// Q22 takes them.
fn measured(sdf: &Sdf, h: f64) -> Result<(Moments, f64, f64), BoxError> {
    let mesh = surface_nets(sdf)?;
    let mut area = 0.0;
    for tri in &mesh.triangles {
        let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
        let e1 = [0, 1, 2].map(|i| b[i] - a[i]);
        let e2 = [0, 1, 2].map(|i| c[i] - a[i]);
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    }
    let t = sdf.grid.topology();
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for n in t.leaf_numbers() {
        for v in t.leaf_voxels(n)? {
            for a in 0..3 {
                lo[a] = lo[a].min(v[a] - 1);
                hi[a] = hi[a].max(v[a] + 1);
            }
        }
    }
    let at = |v: [i32; 3]| -> Result<f64, BoxError> { Ok(f64::from(sdf.grid.value_at(v)?)) };
    let cube = h * h * h;
    let eps = 1.5 * h;
    let (mut m, mut delta) = (Moments::default(), 0.0);
    for z in lo[2]..=hi[2] {
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                let phi = at([x, y, z])?;
                let p = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                let w = (0.5 - phi / h).clamp(0.0, 1.0);
                if w > 0.0 {
                    m.volume += w * cube;
                    for i in 0..3 {
                        m.first[i] += w * cube * p[i];
                        for j in 0..3 {
                            m.second[i][j] += w * cube * (p[i] * p[j] + if i == j { h * h / 12.0 } else { 0.0 });
                        }
                    }
                }
                if phi.abs() < eps {
                    let d = |a: usize| -> Result<f64, BoxError> {
                        let (mut u, mut w) = ([x, y, z], [x, y, z]);
                        u[a] += 1;
                        w[a] -= 1;
                        Ok((at(u)? - at(w)?) / (2.0 * h))
                    };
                    let g = (d(0)?.powi(2) + d(1)?.powi(2) + d(2)?.powi(2)).sqrt();
                    delta += (1.0 + (PI * phi / eps).cos()) / (2.0 * eps) * g * cube;
                }
            }
        }
    }
    m.area = area;
    Ok((m, area, delta))
}

fn print_moments(label: &str, m: &Moments) {
    let c = m.centroid();
    let i = m.inertia();
    println!(
        "{label}: volume {:.9}, area {:.9}, centroid {:.9} {:.9} {:.9}, inertia diagonal {:.6} {:.6} {:.6}, off {:.6e} {:.6e} {:.6e}",
        m.volume, m.area, c[0], c[1], c[2], i[0][0], i[1][1], i[2][2], i[0][1], i[0][2], i[1][2]
    );
}

fn main() -> Result<(), BoxError> {
    let path = format!("{}/../../crates/stampino/tests/golden/m1_radial_impeller.json", env!("CARGO_MANIFEST_DIR"));
    let (g, root) = stampino_param::read(&std::fs::read(path)?)?;
    // The hub, the blade and the copies, from the graph: a composite's union of a revolution
    // and a circular pattern of a thickening.
    let Node::Composite(c) = g.get(root)? else { return Err("M1's root is not a composite".into()) };
    let union = c.root().ok_or("no root")?;
    let Node::Union(u) = g.get(union)? else { return Err("not a union".into()) };
    let (mut hub, mut blade) = (None, None);
    for &op in u.operands() {
        match g.get(op)? {
            Node::Revolution(r) => hub = Some((op, r)),
            Node::CircularPattern(p) => blade = Some(p.operand()),
            _ => return Err("an operand of another kind".into()),
        }
    }
    let ((hub_id, revolution), blade_id) = (hub.ok_or("no hub")?, blade.ok_or("no blade")?);
    let Profile::Polygon(profile) = revolution.profile() else { return Err("a hub of a curve".into()) };
    println!("hub profile (rho, z): {profile:?}");
    let Node::Thickening(th) = g.get(blade_id)? else { return Err("not a thickening".into()) };
    let Node::Law(law) = g.get(th.law())? else { return Err("not a law".into()) };
    let def = Blade { surface: stampino::surface::Ruled::of(&g, th.surface())?, law };
    let _ = hub_id;

    // The B-rep, solids apart.
    let Representation::Brep(b) = g.representation(root)? else { return Err("no B-rep".into()) };
    let brep = stampino_brep::brep(&b)?;
    let bodies = brep.bodies().to_vec();
    println!("B-rep: {} solids", bodies.len());
    let mut model = brep.model().clone();
    let hub_body = bodies[0];
    let hub_m = arris_moments(&model, hub_body)?;
    print_moments("hub by arris", &hub_m);
    let hub_p = pappus(profile);
    print_moments("hub by Pappus", &hub_p);
    println!("hub arris against Pappus: errors {:?}", errors(&hub_m, &hub_p, 80.0));

    // The premises, by each blade's boundary points at two chords.
    let flat = {
        // The hub's top at z = 0: its edges along z = 0, their range of ρ.
        let mut r = (f64::INFINITY, f64::NEG_INFINITY);
        for k in 0..profile.len() {
            let (p, q) = (profile[k], profile[(k + 1) % profile.len()]);
            if p[1] == 0.0 && q[1] == 0.0 {
                r = (r.0.min(p[0]).min(q[0]), r.1.max(p[0]).max(q[0]));
            }
        }
        r
    };
    let bottom = profile.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min);
    let rim = profile.iter().map(|p| p[0]).fold(0.0, f64::max);
    println!("hub top z 0 from rho {} to {}, bottom z {bottom}, rim rho {rim}", flat.0, flat.1);
    let mut d_max = 0.0_f64;
    let mut r_max = 0.0_f64;
    let blades: Vec<Body> = bodies[1..].to_vec();
    for chord in [0.05, 0.025] {
        let (mut zmin, mut rlo, mut rhi, mut d, mut inside_other) = (f64::INFINITY, f64::INFINITY, 0.0_f64, 0.0_f64, f64::INFINITY);
        let mut own = None;
        for (k, &body) in blades.iter().enumerate() {
            let mesh = tessellate(&model, body, chord, &Control::NONE)?;
            let mut worst = 0.0_f64;
            let mut least = f64::INFINITY;
            for p in mesh.positions() {
                zmin = zmin.min(p[2]);
                let rho = p[0].hypot(p[1]);
                r_max = r_max.max((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt());
                if p[2] < 1e-9 {
                    rlo = rlo.min(rho);
                    rhi = rhi.max(rho);
                }
                let phi = def.phi(*p)?;
                worst = worst.max(phi.abs());
                least = least.min(phi);
            }
            // The blade at the definition's own angle is the one its points lie on.
            if worst < 1e-3 {
                own = Some(k);
                d = d.max(worst);
            } else {
                inside_other = inside_other.min(least);
            }
            println!("chord {chord}: blade {k}: {} points, largest |phi| of the uncopied blade {worst:.6e}, least phi {least:.6e}", mesh.positions().len());
        }
        println!(
            "chord {chord}: blades' points below z 0: rho from {rlo:.6} to {rhi:.6}; lowest z {zmin:.6}; the blade on its definition {own:?}, its largest |phi| {d:.6e}; the least phi of the others' points {inside_other:.6e}"
        );
        println!(
            "chord {chord}: premises: foot within the flat top {}, above the bottom {}, within the rim {}, the blades apart {}",
            rlo > flat.0 && rhi < flat.1, zmin > bottom, rhi < rim, inside_other > 0.0
        );
        d_max = d_max.max(d);
    }

    // (b) by parts: each blade less the hub.
    let mut parts = hub_m;
    let mut blade_area = 0.0_f64;
    let mut feet = 0.0;
    for (k, &body) in blades.iter().enumerate() {
        let whole = arris_moments(&model, body)?;
        blade_area = blade_area.max(whole.area);
        let (less, _) = cut(&mut model, body, hub_body, &Control::NONE)?;
        let mut lm = arris_moments(&model, less)?;
        // F: the faces of the cut on z = 0, by the tessellation's triangles there, at two
        // chords.
        let mut f = [0.0; 2];
        for (i, chord) in [0.05, 0.025].into_iter().enumerate() {
            let mesh = tessellate(&model, less, chord, &Control::NONE)?;
            for t in mesh.triangles() {
                let [a, b, c] = t.map(|n| mesh.positions()[n as usize]);
                if [a, b, c].iter().all(|p| p[2].abs() < 1e-9) {
                    let e1 = [b[0] - a[0], b[1] - a[1]];
                    let e2 = [c[0] - a[0], c[1] - a[1]];
                    f[i] += 0.5 * (e1[0] * e2[1] - e1[1] * e2[0]).abs();
                }
            }
        }
        println!("blade {k}: whole volume {:.9}, less the hub {:.9}, its foot F {:.9} at chord 0.05 and {:.9} at 0.025", whole.volume, lm.volume, f[0], f[1]);
        feet += f[1];
        lm.area -= 2.0 * f[1];
        parts.add(1.0, &lm);
    }
    print_moments("M1 by parts", &parts);

    // (a) fused.
    let fused = match brep.fused() {
        Ok(f) => {
            let m = arris_moments(f.model(), f.bodies()[0])?;
            print_moments("M1 fused", &m);
            println!("M1 fused against by parts: errors {:?}", errors(&m, &parts, 80.0));
            Some(m)
        }
        Err(e) => {
            println!("M1 fused: refused, {e}");
            None
        }
    };
    let reference = fused.unwrap_or(parts);

    // The reference's error bounds: seven blades, each boundary within d.
    let n = blades.len() as f64;
    let dv = n * d_max * blade_area;
    let dm1 = n * d_max * blade_area * r_max;
    let dm2 = n * d_max * blade_area * r_max * r_max;
    let v = reference.volume;
    let c = reference.centroid();
    let cn = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    // c = M1/V: |Δc| ≤ (√3 ΔM1 + |c| ΔV) / (V − ΔV).
    let dc = (3f64.sqrt() * dm1 + cn * dv) / (v - dv);
    // I_c = tr-form of S − V c cᵀ: each entry of S moves by ≤ ΔM2, of V c cᵀ by
    // ≤ ΔV |c|² + 2 V |c| |Δc| + V |Δc|²; the tensor's entries by twice that, its Frobenius
    // norm by three times an entry's.
    let entry = dm2 + dv * cn * cn + 2.0 * v * cn * dc + v * dc * dc;
    let di = 3.0 * 2.0 * entry;
    let inorm = reference.inertia().iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
    let da = n * d_max * blade_area; // an area's change at most its perimeter's sweep: not bounded so
    println!(
        "reference error bounds: d {d_max:.6e}, blade area {blade_area:.6}, farthest point {r_max:.6}; volume {:.6e}, centroid {:.6e} of the size 80, inertia {:.6e}; area not bounded by d alone (d times area {:.6e})",
        dv / v, dc / 80.0, di / inorm, da / reference.area
    );
    println!("feet: {feet:.9} in all");

    // `corrected` against the reference.
    for h in [1.0, 0.5, 0.25, 0.125] {
        let sdf = evaluate(&g, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
        let (m, mesh_area, delta) = measured(&sdf, h)?;
        let e = errors(&m, &reference, 80.0);
        println!(
            "M1 at h {h}: corrected volume {:.6e}, centroid {:.6e}, inertia {:.6e}; area by mesh {:.6e}, by delta {:.6e}",
            e[0], e[1], e[2], (mesh_area - reference.area).abs() / reference.area, (delta - reference.area).abs() / reference.area
        );
    }
    Ok(())
}
