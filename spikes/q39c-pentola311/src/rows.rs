//! `xtask boundary s3`'s row of cubes, offset or closed in place of hollowed: the largest
//! rows of the operations the boundary's probe holds none of (`boundary.py`'s `SUITE`).
//! Whose operations make it is the variable Q39B's to say (`stampo::q39b`). One to a
//! process, timed and weighed by `timed.py`.

use std::time::Instant;

use stampo::{Settings, Unit, evaluate};
use stampo_param::primitives::cuboid;
use stampo_param::{Closing, Graph, LinearPattern, Node, Offset};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [op, size] = &args[..] else { return Err("rows OP SIZE".into()) };
    let mut g = Graph::new(Unit::Millimetre);
    let c = cuboid(&mut g, [2.0; 3])?;
    let row = LinearPattern::new(c, [3.0, 0.0, 0.0], size.parse::<f64>()?);
    let row = g.add(Node::LinearPattern(row))?;
    let top = g.add(match op.as_str() {
        "out" => Node::Offset(Offset::new(row, 0.3)),
        "in" => Node::Offset(Offset::new(row, -0.3)),
        "closing" => Node::Closing(Closing::new(row, 0.3)),
        _ => return Err(format!("no operation {op}").into()),
    })?;
    let start = Instant::now();
    let made = evaluate(&g, top, &Settings::new(0.25, Settings::DEFAULT_BAND)?)?;
    let spent = start.elapsed().as_secs_f64();
    println!("RESULT rows {op} {size}: {} leaves, {spent:.4} s", made.grid.topology().leaf_count());
    Ok(())
}
