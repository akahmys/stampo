//! What each operation costs: whole routes through the graph, a row of many cubes stage by
//! stage, and Dual Contouring alone. Timed and weighed by `timed.py`, one to a process.

use std::time::Instant;

use stampo::q39b::{self, ALL, DC, pentola};
use stampo::{Sdf, Settings, Unit, evaluate};
use stampo_param::primitives::cuboid;
use stampo_param::{Closing, Graph, LinearPattern, Node, Offset, Opening, Shell, read};

use pentola::contour::{Options as Contour, dual_contour, dual_contour_with};
use pentola::offset::Options;

use crate::{BoxError, placed, set_of, settings};

fn flags(mode: &str) -> Result<u32, BoxError> {
    Ok(match mode {
        "stampo" => 0,
        "contour" => DC,
        "pentola" => ALL,
        _ => return Err(format!("no mode {mode}").into()),
    })
}

/// A box of `size` voxels, offset, hollowed, opened or closed through the graph.
pub fn route(op: &str, size: f64, mode: &str) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let b = cuboid(&mut g, [size; 3])?;
    let b = placed(&mut g, b, None, [0.137, 0.271, 0.311])?;
    let top = g.add(match op {
        "out" => Node::Offset(Offset::new(b, 4.3)),
        "in" => Node::Offset(Offset::new(b, -2.7)),
        "quarter" => Node::Offset(Offset::new(b, -0.25 * size)),
        "shell" => Node::Shell(Shell::new(b, 2.3)),
        "opening" => Node::Opening(Opening::new(b, 3.0)),
        "closing" => Node::Closing(Closing::new(b, 3.0)),
        _ => return Err(format!("no operation {op}").into()),
    })?;
    q39b::set(flags(mode)?);
    let start = Instant::now();
    let made = evaluate(&g, top, &Settings::new(1.0, Settings::DEFAULT_BAND)?)?;
    let spent = start.elapsed().as_secs_f64();
    println!(
        "route {op} {size} {mode}: {} leaves, {spent:.4} s",
        made.grid.topology().leaf_count()
    );
    Ok(())
}

/// `xtask boundary s3`'s row of `size` cubes hollowed by pentola's pieces, each given up once
/// used, stopped after `stage`: the process's memory is that stage's peak.
pub fn row(size: f64, stage: &str) -> Result<(), BoxError> {
    let mut g = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g, [2.0; 3])?;
    let row = g.add(Node::LinearPattern(LinearPattern::new(c, [3.0, 0.0, 0.0], size)))?;
    let start = Instant::now();
    let told = |n: usize| {
        println!("row {size} to its {stage}: {n}, {:.4} s", start.elapsed().as_secs_f64());
        Ok(())
    };
    let Sdf { grid, meta, hermite } = evaluate(&g, row, &settings(0.25)?)?;
    if stage == "operand" {
        return told(grid.topology().leaf_count());
    }
    let mesh = dual_contour_with(
        hermite.as_ref().ok_or("no Hermite data")?,
        &meta,
        &Contour::new().with_repair(false),
    )?;
    drop(hermite);
    if stage == "mesh" {
        return told(mesh.triangles.len());
    }
    let near = pentola::nearest::Nearest::new(&mesh)?;
    let triangles = mesh.triangles.len();
    drop(mesh);
    if stage == "search" {
        return told(triangles);
    }
    let sdf = pentola::sdf::Sdf::from_parts(grid, meta)?;
    let made = pentola::offset::shell_from(sdf, &near, 0.5, &Options::new())?;
    told(made.grid().topology().leaf_count())
}

/// Dual Contouring of a part `n` times over: its area, or its repaired mesh.
pub fn mesh(what: &str, mode: &str, path: &str, h: f64, n: u32) -> Result<(), BoxError> {
    let (g, root) = read(&std::fs::read(path)?)?;
    let sdf = evaluate(&g, root, &settings(h)?)?;
    let theirs = mode == "pentola";
    let start = Instant::now();
    let mut seen = 0.0;
    for _ in 0..n {
        seen += match (what, theirs) {
            ("area", false) => stampo::surface_area(&sdf)?,
            ("area", true) => {
                q39b::set(DC);
                let area = stampo::surface_area(&sdf)?;
                q39b::set(0);
                area
            }
            ("repaired", false) => stampo::dual_contouring(&sdf)?.triangles.len() as f64,
            _ => dual_contour(set_of(&sdf)?, &sdf.meta)?.triangles.len() as f64,
        };
    }
    let spent = start.elapsed().as_secs_f64() * 1e3 / f64::from(n);
    println!("mesh {what} {mode}: {:.3} each, {spent:.3} ms a run", seen / f64::from(n));
    Ok(())
}
