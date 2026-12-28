//! The exact distance to a NURBS curve, set against each mode's (REPORT.md).
//!
//!     r7-nearest dump ... | r7-nearest reference <halvings> [<modes>]
//!
//! Every number is read by its bits and carried as an integer: no rounding until the end. On a
//! span, S = |A - w p|^2 and W = w^2 are polynomials; the squared distance S/W is least at an
//! end, or where N = S'w - 2Sw' is zero. N's zeros in (0, 1) are each put alone in an interval
//! by Descartes' rule on its coefficients halved in 700 bits, down to 2^-60 of the span where
//! two stay together, then halved to 2^-48; S/W is taken there exactly. Nothing is shared with
//! the code measured, whose slope is written another way, in f64.

use std::collections::VecDeque;
use std::io::BufRead;
use std::sync::Mutex;

use num_bigint::BigInt;
use num_integer::Integer;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

use crate::Fails;

type Exact = BigRational;

struct Asked { kind: String, p: Vec<f64>, found: Vec<f64> }
struct Job { name: String, dim: usize, degree: usize, knots: Vec<f64>, points: Vec<f64>, weights: Vec<f64>, asks: Vec<Asked> }
/// A point's kind, its exact distance, each mode's error, and the places held together.
type Answer = (String, f64, Vec<Option<f64>>, usize);
/// A span's homogeneous control points and its control points' box.
type Span = (Vec<Vec<Exact>>, Vec<(f64, f64)>);

fn floats(text: &str) -> Result<Vec<f64>, Fails> {
    text.split_whitespace().map(|x| Ok(f64::from_bits(u64::from_str_radix(x, 16)?))).collect()
}

fn exact(x: f64) -> Result<Exact, Fails> { Exact::from_float(x).ok_or_else(|| "a number not finite".into()) }

fn float(x: &Exact) -> f64 { x.to_f64().unwrap_or(f64::NAN) }

fn comb(n: usize, k: usize) -> BigInt {
    (0..k).fold(BigInt::one(), |c, i| c * BigInt::from(n - i) / BigInt::from(i + 1))
}

fn bezier(knots: &[Exact], rows: &[Vec<Exact>], degree: usize, k: usize) -> Vec<Vec<Exact>> {
    let mut out = Vec::new();
    for last in 0..=degree {
        let mut d = rows[k - degree..=k].to_vec();
        for r in 1..=degree {
            let u = if r <= last { &knots[k + 1] } else { &knots[k] };
            for j in (r..=degree).rev() {
                let (lo, hi) = (&knots[j + k - degree], &knots[j + 1 + k - r]);
                let t = (u - lo) / (hi - lo);
                let s = Exact::one() - &t;
                d[j] = d[j - 1].iter().zip(&d[j]).map(|(x, y)| &s * x + &t * y).collect();
            }
        }
        out.push(d.swap_remove(degree));
    }
    out
}

/// The product of two polynomials whose Bernstein coefficients carry their binomials.
fn times(a: &[BigInt], b: &[BigInt]) -> Vec<BigInt> {
    let mut out = vec![BigInt::zero(); a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() { for (j, y) in b.iter().enumerate() { out[i + j] += x * y; } }
    out
}

/// The derivative, its coefficients carrying their binomials: (k+1) a_{k+1} - (p-k) a_k.
fn rate(a: &[BigInt]) -> Vec<BigInt> {
    let p = a.len() - 1;
    (0..p).map(|k| &a[k + 1] * BigInt::from(k + 1) - &a[k] * BigInt::from(p - k)).collect()
}

/// 2^(bits n) times the polynomial at num / 2^bits.
fn value(scaled: &[BigInt], num: &BigInt, bits: usize) -> BigInt {
    let other = (BigInt::one() << bits) - num;
    let mut lo = vec![BigInt::one()];
    for k in 1..scaled.len() { lo.push(&lo[k - 1] * num); }
    let (mut total, mut hi) = (BigInt::zero(), BigInt::one());
    for (x, l) in scaled.iter().zip(&lo).rev() { total += x * l * &hi; hi *= &other; }
    total
}

/// The two halves' coefficients, both times 2^n.
fn halved(c: &[BigInt]) -> [Vec<BigInt>; 2] {
    let n = c.len() - 1;
    let (mut first, mut second, mut row) = (Vec::new(), Vec::new(), c.to_vec());
    for r in 0..=n {
        first.push(&row[0] << (n - r));
        second.push(&row[row.len() - 1] << (n - r));
        row = row.windows(2).map(|w| &w[0] + &w[1]).collect();
    }
    second.reverse();
    [first, second]
}

/// To `bits` bits of its greatest, so that halving does not lengthen them for ever.
fn cropped(c: &[BigInt], bits: u64) -> Vec<BigInt> {
    let cut = c.iter().map(BigInt::bits).max().unwrap_or(0).saturating_sub(bits);
    c.iter().map(|x| x >> cut).collect()
}

fn changes(c: &[BigInt]) -> usize {
    let signs: Vec<bool> = c.iter().filter(|x| !x.is_zero()).map(BigInt::is_positive).collect();
    signs.windows(2).filter(|w| w[0] != w[1]).count()
}

/// The middles, num / 2^bits, of intervals holding each zero, and how many held two.
fn places(scaled: &[BigInt], narrow: usize) -> (Vec<(BigInt, usize)>, usize) {
    if scaled.iter().all(Zero::is_zero) { return (vec![(BigInt::one(), 1)], 0); }
    let n = scaled.len() - 1;
    let binomials: Vec<BigInt> = (0..=n).map(|k| comb(n, k)).collect();
    let all = binomials.iter().fold(BigInt::one(), |m, b| m.lcm(b));
    let plain: Vec<BigInt> = scaled.iter().zip(&binomials).map(|(x, b)| x * (&all / b)).collect();
    // The halvings take the coefficients to 320 bits: where a zero is put changes the distance
    // by its square, and the distance is taken exactly where it is put.
    let short = cropped(scaled, 320);
    let (mut stack, mut out, mut together) = (vec![(cropped(&plain, 700), BigInt::zero(), 0)], Vec::new(), 0);
    while let Some((c, at, bits)) = stack.pop() {
        match changes(&c) {
            0 => {}
            1 => {
                // Falling to it from above, it is a greatest distance.
                if !c.iter().rev().find(|x| !x.is_zero()).is_some_and(BigInt::is_positive) { continue; }
                let (mut lo, mut b) = (at, bits);
                while b < narrow + bits {
                    b += 1;
                    lo <<= 1;
                    let mid: BigInt = &lo + 1;
                    if value(&short, &mid, b).is_negative() { lo = mid; }
                }
                out.push(((lo << 1) + 1, b + 1));
            }
            _ => {
                let middle: BigInt = (&at << 1) + 1;
                out.push((middle.clone(), bits + 1));
                if bits >= narrow.max(60) { together += 1; continue; }
                let [first, second] = halved(&c);
                stack.push((cropped(&first, 700), &at << 1, bits + 1));
                stack.push((cropped(&second, 700), middle, bits + 1));
            }
        }
    }
    (out, together)
}

/// The square root of a fraction, as a fraction good to 2^-120 of it.
fn root(x: &Exact) -> Exact {
    if !x.is_positive() { return Exact::zero(); }
    let shift = 260 + 2 * x.denom().bits().saturating_sub(x.numer().bits());
    Exact::new(((x.numer() << shift) / x.denom()).sqrt(), BigInt::one() << (shift / 2))
}

fn spans(job: &Job) -> Result<Vec<Span>, Fails> {
    let (dim, p) = (job.dim, job.degree);
    let knots = job.knots.iter().map(|x| exact(*x)).collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for (point, w) in job.points.chunks(dim).zip(&job.weights) {
        let w = exact(*w)?;
        let mut row = point.iter().map(|x| Ok(exact(*x)? * &w)).collect::<Result<Vec<_>, Fails>>()?;
        row.push(w);
        rows.push(row);
    }
    Ok((p..rows.len()).filter(|k| knots[*k] < knots[k + 1]).map(|k| {
        (bezier(&knots, &rows, p, k), sides(&job.points[dim * (k - p)..dim * (k + 1)], dim))
    }).collect())
}

/// The box of some points.
fn sides(points: &[f64], dim: usize) -> Vec<(f64, f64)> {
    (0..dim).map(|c| points.iter().skip(c).step_by(dim).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(*x), hi.max(*x)))).collect()
}

fn answers(job: &Job, narrow: usize) -> Result<(f64, Vec<Answer>), Fails> {
    let (spans, dim) = (spans(job)?, job.dim);
    let mut out = Vec::new();
    for ask in &job.asks {
        let fp = ask.p.iter().map(|x| exact(*x)).collect::<Result<Vec<_>, _>>()?;
        let ends = spans.iter().flat_map(|(s, _)| [&s[0], &s[job.degree]]);
        let mut best = ends.map(|r| (0..dim).fold(Exact::zero(), |s, c| { let d = &r[c] / &r[dim] - &fp[c]; s + &d * &d })).min().ok_or("no span")?;
        let (bound, mut two) = (float(&best), 0);
        for (span, sides) in &spans {
            let far: f64 = sides.iter().zip(&ask.p).map(|((lo, hi), x)| (lo - x).max(x - hi).max(0.0).powi(2)).sum();
            if far > bound * (1.0 + 1e-9) { continue; }
            // A - w p, then w, each over one denominator.
            let parts: Vec<Vec<Exact>> = (0..=dim).map(|c| span.iter().map(|r| if c < dim { &r[c] - &r[dim] * &fp[c] } else { r[dim].clone() }).collect()).collect();
            let m = parts.iter().flatten().fold(BigInt::one(), |m, x| m.lcm(x.denom()));
            let whole: Vec<Vec<BigInt>> = parts.iter().map(|part| part.iter().enumerate().map(|(k, x)| x.numer() * (&m / x.denom()) * comb(job.degree, k)).collect()).collect();
            let w = &whole[dim];
            let mut s = vec![BigInt::zero(); 2 * job.degree + 1];
            for c in &whole[..dim] { for (sum, x) in s.iter_mut().zip(times(c, c)) { *sum += x; } }
            let n = if parts[dim].iter().any(|x| *x != parts[dim][0]) {
                times(&rate(&s), w).into_iter().zip(times(&s, &rate(w))).map(|(x, y)| x - y * 2).collect()
            } else {
                rate(&s)
            };
            let (at, held) = places(&n, narrow);
            two += held;
            for (num, bits) in at {
                let wv = value(w, &num, bits);
                best = best.min(Exact::new(value(&s, &num, bits), &wv * &wv));
            }
        }
        let d = root(&best);
        let errors = ask.found.iter().map(|x| if x.is_nan() { Ok(None) } else { Ok(Some(float(&(exact(*x)? - &d)))) }).collect::<Result<Vec<_>, Fails>>()?;
        out.push((ask.kind.clone(), float(&d), errors, two));
    }
    let size = sides(&job.points, dim).iter().fold(0.0, |m: f64, (lo, hi)| m.max(hi - lo));
    Ok((size, out))
}

fn read() -> Result<Vec<Job>, Fails> {
    let mut jobs: Vec<Job> = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        match line.split('|').collect::<Vec<_>>()[..] {
            ["curve", name, dim, degree, knots, points, weights] => jobs.push(Job {
                name: format!("{name} {dim}D"), dim: dim.parse()?, degree: degree.parse()?,
                knots: floats(knots)?, points: floats(points)?, weights: floats(weights)?, asks: Vec::new(),
            }),
            ["ask", kind, p, found] => jobs.last_mut().ok_or("a point before its curve")?.asks.push(Asked { kind: kind.into(), p: floats(p)?, found: floats(found)? }),
            _ => {}
        }
    }
    Ok(jobs)
}

#[derive(Clone, Default)]
struct Cell { wrong: usize, far: usize, absent: usize, most: f64 }
struct Row { name: String, asked: usize, two: usize, cells: Vec<Cell> }

fn written(cells: &[Cell]) -> Vec<String> {
    cells.iter().map(|c| format!("{}/{}/{}/{:.1e}", c.wrong, c.far, c.absent, c.most)).collect()
}

fn row<'a>(table: &'a mut Vec<Row>, name: &str, modes: usize) -> &'a mut Row {
    let at = table.iter().position(|r| r.name == name).unwrap_or(table.len());
    if at == table.len() { table.push(Row { name: name.into(), asked: 0, two: 0, cells: vec![Cell::default(); modes] }); }
    &mut table[at]
}

pub fn run(narrow: usize, modes: &str) -> Result<(), Fails> {
    let jobs = read()?;
    let (left, done) = (Mutex::new((0..jobs.len()).collect::<VecDeque<_>>()), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            s.spawn(|| loop {
                let Some(k) = left.lock().ok().and_then(|mut l| l.pop_front()) else { break };
                let got = answers(&jobs[k], narrow);
                if let Ok(mut d) = done.lock() { d.push((k, got)); }
            });
        }
    });
    let mut done = done.into_inner().map_err(|_| "a thread panicked")?;
    done.sort_by_key(|(k, _)| *k);
    if done.len() != jobs.len() { return Err("a curve not answered".into()); }
    let (mut table, mut kinds) = (Vec::new(), Vec::new());
    for (k, got) in done {
        let (size, out) = got?;
        for (kind, d, errors, two) in out {
            // A voxel's value is an f32 held to the band, 3 of 0.25.
            let voxel = kind == "voxel";
            let bound = if voxel { 1e-6 } else { 1e-9 * size.max(d) };
            for r in [row(&mut table, &jobs[k].name, modes.len()), row(&mut kinds, &kind, modes.len())] {
                r.asked += 1;
                r.two += two;
                for (cell, e) in r.cells.iter_mut().zip(&errors) {
                    let Some(e) = *e else { cell.absent += 1; continue };
                    let e = if voxel && d >= 0.75 && e + d >= 0.75 - 1e-6 { 0.0 } else { e.abs() };
                    cell.wrong += usize::from(e > bound);
                    cell.far += usize::from(e > bound.max(1e-5 * size.max(d)));
                    cell.most = cell.most.max(e / size);
                }
            }
        }
    }
    let named: Vec<String> = modes.chars().map(String::from).collect();
    for (title, rows) in [("by curve", &table), ("by point", &kinds)] {
        println!("{title}: asked, places held together; then past 1e-9 / past 1e-5 / not run / most error over the size, by {}", named.join(" "));
        for r in rows { println!("  {}: {}, {};  {}", r.name, r.asked, r.two, written(&r.cells).join("  ")); }
    }
    let mut total = vec![Cell::default(); modes.len()];
    for r in &table {
        for (t, c) in total.iter_mut().zip(&r.cells) { t.wrong += c.wrong; t.far += c.far; t.absent += c.absent; t.most = t.most.max(c.most); }
    }
    let total: Vec<String> = named.iter().zip(written(&total)).map(|(m, c)| format!("{m} {c}")).collect();
    println!("TOTAL {}  {}", table.iter().map(|r| r.asked).sum::<usize>(), total.join("  "));
    Ok(())
}
