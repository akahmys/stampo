//! Q25: a shell's outer normal for an operand found numerically, against its operand's own.
//!
//! For each fixture, every crossing of the shell's Hermite data whose fraction equals,
//! within 1e-14, its operand's crossing on the same edge alone is an outer crossing judged;
//! its normal's angle to the operand's is measured. Every crossing's fraction and normal
//! bits are folded into a digest, so that runs built otherwise can be set side by side.
//! Built with `instrumented`, against the patched copy, it also counts the crossings whose
//! central differences straddled a shell's mesh distance.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use brodo::hermite::Hermite;
use brodo::tree::Axis;
use stampino::{Settings, Unit, evaluate};
use stampino_param::{
    Curve, Cylinder, Extrusion, Graph, Law, MeridionalMap, Node, NodeId, OnMap, Profile, Ruled,
    Scroll, Shell, Thickening, Tpms, TpmsKind, Transform, Value,
};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type Crossings = BTreeMap<([i32; 3], usize), (f32, [f32; 3])>;

const LENGTH: f64 = 1.386_294_361_119_890_6;

fn blade(graph: &mut Graph, thickness: f64) -> Result<NodeId, BoxError> {
    let line = graph.add(Node::Curve(Curve::polyline(vec![[0.0, 0.0], [LENGTH, 0.3 * LENGTH]])))?;
    let mut paths = Vec::new();
    for z in [0.0, 3.0] {
        let disc = graph.add(Node::Curve(Curve::polyline(vec![[1.5, z], [6.0, z]])))?;
        let map = graph.add(Node::MeridionalMap(MeridionalMap::new(disc)))?;
        paths.push(graph.add(Node::OnMap(OnMap::new(map, line)))?);
    }
    let surface = graph.add(Node::Ruled(Ruled::new(paths[0], paths[1])))?;
    let law = graph.add(Node::Law(Law::constant(thickness)))?;
    Ok(graph.add(Node::Thickening(Thickening::new(surface, law, 1.5)))?)
}

/// `hermite.rs`'s scroll: a circle swept 1.5π about z, ρ from 10 to 12.5, scaled 1 to 2.5.
fn scroll(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let circle = graph.add(Node::Curve(Curve::circle([0.0, 0.0], 1.0)))?;
    let rho = graph.add(Node::Law(Law::linear(10.0, 12.5)))?;
    let scale = graph.add(Node::Law(Law::linear(1.0, 2.5)))?;
    Ok(graph.add(Node::Scroll(Scroll::new(
        Profile::Curve(circle),
        [rho, scale],
        0.0,
        [Value::Number(0.0), Value::Number(1.5 * PI)],
        1.5,
    )))?)
}

fn sheet(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let square = vec![[-5.0, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    let cube = graph.add(Node::Extrusion(Extrusion::new(square, -2.0, 5.0)))?;
    Ok(graph.add(Node::Tpms(Tpms::new(TpmsKind::Gyroid, cube, 4.0, 1.0)))?)
}

/// `hermite_shell.rs`'s cylinder: radius 5, 8 high, moved off the lattice.
fn cylinder(graph: &mut Graph) -> Result<NodeId, BoxError> {
    let c = graph.add(Node::Cylinder(Cylinder::new(5.0, 0.0, 8.0)))?;
    Ok(graph.add(Node::Transform(Transform::new(c).moved([0.03, 0.07, 0.11])))?)
}

fn crossings(set: &Hermite) -> Result<Crossings, BoxError> {
    let t = set.topology();
    let mut out = BTreeMap::new();
    for n in t.leaf_numbers() {
        for (axis, a) in Axis::ALL.into_iter().enumerate() {
            for (i, v) in t.leaf_voxels(n)?.enumerate() {
                if let Some(c) = set.crossings().get(n, a, i) {
                    out.insert((v, axis), (c.fraction, c.normal));
                }
            }
        }
    }
    Ok(out)
}

fn hermite(graph: &Graph, root: NodeId, h: f64) -> Result<Crossings, BoxError> {
    let settings = Settings::new(h, 3)?.with_hermite(Settings::DEFAULT_HERMITE_STEPS)?;
    crossings(&evaluate(graph, root, &settings)?.hermite.ok_or("no Hermite data")?)
}

fn angle(a: [f32; 3], b: [f32; 3]) -> f64 {
    let (a, b) = (a.map(f64::from), b.map(f64::from));
    let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    cross.iter().map(|c| c * c).sum::<f64>().sqrt().atan2(dot)
}

/// FNV-1a over every crossing's edge, fraction and normal bits, in the edges' order.
fn digest(c: &Crossings) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |word: u32| {
        for byte in word.to_le_bytes() {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for (&(v, axis), &(f, n)) in c {
        v.iter().for_each(|x| eat(x.cast_unsigned()));
        eat(axis as u32);
        eat(f.to_bits());
        n.iter().for_each(|x| eat(x.to_bits()));
    }
    hash
}

#[cfg(feature = "instrumented")]
fn straddles() -> Vec<[f64; 3]> {
    stampino::q25_straddles()
}

#[cfg(not(feature = "instrumented"))]
fn straddles() -> Vec<[f64; 3]> {
    Vec::new()
}

#[cfg(feature = "instrumented")]
fn second() -> Vec<[f64; 3]> {
    stampino::q25_second()
}

#[cfg(not(feature = "instrumented"))]
fn second() -> Vec<[f64; 3]> {
    Vec::new()
}

#[cfg(feature = "instrumented")]
fn inner() -> Vec<[f64; 3]> {
    stampino::q25_inner()
}

#[cfg(not(feature = "instrumented"))]
fn inner() -> Vec<[f64; 3]> {
    Vec::new()
}

fn measure(name: &str, graph: &Graph, operand: NodeId, root: NodeId, h: f64) -> Result<(), BoxError> {
    let started = std::time::Instant::now();
    let alone = hermite(graph, operand, h)?;
    let (_, _, _) = (straddles(), inner(), second());
    let node = hermite(graph, root, h)?;
    let (straddled, inners, seconds) = (straddles(), inner(), second());
    let (mut judged, mut past_bound, mut past_tenth, mut worst) = (0, 0, 0, 0.0_f64);
    let (mut off_straddled, mut on_straddled, mut off_inner, mut on_inner) = (0, 0, 0, 0);
    let (mut off_second, mut off_neither) = (0, 0);
    let mut rest = Crossings::new();
    for (&(v, axis), &(f, n)) in &node {
        let judge = alone.get(&(v, axis)).filter(|(af, _)| (f64::from(*af) - f64::from(f)).abs() <= 1e-14);
        let Some(&(_, an)) = judge else {
            rest.insert((v, axis), (f, n));
            continue;
        };
        judged += 1;
        let off = angle(n, an);
        worst = worst.max(off);
        let mut p = v.map(|c| f64::from(c) * h);
        p[axis] += f64::from(f) * h;
        let near = |q: &[f64; 3]| q.iter().zip(p).all(|(a, b)| (a - b).abs() < 1e-6);
        let (straddle, by_inner) = (straddled.iter().any(near), inners.iter().any(near));
        if off > 5e-10 {
            past_bound += 1;
            off_straddled += usize::from(straddle);
            off_inner += usize::from(by_inner);
            let by_second = seconds.iter().any(near);
            off_second += usize::from(by_second);
            off_neither += usize::from(!straddle && !by_inner && !by_second);
        } else {
            on_straddled += usize::from(straddle);
            on_inner += usize::from(by_inner);
        }
        past_tenth += usize::from(off > 0.1);
    }
    println!(
        "{name}: {} crossings, digest {:016x}, the rest's {:016x}; {judged} outer judged, {past_bound} past 5e-10 rad \
         ({off_straddled} of them straddling, {off_inner} decided by the inner surface, {off_second} by the second step, {off_neither} by none of these), {past_tenth} past 0.1 rad, worst {worst:e} rad; \
         {on_straddled} within 5e-10 straddling, {on_inner} decided by the inner surface; {:.2} s",
        node.len(),
        digest(&node),
        digest(&rest),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

fn main() -> Result<(), BoxError> {
    println!(
        "Q25, {} build, Q25_TERMS {:?}",
        if cfg!(feature = "instrumented") { "the patched copy's" } else { "HEAD's" },
        std::env::var("Q25_TERMS").unwrap_or_default()
    );
    let small = std::env::args().any(|a| a == "--small");
    let mut graph = Graph::new(Unit::Millimetre);
    let thin = blade(&mut graph, 0.6)?;
    let thin_shell = graph.add(Node::Shell(Shell::new(thin, 0.2)))?;
    measure("(b) blade 0.6 hollowed to 0.2, h 0.5", &graph, thin, thin_shell, 0.5)?;
    if small {
        return Ok(());
    }
    measure("(a) blade 0.6 hollowed to 0.2, h 0.25", &graph, thin, thin_shell, 0.25)?;
    let thick = blade(&mut graph, 1.6)?;
    let thick_shell = graph.add(Node::Shell(Shell::new(thick, 0.5)))?;
    measure("(c) blade 1.6 hollowed to 0.5, h 0.5", &graph, thick, thick_shell, 0.5)?;
    let s = scroll(&mut graph)?;
    let s_shell = graph.add(Node::Shell(Shell::new(s, 0.3)))?;
    measure("(d) scroll hollowed to 0.3, h 0.5", &graph, s, s_shell, 0.5)?;
    let m = sheet(&mut graph)?;
    let m_shell = graph.add(Node::Shell(Shell::new(m, 0.2)))?;
    measure("(e) sheet hollowed to 0.2, h 0.25", &graph, m, m_shell, 0.25)?;
    let hollow = graph.add(Node::Cylinder(Cylinder::new(4.5, -1.0, 4.5)))?;
    let hollowed = graph.add(Node::Shell(Shell::new(hollow, 0.5)))?;
    let through = graph.add(Node::Union(stampino_param::Union::new(vec![hollowed, thick])))?;
    measure("(g) blade 1.6 through a cylinder hollowed to 0.5, h 0.5", &graph, thick, through, 0.5)?;
    let c = cylinder(&mut graph)?;
    let c_shell = graph.add(Node::Shell(Shell::new(c, 1.0)))?;
    measure("(f) cylinder hollowed to 1, h 0.25", &graph, c, c_shell, 0.25)?;
    Ok(())
}
