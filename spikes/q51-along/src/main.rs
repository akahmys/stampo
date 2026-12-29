//! Q51's measurements (REPORT.md): one part to a run, named by the first argument.

mod points;
mod reference;
mod shapes;
mod solids;

pub type Fails = Box<dyn std::error::Error + Send + Sync>;

fn main() -> Result<(), Fails> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["known"] => points::known(),
        ["refused"] => { for k in shapes::SINGLES { let s = shapes::made(k, true, 3, 1.0, 0); println!("{k}: {}", match &s { Err(e) => format!("not made: {e}"), Ok(s) => match s.a.path() { Err(e) => format!("no path: {e}"), Ok(p) => match p.cells() { Err(e) => format!("no cells: {e}"), Ok(c) => format!("{} cells", c.len()) } } }); } Ok(()) }
        ["heaviest", seeds, each] => points::heaviest(seeds.parse()?, each.parse()?),
        ["solids", ref names @ ..] => solids::solids(names),
        ["apart", ref names @ ..] => solids::apart(names),
        ["breps", ref names @ ..] => solids::breps(names),
        ["time", way, runs, name] => solids::time(way, runs.parse()?, name),
        ["ends"] => points::ends(),
        ["smooth"] => points::smooth(),
        ["many", way, count, asked] => points::many(way, count.parse()?, asked.parse()?),
        ["inverse"] => points::inverse(),
        ["bounds", seeds] => points::bounds(seeds.parse()?),
        ["every", seeds, each] => points::every(seeds.parse()?, each.parse()?, false),
        ["parts", seeds, each] => points::every(seeds.parse()?, each.parse()?, true),
        _ => Err("no such part".into()),
    }
}
