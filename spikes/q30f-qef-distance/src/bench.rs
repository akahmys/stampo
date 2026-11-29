//! Timing breakdown for M3 (h = 0.5) and M1 (h = 1.0), run under `scripts/audit/timed.py`.

mod qef;

use std::time::Instant;

use qef::{QefMode, dc_mesh};
use stampino::mesh::surface_nets;
use stampino::q30f::offset_with_mesh;
use stampino::{Settings, evaluate};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    let fixture = args.get(1).map(String::as_str).ok_or("bench <m3|m1> <sn|qef_clamped|qef_relaxed>")?;
    let mode = args.get(2).map(String::as_str).ok_or("bench <m3|m1> <sn|qef_clamped|qef_relaxed>")?;

    let (json_file, h) = match fixture {
        "m3" => ("m3_bracket.json", 0.5),
        "m1" => ("m1_radial_impeller.json", 1.0),
        _ => return Err("unknown fixture".into()),
    };
    let path = format!("{}/../../crates/stampino/tests/golden/{json_file}", env!("CARGO_MANIFEST_DIR"));
    let (graph, root) = stampino_param::read(&std::fs::read(path)?)?;

    let t0 = Instant::now();
    let base_settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    let sdf_only = evaluate(&graph, root, &base_settings)?;
    let t_eval = t0.elapsed().as_secs_f64();

    let max_reg = Settings::DEFAULT_MAX_REGIONS;
    match mode {
        "sn" => {
            let t1 = Instant::now();
            let mesh = surface_nets(&sdf_only)?;
            let t_mesh = t1.elapsed().as_secs_f64();
            let t2 = Instant::now();
            let out = offset_with_mesh(&sdf_only, mesh, -0.5, max_reg)?;
            let t_off = t2.elapsed().as_secs_f64();
            println!(
                "{fixture} h={h} sn: eval={t_eval:.4}s mesh={t_mesh:.4}s offset={t_off:.4}s mesh+offset={:.4}s leaves={}",
                t_mesh + t_off,
                out.grid.topology().leaf_count()
            );
        }
        "qef_clamped" | "qef_relaxed" => {
            let qmode = if mode == "qef_clamped" { QefMode::Clamped } else { QefMode::Relaxed };
            let t1 = Instant::now();
            let sdf_h = evaluate(
                &graph,
                root,
                &base_settings.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?,
            )?;
            let t_eval_h = t1.elapsed().as_secs_f64();
            let t2 = Instant::now();
            let mesh = dc_mesh(sdf_h.hermite.as_ref().ok_or("no hermite")?, h, qmode)?;
            let t_qef = t2.elapsed().as_secs_f64();
            let t3 = Instant::now();
            let out = offset_with_mesh(&sdf_h, mesh, -0.5, max_reg)?;
            let t_off = t3.elapsed().as_secs_f64();
            println!(
                "{fixture} h={h} {mode}: eval={t_eval:.4}s eval+hermite={t_eval_h:.4}s qef={t_qef:.4}s offset={t_off:.4}s qef+offset={:.4}s leaves={}",
                t_qef + t_off,
                out.grid.topology().leaf_count()
            );
        }
        _ => return Err("unknown mode".into()),
    }
    Ok(())
}
