//! Q22b: a solid's surface area from its SDF, compared against closed forms (TESTING.md T8)
//! and arris's B-rep area where a B-rep exists.
//!
//! Candidate means from the SDF:
//! - **deriv_two_half**: (V(+ε) − V(−ε)) / (2ε) at ε = h/2, V(±ε) the corrected volume of
//!   φ ∓ ε summed per voxel without cancelling interior volume.
//! - **deriv_two_one**: the same at ε = h.
//! - **deriv_out**: one-sided (V(+h/2) − V(0)) / (h/2).
//! - **deriv_in**: one-sided (V(0) − V(−h/2)) / (h/2).
//! - **qef_mesh**: triangle area sum of the Hermite-derived QEF Dual Contouring mesh
//!   (`stampino::dc_mesh`, ADR-0045).
//!
//! Plus **arris_brep** (`stampino-brep` + `Brep::fused` + `arris::ops::measure::mass_properties`)
//! on the solids `stampino-brep` builds, as a cross-check and B-rep reference.

use stampino::{Mesh, Sdf, Settings, Unit, dc_mesh, evaluate};
use stampino_brep::arris::math::Control;
use stampino_brep::arris::ops::measure::mass_properties as arris_mass_properties;
use stampino_brep::BrepError;
use stampino_param::primitives::{cuboid, sphere, torus};
use stampino_param::{Cylinder, Graph, Node, NodeId, Representation, Revolution, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

struct Solid {
    name: String,
    build: Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>,
    size: f64,
    area: f64,
    turned: Option<([f64; 3], f64)>,
    plate: Option<f64>,
}

fn solids() -> Vec<Solid> {
    let pi = std::f64::consts::PI;
    let mut out = Vec::new();
    // 1. Cylinder: r = 1, z in [0, 2].
    out.push(Solid {
        name: "cylinder".into(),
        build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)),
        size: 2.0,
        area: 2.0 * pi + 4.0 * pi,
        turned: None,
        plate: None,
    });
    // 2. Sphere: r = 1.
    out.push(Solid {
        name: "sphere".into(),
        build: Box::new(|g| Ok(sphere(g, 1.0)?)),
        size: 2.0,
        area: 4.0 * pi,
        turned: None,
        plate: None,
    });
    // 3. Torus: R = 1.5, a = 0.5.
    let (rr, a) = (1.5, 0.5);
    out.push(Solid {
        name: "torus".into(),
        build: Box::new(move |g| Ok(torus(g, rr, a)?)),
        size: 2.0 * (rr + a),
        area: 4.0 * pi * pi * rr * a,
        turned: None,
        plate: None,
    });
    // 4. Hollow cylinder: r in [0.5, 1], z in [0, 2].
    out.push(Solid {
        name: "hollow cylinder".into(),
        build: Box::new(|g| {
            Ok(g.add(Node::Revolution(Revolution::new(vec![
                [0.5, 0.0],
                [1.0, 0.0],
                [1.0, 2.0],
                [0.5, 2.0],
            ])))?)
        }),
        size: 2.0,
        area: 2.0 * pi * (1.0 - 0.25) + 2.0 * pi * 2.0 * (0.5 + 1.0),
        turned: None,
        plate: None,
    });
    // 5. Boss: box 6 x 6 x 2 (z in [-2, 0]) union cylinder r = 1.5 (z in [0, 3]).
    out.push(Solid {
        name: "boss".into(),
        build: Box::new(|g| {
            let b = cuboid(g, [6.0, 6.0, 2.0])?;
            let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
            let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
            Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
        }),
        size: 6.0,
        area: 120.0 + 9.0 * pi,
        turned: None,
        plate: None,
    });
    // 6. L: boxes 4 x 2 x 2 and 2 x 2 x 4 overlapping in a 2-cube.
    out.push(Solid {
        name: "L".into(),
        build: Box::new(|g| {
            let a = cuboid(g, [4.0, 2.0, 2.0])?;
            let a = g.add(Node::Transform(Transform::new(a).moved([2.0, 1.0, 1.0])))?;
            let b = cuboid(g, [2.0, 2.0, 4.0])?;
            let b = g.add(Node::Transform(Transform::new(b).moved([1.0, 1.0, 2.0])))?;
            Ok(g.add(Node::Union(Union::new(vec![a, b])))?)
        }),
        size: 4.0,
        area: 2.0 * 12.0 + 16.0 * 2.0,
        turned: None,
        plate: None,
    });
    // 7-8. Box 1 x 0.8 x 0.6, axis-aligned and turned.
    let area = 2.0 * (0.8 + 0.6 * 0.8 + 0.6);
    for turned in [None, Some(([1.0, 2.0, 3.0], 0.7))] {
        out.push(Solid {
            name: if turned.is_some() { "box turned".into() } else { "box".into() },
            build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
            size: 1.0,
            area,
            turned,
            plate: None,
        });
    }
    // Plates: 1 x 1 x t, t = k / 50.
    for k in [0.5, 1.0, 2.0, 4.0, 8.0] {
        let t = k / 50.0;
        let area = 2.0 * (1.0 + 2.0 * t);
        for turned in [None, Some(([1.0, 2.0, 3.0], 0.7))] {
            out.push(Solid {
                name: format!("plate {k} voxels{}", if turned.is_some() { " turned" } else { "" }),
                build: Box::new(move |g| Ok(cuboid(g, [1.0, 1.0, t])?)),
                size: 1.0,
                area,
                turned,
                plate: Some(t),
            });
        }
    }
    out
}

fn share(phi: f64, h: f64) -> f64 {
    (0.5 - phi / h).clamp(0.0, 1.0)
}

/// Difference `(V(hi) - V(lo)) / (hi - lo)` summed per voxel/tile from `sdf`.
fn volume_deriv(sdf: &Sdf, h: f64, lo: f64, hi: f64) -> Result<f64, BoxError> {
    let field = sdf.grid.field();
    let t = sdf.grid.topology();
    let mut sum = 0.0;
    for n in t.leaf_numbers() {
        for value in field.leaf(t, n)? {
            let phi = f64::from(*value);
            let dw = share(phi - hi, h) - share(phi - lo, h);
            if dw != 0.0 {
                sum += dw;
            }
        }
    }
    for n in t.tile_numbers() {
        let (level, _) = t.tile(n)?;
        let phi = f64::from(field.tile(t, n)?);
        let dw = share(phi - hi, h) - share(phi - lo, h);
        if dw != 0.0 {
            let e = f64::from(level.edge());
            sum += dw * e * e * e;
        }
    }
    Ok(sum * (h * h * h) / (hi - lo))
}

fn mesh_area(mesh: &Mesh) -> f64 {
    let mut area = 0.0;
    for tri in &mesh.triangles {
        let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    }
    area
}

fn arris_brep_area(g: &Graph, root: NodeId) -> Result<Option<f64>, BoxError> {
    let Representation::Brep(shape) = g.representation(root)? else {
        return Ok(None);
    };
    let brep = match stampino_brep::brep(&shape) {
        Ok(b) => b,
        Err(BrepError::Unsupported { .. }) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let fused = brep.fused()?;
    let mut area = 0.0;
    for &body in fused.bodies() {
        let p = arris_mass_properties(fused.model(), body, &Control::NONE)?;
        area += p.area;
    }
    Ok(Some(area))
}

const MEANS: [&str; 5] = [
    "deriv_two_half",
    "deriv_two_one",
    "deriv_out",
    "deriv_in",
    "qef_mesh",
];
const SIZES: [f64; 4] = [12.5, 25.0, 50.0, 100.0];
const TOLERANCE: f64 = 0.01;

fn run_one(s: &Solid, n: f64, frac: [f64; 3]) -> Result<[f64; 5], BoxError> {
    let h = s.size / n;
    let m = frac.map(|f| f * h);
    let mut g = Graph::new(Unit::Millimetre);
    let mut root = (s.build)(&mut g)?;
    if let Some((axis, angle)) = s.turned {
        root = g.add(Node::Transform(Transform::new(root).turned(axis, angle)))?;
    }
    if m != [0.0; 3] {
        root = g.add(Node::Transform(Transform::new(root).moved(m)))?;
    }
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?
        .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    let sdf = evaluate(&g, root, &settings)?;
    let hermite = sdf.hermite.as_ref().ok_or("missing hermite")?;
    let a_two_half = volume_deriv(&sdf, h, -0.5 * h, 0.5 * h)?;
    let a_two_one = volume_deriv(&sdf, h, -h, h)?;
    let a_out = volume_deriv(&sdf, h, 0.0, 0.5 * h)?;
    let a_in = volume_deriv(&sdf, h, -0.5 * h, 0.0)?;
    let a_qef = mesh_area(&dc_mesh(hermite, h)?);
    let areas = [a_two_half, a_two_one, a_out, a_in, a_qef];
    Ok(areas.map(|got| (got - s.area).abs() / s.area))
}

fn time_cmd(solid_name: &str, method: &str) -> Result<(), BoxError> {
    let (g, root, h) = match solid_name {
        "m1" => {
            let path = format!(
                "{}/../../crates/stampino/tests/golden/m1_radial_impeller.json",
                env!("CARGO_MANIFEST_DIR")
            );
            let (g, root) = stampino_param::read(&std::fs::read(path)?)?;
            (g, root, 1.0)
        }
        "boss" => {
            let s = solids().into_iter().find(|s| s.name == "boss").ok_or("no boss")?;
            let mut g = Graph::new(Unit::Millimetre);
            let root = (s.build)(&mut g)?;
            (g, root, s.size / 50.0)
        }
        other => return Err(format!("unknown solid: {other}").into()),
    };
    match method {
        "eval" => {
            let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
            let sdf = evaluate(&g, root, &settings)?;
            println!(
                "time {solid_name} eval h={h}: leaves {}",
                sdf.grid.topology().leaf_count()
            );
        }
        "deriv_two_half" => {
            let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
            let sdf = evaluate(&g, root, &settings)?;
            let area = volume_deriv(&sdf, h, -0.5 * h, 0.5 * h)?;
            println!("time {solid_name} deriv_two_half h={h}: area {area:.6}");
        }
        "qef_mesh" => {
            let settings = Settings::new(h, Settings::DEFAULT_BAND)?
                .with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
            let sdf = evaluate(&g, root, &settings)?;
            let hermite = sdf.hermite.as_ref().ok_or("missing hermite")?;
            let mesh = dc_mesh(hermite, h)?;
            let area = mesh_area(&mesh);
            println!(
                "time {solid_name} qef_mesh h={h}: area {area:.6}, triangles {}",
                mesh.triangles.len()
            );
        }
        "arris_brep" => {
            let area = arris_brep_area(&g, root)?;
            println!("time {solid_name} arris_brep: area {area:?}");
        }
        other => return Err(format!("unknown method: {other}").into()),
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("time") {
        let solid = args.get(2).ok_or("time <boss|m1> <eval|deriv_two_half|qef_mesh|arris_brep>")?;
        let method = args.get(3).ok_or("time <boss|m1> <eval|deriv_two_half|qef_mesh|arris_brep>")?;
        return time_cmd(solid, method);
    }

    println!("## arris_brep cross-check");
    for s in solids() {
        let mut g = Graph::new(Unit::Millimetre);
        let mut root = (s.build)(&mut g)?;
        if let Some((axis, angle)) = s.turned {
            root = g.add(Node::Transform(Transform::new(root).turned(axis, angle)))?;
        }
        match arris_brep_area(&g, root)? {
            Some(area) => {
                let err = (area - s.area).abs() / s.area;
                println!("{} arris_brep: got {:.6}, want {:.6}, rel_err {:.6e}", s.name, area, s.area, err);
            }
            None => println!("{} arris_brep: unsupported", s.name),
        }
    }

    println!("## SDF area sweep");
    let placements = [[0.0; 3], [0.5; 3], [0.0371, 0.0529, 0.0613]];
    let mut plates: Vec<(f64, String, [f64; 5])> = Vec::new();
    let mut non_plate_worst_50 = [0.0_f64; 5];

    for s in solids() {
        let mut worst = [[0.0_f64; 5]; 4];
        for (si, &n) in SIZES.iter().enumerate() {
            for frac in placements {
                let e = run_one(&s, n, frac)?;
                for k in 0..5 {
                    worst[si][k] = worst[si][k].max(e[k]);
                }
                if let Some(t) = s.plate {
                    plates.push((
                        (t * n / s.size * 1e4).round() / 1e4,
                        format!("{} at 1/{n}", s.name),
                        e,
                    ));
                }
            }
        }
        for (si, &n) in SIZES.iter().enumerate() {
            let line: Vec<String> = (0..5)
                .map(|k| format!("{} {:.6e}", MEANS[k], worst[si][k]))
                .collect();
            println!("{} 1/{n}: {}", s.name, line.join(", "));
        }
        for (k, mean) in MEANS.iter().enumerate() {
            let pts: Vec<(f64, f64)> = SIZES
                .iter()
                .enumerate()
                .filter(|(si, _)| worst[*si][k] > 0.0)
                .map(|(si, &n)| ((s.size / n).ln(), worst[si][k].ln()))
                .collect();
            let order = if pts.len() >= 2 {
                let mx = pts.iter().map(|p| p.0).sum::<f64>() / pts.len() as f64;
                let my = pts.iter().map(|p| p.1).sum::<f64>() / pts.len() as f64;
                let num: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
                let den: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
                num / den
            } else {
                f64::NAN
            };
            println!(
                "{} at 1/50 {mean}: {:.6e}, {} the bound {}, order {:.3}",
                s.name,
                worst[2][k],
                if worst[2][k] <= TOLERANCE { "within" } else { "past" },
                TOLERANCE,
                order
            );
            if s.plate.is_none() {
                non_plate_worst_50[k] = non_plate_worst_50[k].max(worst[2][k]);
            }
        }
    }

    println!("## non-plate summary at 1/50");
    for (k, mean) in MEANS.iter().enumerate() {
        println!(
            "summary 1/50 {mean}: max_err {:.6e}, {} the bound {}",
            non_plate_worst_50[k],
            if non_plate_worst_50[k] <= TOLERANCE { "within" } else { "past" },
            TOLERANCE
        );
    }

    plates.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("## plates by t/h");
    for (k, mean) in MEANS.iter().enumerate() {
        let mut ratios: Vec<f64> = plates.iter().map(|p| p.0).collect();
        ratios.dedup();
        let worst: Vec<(f64, f64)> = ratios
            .iter()
            .map(|&r| {
                (
                    r,
                    plates
                        .iter()
                        .filter(|p| p.0 == r)
                        .map(|p| p.2[k])
                        .fold(0.0, f64::max),
                )
            })
            .collect();
        let mut need = None;
        for &(r, e) in worst.iter().rev() {
            if e > TOLERANCE {
                break;
            }
            need = Some(r);
        }
        let line: Vec<String> = worst.iter().map(|(r, e)| format!("{r} {e:.4e}")).collect();
        let verdict = need.map_or_else(
            || "past it at every t/h".to_string(),
            |r| format!("within it from t/h {r}"),
        );
        println!(
            "plates all {mean} by t/h: {}; the bound {}, {verdict}",
            line.join(", "),
            TOLERANCE
        );
    }
    Ok(())
}
