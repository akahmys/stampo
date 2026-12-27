//! The normals worked out apart from stampo: each shape's field written here from its
//! definition (ARCHITECTURE.md §4.1), its gradient by fourth-order differences at two steps,
//! and the nearest point of its surface by many starts.

pub type V = [f64; 3];
pub type F = Box<dyn Fn(V) -> f64 + Sync + Send>;

pub fn add(a: V, k: f64, b: V) -> V { [0, 1, 2].map(|i| a[i] + k * b[i]) }
pub fn sub(a: V, b: V) -> V { add(a, -1.0, b) }
pub fn dot(a: V, b: V) -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn len(a: V) -> f64 { dot(a, a).sqrt() }
pub fn unit(a: V) -> V { let l = len(a); a.map(|c| c / l) }
/// The angle between the lines along `a` and `b`.
pub fn apart(a: V, b: V) -> f64 { len(cross(a, b)).atan2(dot(a, b).abs()) }

/// The signed distance to a polygon, negative inside, whichever way it runs.
pub fn polygon(p: [f64; 2], v: &[[f64; 2]]) -> f64 {
    let (mut best, mut inside) = (f64::INFINITY, false);
    for i in 0..v.len() {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        let (e, w) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((w[0] * e[0] + w[1] * e[1]) / (e[0] * e[0] + e[1] * e[1])).clamp(0.0, 1.0);
        best = best.min((w[0] - t * e[0]).hypot(w[1] - t * e[1]));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] { inside = !inside; }
    }
    if inside { -best } else { best }
}
/// A plane distance and an excess joined as an extrusion's.
pub fn extrude(d: f64, e: f64) -> f64 { d.max(0.0).hypot(e.max(0.0)) + d.max(e).min(0.0) }

/// f's gradient at `x`, and how far its two steps' answers lie apart.
pub fn gradient(f: &F, x: V) -> (V, f64) {
    let at = |h: f64| -> V { [0, 1, 2].map(|k| {
        let g = |s: f64| { let mut p = x; p[k] += s * h; f(p) };
        (8.0 * (g(1.0) - g(-1.0)) - (g(2.0) - g(-2.0))) / (12.0 * h)
    }) };
    let (a, b) = (at(2e-4), at(4e-4));
    (a, len(sub(a, b)) / len(a))
}

/// The gradients at points 2e-7 about `x`, by steps of 1e-7: each face's meeting there.
pub fn about(f: &F, x: V) -> Vec<V> {
    let mut out = vec![];
    for i in 0..27 {
        let d = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1].map(f64::from);
        let p = add(x, 2e-7, d);
        out.push([0, 1, 2].map(|k| { let (mut a, mut b) = (p, p); a[k] += 1e-7; b[k] -= 1e-7; f(a) - f(b) }));
    }
    out
}

/// How far `n`, either way along it, lies from the cone of `faces`' directions: 0 for a
/// normal between the faces that meet.
pub fn outside(faces: &[V], n: V) -> f64 {
    let gens: Vec<V> = faces.iter().copied().filter(|g| len(*g) > 0.0).map(unit).collect();
    let miss = |n: V| { let mut c = vec![0.0_f64; gens.len()]; let mut left = n;
        for _ in 0..400 { for (g, k) in gens.iter().zip(c.iter_mut()) { let was = *k; *k = (was + dot(left, *g)).max(0.0); left = add(left, was - *k, *g); } if len(left) < 1e-9 { break; } } len(left) };
    let one = gens.iter().map(|g| apart(*g, n)).fold(f64::INFINITY, f64::min);
    if one < 1e-6 { return one; }
    one.min(miss(n)).min(miss(n.map(|c| -c)))
}

/// The surface's point nearest `x`, within `r` or a little past it: from the zeros along 96
/// rays the 12 nearest, each moved by Newton's method in the tangent plane, the nearest
/// settled; none settled, none.
pub fn nearest(f: &F, x: V, r: f64) -> Option<V> { feet(f, x, r).first().copied() }
/// Every such point, the nearest first: each a face's own nearest.
pub fn feet(f: &F, x: V, r: f64) -> Vec<V> {
    let here = f(x);
    let mut starts: Vec<(f64, V)> = vec![];
    for i in 0..96 {
        let z = 1.0 - (2.0 * f64::from(i) + 1.0) / 96.0;
        let a = 2.399963229728653 * f64::from(i);
        let s = (1.0 - z * z).sqrt();
        let d = [s * a.cos(), s * a.sin(), z];
        let mut last = 0.0;
        for j in 1..=24 {
            let t = 1.5 * r * f64::from(j) / 24.0;
            if (f(add(x, t, d)) < 0.0) != (here < 0.0) {
                let (mut lo, mut hi) = (last, t);
                for _ in 0..30 { let m = 0.5 * (lo + hi); if (f(add(x, m, d)) < 0.0) == (here < 0.0) { lo = m } else { hi = m } }
                starts.push((hi, add(x, hi, d)));
                break;
            }
            last = t;
        }
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    starts.truncate(12);
    let mut found: Vec<(f64, V)> = vec![];
    for (_, s) in starts {
        if let Some(y) = settle(f, x, s) { found.push((len(sub(x, y)), y)); }
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<V> = vec![];
    for (_, y) in found { if out.iter().all(|z| len(sub(*z, y)) > 1e-3) { out.push(y); } }
    out
}
/// The shortest of 400 rays from `x` to the surface within `r`: its direction and length.
pub fn shortest(f: &F, x: V, r: f64) -> Option<(V, f64)> {
    let here = f(x) < 0.0; let mut best: Option<(V, f64)> = None;
    for i in 0..400 { let z = 1.0 - (2.0 * f64::from(i) + 1.0) / 400.0; let a = 2.399963229728653 * f64::from(i); let s = (1.0 - z * z).sqrt(); let d = [s * a.cos(), s * a.sin(), z];
        let most = best.map_or(r, |b| b.1); let (mut lo, mut hi) = (0.0, most); if (f(add(x, most, d)) < 0.0) == here { continue; }
        for _ in 0..30 { let m = 0.5 * (lo + hi); if (f(add(x, m, d)) < 0.0) == here { lo = m } else { hi = m } } best = Some((d, hi)); }
    best
}
/// The direction to the surface's point nearest `x` about the direction `d` from it, a zero
/// `far` along: a search of the rays about it for the shortest, which needs no gradient, so
/// holds at an edge.
pub fn by_rays(f: &F, x: V, d: V, far: f64) -> Option<V> {
    let here = f(x) < 0.0;
    let reach = |d: V| -> f64 { let (mut lo, mut hi) = (0.8 * far, 1.2 * far); if (f(add(x, lo, d)) < 0.0) != here { return lo; } if (f(add(x, hi, d)) < 0.0) == here { return f64::INFINITY; }
        for _ in 0..48 { let m = 0.5 * (lo + hi); if (f(add(x, m, d)) < 0.0) == here { lo = m } else { hi = m } } hi };
    let mut d = unit(d); let mut best = reach(d); let mut step = 0.05; if !best.is_finite() { return None; }
    for _ in 0..160 {
        if step < 1e-8 { break; }
        let e1 = unit(cross(d, if d[0].abs() < 0.6 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] })); let e2 = cross(d, e1); let mut moved = false;
        for i in 0..24 { let (s, c) = (f64::from(i) * std::f64::consts::PI / 12.0).sin_cos(); let q = unit(add(add(d, step * c, e1), step * s, e2)); let r = reach(q); if r < best - 1e-15 { best = r; d = q; moved = true; } }
        if !moved { step *= 0.5; }
    }
    Some(d)
}
fn on(f: &F, mut y: V) -> Option<(V, V)> {
    for _ in 0..6 { let (g, _) = gradient(f, y); let v = f(y); if !(dot(g, g) > 0.0) { return None; } y = add(y, -v / dot(g, g), g); }
    let g = gradient(f, y).0; g.iter().all(|c| c.is_finite()).then_some((y, g))
}
fn settle(f: &F, x: V, s: V) -> Option<V> {
    let (mut y, mut g) = on(f, s)?;
    for _ in 0..80 {
        let n = unit(g); let away = sub(x, y); let t = add(away, -dot(away, n), n);
        if len(t) < 2e-10 { return Some(y); }
        let (e1, e2) = { let e = unit(t); (e, cross(n, e)) };
        // Half the squared distance along the surface: differences of projected points.
        let e = 1e-3;
        let bend = |d: V| -> V { let (a, b) = (gradient(f, add(y, e, d)).0, gradient(f, add(y, -e, d)).0); sub(a, b).map(|c| c / (2.0 * e)) };
        let l = dot(away, n) / len(g); let (h1, h2) = (bend(e1), bend(e2));
        let (a, b, c) = (1.0 + l * dot(e1, h1), l * 0.5 * (dot(e1, h2) + dot(e2, h1)), 1.0 + l * dot(e2, h2));
        let det = a * c - b * b; let size = len(t);
        let mut step = if det > 1e-9 && a > 0.0 { add(e1.map(|k| k * c * size / det), -b * size / det, e2) } else { t.map(|c| 0.5 * c) };
        let most = 0.4 * len(away); if len(step) > most { let k = most / len(step); step = step.map(|c| c * k); }
        let mut ok = false;
        for _ in 0..20 { if let Some((z, gz)) = on(f, add(y, 1.0, step)) { if len(sub(x, z)) <= len(away) * (1.0 + 1e-11) { y = z; g = gz; ok = true; break; } } step = step.map(|c| 0.5 * c); }
        if !ok { return None; }
    }
    None
}

/// The parameter in [0, 1] at which `d2` is least, `slope` its derivative: 160 samples, each
/// lowest one's bracket closed on the slope's change of sign, and the ends.
fn least(d2: impl Fn(f64) -> f64, slope: impl Fn(f64) -> f64) -> f64 {
    let n = 160; let v: Vec<f64> = (0..=n).map(|i| d2(f64::from(i) / f64::from(n))).collect();
    let (mut best, mut at) = if v[0] <= v[n as usize] { (v[0], 0.0) } else { (v[n as usize], 1.0) };
    for i in 1..n as usize { if v[i] <= v[i - 1] && v[i] <= v[i + 1] {
        let (mut lo, mut hi) = ((i - 1) as f64 / f64::from(n), (i + 1) as f64 / f64::from(n));
        if slope(lo) < 0.0 && slope(hi) > 0.0 { for _ in 0..60 { let m = 0.5 * (lo + hi); if slope(m) < 0.0 { lo = m } else { hi = m } } }
        let t = 0.5 * (lo + hi); let d = d2(t); if d < best { best = d; at = t; } } }
    at
}

/// A path's point and derivative.
pub type P = Box<dyn Fn(f64) -> (V, V) + Sync + Send>;
/// The plane line from (0, 0) to (m, θ) on the map about the disc from ρ0 at `z`: a
/// logarithmic spiral, m′ = ln(ρ/ρ0).
pub fn spiral(rho0: f64, z: f64, m: f64, theta: f64) -> P { Box::new(move |t| { let r = rho0 * (m * t).exp(); let (s, c) = (theta * t).sin_cos();
    ([r * c, r * s, z], [r * (m * c - theta * s), r * (m * s + theta * c), 0.0]) }) }
/// The same on the map about the cone from (ρ0, z0), dz/dρ `k`: m′ = √(1 + k²)·ln(ρ/ρ0).
pub fn conical(rho0: f64, z0: f64, k: f64, m: f64, theta: f64) -> P { let w = 1.0 / (1.0 + k * k).sqrt(); Box::new(move |t| { let r = rho0 * (w * m * t).exp(); let (s, c) = (theta * t).sin_cos(); let d = w * m * r;
    ([r * c, r * s, z0 + k * (r - rho0)], [d * c - r * theta * s, d * s + r * theta * c, k * d]) }) }
/// A cubic Bézier curve in space.
pub fn bezier(p: [V; 4]) -> P { Box::new(move |t| { let u = 1.0 - t; let mut x = [0.0; 3]; let mut d = [0.0; 3];
    for (k, w) in [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t].into_iter().enumerate() { x = add(x, w, p[k]); }
    for (k, w) in [3.0 * u * u, 6.0 * u * t, 3.0 * t * t].into_iter().enumerate() { d = add(d, w, sub(p[k + 1], p[k])); } (x, d) }) }
/// A law's value.
pub type L = Box<dyn Fn(f64) -> f64 + Sync + Send>;

/// A thickening of the ruled surface between two paths, d − τ(t*)/2.
pub fn thickening(a: P, b: P, law: L) -> F { Box::new(move |p| {
    let near = |t: f64| { let ((a, da), (b, db)) = (a(t), b(t)); let e = sub(b, a); let s = (dot(sub(p, a), e) / dot(e, e)).clamp(0.0, 1.0);
        let q = add(a, s, e); let along = add(da.map(|c| c * (1.0 - s)), s, db); let off = sub(q, p); (dot(off, off), 2.0 * dot(off, along)) };
    let t = least(|t| near(t).0, |t| near(t).1); near(t).0.sqrt() - 0.5 * law(t) }) }

/// A scroll of the circle about `c` of radius `r`, its two laws linear, from an angle over a range.
pub fn scroll(c: [f64; 2], r: f64, rho: [f64; 2], scale: [f64; 2], z: f64, (from, range): (f64, f64)) -> F { Box::new(move |p| {
    let at = |l: [f64; 2], t: f64| l[0] + t * (l[1] - l[0]);
    let (rr, a) = (p[0].hypot(p[1]), (p[1].atan2(p[0]) - from).rem_euclid(std::f64::consts::TAU));
    let quarter = std::f64::consts::FRAC_PI_2;
    let (t, flat, over) = if a <= range { (a / range, rr, -rr * a.min(range - a).min(quarter).sin()) } else {
        let (past, before) = (a - range, std::f64::consts::TAU - a); let (t, b) = if past <= before { (1.0, past) } else { (0.0, before) }; let b = b.min(quarter); (t, rr * b.cos(), rr * b.sin()) };
    let s = at(scale, t); let q = [(flat - at(rho, t)) / s - c[0], (p[2] - z) / s - c[1]];
    extrude(s * (q[0].hypot(q[1]) - r), over) }) }

/// A sweep along a path in a plane of z, its frame's first normal z: `section` at t of the
/// way, scaled and twisted linearly.
pub fn sweep(path: P, section: impl Fn(f64) -> Vec<[f64; 2]> + Sync + Send + 'static, scale: [f64; 2], twist: [f64; 2]) -> F { Box::new(move |p| {
    let near = |t: f64| { let (q, d) = path(t); let off = sub(q, p); (dot(off, off), 2.0 * dot(off, d)) };
    let t = least(|t| near(t).0, |t| near(t).1);
    let place = |t: f64| { let (q, d) = path(t); let n = unit(d); let (u, v) = ([0.0, 0.0, 1.0], cross(n, [0.0, 0.0, 1.0]));
        let (s, c) = (twist[0] + t * (twist[1] - twist[0])).sin_cos(); let k = scale[0] + t * (scale[1] - scale[0]); let d = sub(p, q);
        let (x, y) = (dot(d, u), dot(d, v)); let local = [(c * x + s * y) / k, (c * y - s * x) / k]; (dot(d, n), k * polygon(local, &section(t))) };
    let end = |t: f64| { let (along, across) = place(t); along.hypot(across.max(0.0)) };
    let (along, d) = place(t);
    let over = if t <= 0.0 && along < 0.0 { -along } else if t >= 1.0 && along > 0.0 { along } else { -end(0.0).min(end(1.0)) };
    extrude(d, over) }) }

/// A TPMS's function, its kind 0 the gyroid, 1 Schwarz P, 2 the diamond.
pub fn tpms(kind: u8, period: f64) -> F { Box::new(move |p| { let q = p.map(|c| c * std::f64::consts::TAU / period);
    let ((a, x), (b, y), (c, z)) = (q[0].sin_cos(), q[1].sin_cos(), q[2].sin_cos());
    match kind { 0 => a * y + b * z + c * x, 1 => x + y + z, _ => a * b * c + a * y * z + x * b * z + x * y * c } }) }

/// The least radius of curvature of a TPMS of period 1, over points of its surface.
pub fn sharpest(kind: u8) -> f64 {
    let f = tpms(kind, 1.0); let mut most = 0.0_f64;
    for i in 0..4000 { let k = f64::from(i); let s = [0.5545497, 0.308517, 0.8191725].map(|g: f64| (k * g).fract());
        let Some((y, g)) = on(&f, s) else { continue }; let n = unit(g);
        let e1 = unit(cross(n, if n[0].abs() < 0.6 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] })); let e2 = cross(n, e1);
        let e = 1e-3; let bend = |d: V| sub(gradient(&f, add(y, e, d)).0, gradient(&f, add(y, -e, d)).0).map(|c| c / (2.0 * e * len(g)));
        let (h1, h2) = (bend(e1), bend(e2)); let (a, b, c) = (dot(e1, h1), dot(e1, h2), dot(e2, h2));
        let root = (0.25 * (a - c) * (a - c) + b * b).sqrt(); most = most.max((0.5 * (a + c) + root).abs()).max((0.5 * (a + c) - root).abs()); }
    1.0 / most
}
