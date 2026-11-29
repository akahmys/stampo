//! Q22: a solid's volume, surface area, centroid and inertia tensor from its SDF, by three
//! means, each set against a closed form worked out apart from the code (TESTING.md T8).
//!
//! - **mesh**: `surface_nets`' closed mesh by the divergence theorem, each triangle the
//!   tetrahedron it makes with the origin: its volume a sixth of a determinant, its first
//!   moment that times the mean of its corners, its second moment det/120 · (Σ vᵢvᵢᵀ +
//!   (Σ vᵢ)(Σ vᵢ)ᵀ); the area the triangles'.
//! - **occupancy**: every voxel whose centre's φ is below zero, a cube of h³, its second
//!   moment its centre's and h²/12 about it; it takes φ's sign alone.
//! - **corrected**: the same, each voxel weighted by clamp(½ − φ/h, 0, 1), the share of it
//!   a plane at φ from its centre leaves inside; it takes φ's value.
//! - **delta**: the area as Σ δ_ε(φ)·|∇φ|·h³, δ_ε(x) = (1 + cos(πx/ε))/(2ε) within ε = 1.5 h,
//!   ∇φ by central differences of the grid's values; it takes φ's value.
//!
//! The solids: a cylinder, a sphere, a torus and a hollow cylinder; two unions with seams, a
//! cylinder standing on a box and two boxes overlapping in an L; a box with sharp edges;
//! plates of thickness 0.5, 1, 2, 4 and 8 voxels at 1/50 of their size; the box and a plate
//! also turned off the lattice. Each at voxels of 1/12.5 to 1/100 of its largest dimension,
//! at three placements. The errors: volume and area relative, the centroid's distance over the
//! size, the inertia tensor's about the centroid in the Frobenius norm relative.
//! `time m1 <what>` times M1's impeller at 1/50 of its largest dimension (`timed.py`).

use stampino::{Sdf, Settings, Unit, evaluate, surface_nets};
use stampino_param::primitives::{cuboid, sphere, torus};
use stampino_param::{Cylinder, Graph, Node, NodeId, Revolution, Transform, Union};

type BoxError = Box<dyn std::error::Error + Send + Sync>;
type M3 = [[f64; 3]; 3];

/// A solid's mass properties at unit density: volume, area, centroid, inertia about it.
#[derive(Clone, Copy, Debug)]
struct Props {
    volume: f64,
    area: f64,
    centroid: [f64; 3],
    inertia: M3,
}

fn zero3() -> M3 {
    [[0.0; 3]; 3]
}

/// The inertia about the centroid from the volume, the first moment and the second moment
/// matrix Σ x xᵀ dV, about the origin.
fn from_moments(volume: f64, first: [f64; 3], second: M3, area: f64) -> Props {
    let c = first.map(|f| f / volume);
    let trace = second[0][0] + second[1][1] + second[2][2];
    let mut inertia = zero3();
    for i in 0..3 {
        for j in 0..3 {
            let about_origin = if i == j { trace } else { 0.0 } - second[i][j];
            let cc = c[0] * c[0] + c[1] * c[1] + c[2] * c[2];
            let shift = volume * (if i == j { cc } else { 0.0 } - c[i] * c[j]);
            inertia[i][j] = about_origin - shift;
        }
    }
    Props { volume, area, centroid: c, inertia }
}

/// A box from `lo` to `hi`'s volume, first moment and second moment matrix about the origin.
fn box_moments(lo: [f64; 3], hi: [f64; 3]) -> (f64, [f64; 3], M3) {
    let d = [0, 1, 2].map(|a| hi[a] - lo[a]);
    let v = d[0] * d[1] * d[2];
    let c = [0, 1, 2].map(|a| 0.5 * (lo[a] + hi[a]));
    let mut m = zero3();
    for i in 0..3 {
        for j in 0..3 {
            m[i][j] = v * c[i] * c[j] + if i == j { v * d[i] * d[i] / 12.0 } else { 0.0 };
        }
    }
    (v, c.map(|x| v * x), m)
}

/// A solid of revolution about z of a radius from `r1` to `r2`, z from `z1` to `z2`: its
/// volume, first moment and second moment matrix about the origin.
fn tube_moments(r1: f64, r2: f64, z1: f64, z2: f64) -> (f64, [f64; 3], M3) {
    let pi = std::f64::consts::PI;
    let hgt = z2 - z1;
    let v = pi * (r2 * r2 - r1 * r1) * hgt;
    // ∫ x² dV = ∫ y² dV = π h (r2⁴ − r1⁴)/4; ∫ z² dV = π (r2² − r1²)(z2³ − z1³)/3.
    let xx = pi * hgt * (r2.powi(4) - r1.powi(4)) / 4.0;
    let zz = pi * (r2 * r2 - r1 * r1) * (z2.powi(3) - z1.powi(3)) / 3.0;
    let mut m = zero3();
    m[0][0] = xx;
    m[1][1] = xx;
    m[2][2] = zz;
    (v, [0.0, 0.0, v * 0.5 * (z1 + z2)], m)
}

/// `a` + `b` − `c`, of moments.
fn combine(parts: &[(f64, (f64, [f64; 3], M3))]) -> (f64, [f64; 3], M3) {
    let (mut v, mut f, mut m) = (0.0, [0.0; 3], zero3());
    for &(sign, (pv, pf, pm)) in parts {
        v += sign * pv;
        for i in 0..3 {
            f[i] += sign * pf[i];
            for j in 0..3 {
                m[i][j] += sign * pm[i][j];
            }
        }
    }
    (v, f, m)
}

/// The rotation by `angle` about the unit `axis`, Rodrigues' formula.
fn rotation(axis: [f64; 3], angle: f64) -> M3 {
    let n = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    let [x, y, z] = axis.map(|a| a / n);
    let (s, c) = angle.sin_cos();
    let k = 1.0 - c;
    [
        [c + x * x * k, x * y * k - z * s, x * z * k + y * s],
        [y * x * k + z * s, c + y * y * k, y * z * k - x * s],
        [z * x * k - y * s, z * y * k + x * s, c + z * z * k],
    ]
}

/// `p` turned by `r` and moved by `m`.
fn placed(p: Props, r: M3, m: [f64; 3]) -> Props {
    let c = [0, 1, 2].map(|i| (0..3).map(|j| r[i][j] * p.centroid[j]).sum::<f64>() + m[i]);
    let mut inertia = zero3();
    for i in 0..3 {
        for j in 0..3 {
            inertia[i][j] = (0..3).flat_map(|a| (0..3).map(move |b| (a, b))).map(|(a, b)| r[i][a] * p.inertia[a][b] * r[j][b]).sum();
        }
    }
    Props { centroid: c, inertia, ..p }
}

/// A solid of the bed: its name, its builder at the origin, its largest dimension, its
/// properties there, and its thickness where it is a plate.
struct Solid {
    name: String,
    build: Box<dyn Fn(&mut Graph) -> Result<NodeId, BoxError>>,
    size: f64,
    props: Props,
    turned: Option<([f64; 3], f64)>,
    plate: Option<f64>,
}

fn solids() -> Vec<Solid> {
    let pi = std::f64::consts::PI;
    let mut out = Vec::new();
    // A cylinder of radius 1, z from 0 to 2.
    let (v, f, m) = tube_moments(0.0, 1.0, 0.0, 2.0);
    out.push(Solid {
        name: "cylinder".into(),
        build: Box::new(|g| Ok(g.add(Node::Cylinder(Cylinder::new(1.0, 0.0, 2.0)))?)),
        size: 2.0,
        props: from_moments(v, f, m, 2.0 * pi + 4.0 * pi),
        turned: None,
        plate: None,
    });
    // A sphere of radius 1: ∫ x² dV = 4π/15.
    let v = 4.0 / 3.0 * pi;
    let mut m = zero3();
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 4.0 * pi / 15.0;
    }
    out.push(Solid { name: "sphere".into(), build: Box::new(|g| Ok(sphere(g, 1.0)?)), size: 2.0, props: from_moments(v, [0.0; 3], m, 4.0 * pi), turned: None, plate: None });
    // A torus of major radius 1.5 and minor 0.5: V = 2π²Ra², ∫ (x² + y²) dV = V(R² + 3a²/4),
    // ∫ z² dV = V a²/4.
    let (rr, a) = (1.5, 0.5);
    let v = 2.0 * pi * pi * rr * a * a;
    let mut m = zero3();
    m[0][0] = 0.5 * v * (rr * rr + 0.75 * a * a);
    m[1][1] = m[0][0];
    m[2][2] = v * a * a / 4.0;
    out.push(Solid { name: "torus".into(), build: Box::new(move |g| Ok(torus(g, rr, a)?)), size: 2.0 * (rr + a), props: from_moments(v, [0.0; 3], m, 4.0 * pi * pi * rr * a), turned: None, plate: None });
    // A hollow cylinder, radius 0.5 to 1, z from 0 to 2.
    let (v, f, m) = tube_moments(0.5, 1.0, 0.0, 2.0);
    let area = 2.0 * pi * (1.0 - 0.25) + 2.0 * pi * 2.0 * (0.5 + 1.0);
    out.push(Solid {
        name: "hollow cylinder".into(),
        build: Box::new(|g| Ok(g.add(Node::Revolution(Revolution::new(vec![[0.5, 0.0], [1.0, 0.0], [1.0, 2.0], [0.5, 2.0]])))?)),
        size: 2.0,
        props: from_moments(v, f, m, area),
        turned: None,
        plate: None,
    });
    // boss: a box 6 × 6, z from −2 to 0, and a cylinder of radius 1.5 standing on it to 3.
    let parts = [(1.0, box_moments([-3.0, -3.0, -2.0], [3.0, 3.0, 0.0])), (1.0, tube_moments(0.0, 1.5, 0.0, 3.0))];
    let (v, f, m) = combine(&parts);
    out.push(Solid {
        name: "boss".into(),
        build: Box::new(|g| {
            let b = cuboid(g, [6.0, 6.0, 2.0])?;
            let b = g.add(Node::Transform(Transform::new(b).moved([0.0, 0.0, -1.0])))?;
            let c = g.add(Node::Cylinder(Cylinder::new(1.5, 0.0, 3.0)))?;
            Ok(g.add(Node::Union(Union::new(vec![b, c])))?)
        }),
        size: 6.0,
        props: from_moments(v, f, m, 120.0 + 9.0 * pi),
        turned: None,
        plate: None,
    });
    // An L: a box 4 × 2 × 2 and one 2 × 2 × 4 overlapping in a cube of 2, by inclusion and
    // exclusion; its section in xz an L of area 12 and perimeter 16, 2 deep.
    let parts = [
        (1.0, box_moments([0.0, 0.0, 0.0], [4.0, 2.0, 2.0])),
        (1.0, box_moments([0.0, 0.0, 0.0], [2.0, 2.0, 4.0])),
        (-1.0, box_moments([0.0, 0.0, 0.0], [2.0, 2.0, 2.0])),
    ];
    let (v, f, m) = combine(&parts);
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
        props: from_moments(v, f, m, 2.0 * 12.0 + 16.0 * 2.0),
        turned: None,
        plate: None,
    });
    // A box 1 × 0.8 × 0.6 about the origin, along the axes and turned.
    let (v, f, m) = box_moments([-0.5, -0.4, -0.3], [0.5, 0.4, 0.3]);
    let area = 2.0 * (0.8 + 0.6 * 0.8 + 0.6);
    for turned in [None, Some(([1.0, 2.0, 3.0], 0.7))] {
        out.push(Solid {
            name: if turned.is_some() { "box turned".into() } else { "box".into() },
            build: Box::new(|g| Ok(cuboid(g, [1.0, 0.8, 0.6])?)),
            size: 1.0,
            props: from_moments(v, f, m, area),
            turned,
            plate: None,
        });
    }
    // Plates 1 × 1 × t, t a number of voxels of 1/50.
    for k in [0.5, 1.0, 2.0, 4.0, 8.0] {
        let t = k / 50.0;
        let (v, f, m) = box_moments([-0.5, -0.5, -0.5 * t], [0.5, 0.5, 0.5 * t]);
        let area = 2.0 * (1.0 + 2.0 * t);
        for turned in [None, Some(([1.0, 2.0, 3.0], 0.7))] {
            out.push(Solid {
                name: format!("plate {k} voxels{}", if turned.is_some() { " turned" } else { "" }),
                build: Box::new(move |g| Ok(cuboid(g, [1.0, 1.0, t])?)),
                size: 1.0,
                props: from_moments(v, f, m, area),
                turned,
                plate: Some(t),
            });
        }
    }
    out
}

/// The three means' properties of `sdf` at a voxel of `h`: mesh, occupancy, corrected; and
/// delta's area.
fn measured(sdf: &Sdf, h: f64) -> Result<([Props; 3], f64), BoxError> {
    // The mesh by the divergence theorem.
    let mesh = surface_nets(sdf)?;
    let (mut v, mut f, mut m, mut area) = (0.0, [0.0; 3], zero3(), 0.0);
    for tri in &mesh.triangles {
        let [a, b, c] = tri.map(|i| mesh.vertices[i as usize]);
        let cr = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
        let det = a[0] * cr[0] + a[1] * cr[1] + a[2] * cr[2];
        v += det / 6.0;
        let s = [0, 1, 2].map(|i| a[i] + b[i] + c[i]);
        for i in 0..3 {
            f[i] += det / 24.0 * s[i];
            for j in 0..3 {
                m[i][j] += det / 120.0 * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j] + s[i] * s[j]);
            }
        }
        let e1 = [0, 1, 2].map(|i| b[i] - a[i]);
        let e2 = [0, 1, 2].map(|i| c[i] - a[i]);
        let n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
        area += 0.5 * (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    }
    let by_mesh = from_moments(v, f, m, area);
    // The voxels, over the box of the leaves grown by one.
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
    let mut sums = [(0.0, [0.0; 3], zero3()); 2];
    let mut delta = 0.0;
    for z in lo[2]..=hi[2] {
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                let phi = at([x, y, z])?;
                let p = [x, y, z].map(|i| (f64::from(i) + 0.5) * h);
                for (k, w) in [f64::from(u8::from(phi < 0.0)), (0.5 - phi / h).clamp(0.0, 1.0)].into_iter().enumerate() {
                    if w == 0.0 {
                        continue;
                    }
                    let s = &mut sums[k];
                    s.0 += w * cube;
                    for i in 0..3 {
                        s.1[i] += w * cube * p[i];
                        for j in 0..3 {
                            s.2[i][j] += w * cube * (p[i] * p[j] + if i == j { h * h / 12.0 } else { 0.0 });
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
                    let kernel = (1.0 + (std::f64::consts::PI * phi / eps).cos()) / (2.0 * eps);
                    delta += kernel * g * cube;
                }
            }
        }
    }
    let occ = from_moments(sums[0].0, sums[0].1, sums[0].2, f64::NAN);
    let cor = from_moments(sums[1].0, sums[1].1, sums[1].2, f64::NAN);
    Ok(([by_mesh, occ, cor], delta))
}

/// The four errors of `got` against `want` for a solid of `size`: volume, centroid, inertia,
/// area.
fn errors(got: &Props, want: &Props, size: f64) -> [f64; 4] {
    let dc = (0..3).map(|i| (got.centroid[i] - want.centroid[i]).powi(2)).sum::<f64>().sqrt() / size;
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..3 {
        for j in 0..3 {
            num += (got.inertia[i][j] - want.inertia[i][j]).powi(2);
            den += want.inertia[i][j].powi(2);
        }
    }
    [(got.volume - want.volume).abs() / want.volume, dc, (num / den).sqrt(), (got.area - want.area).abs() / want.area]
}

const QUANTITIES: [&str; 4] = ["volume", "centroid", "inertia", "area"];
const TOLERANCE: [f64; 4] = [0.005, 0.005, 0.01, 0.01];
const MEANS: [&str; 4] = ["mesh", "occupancy", "corrected", "delta"];
const SIZES: [f64; 4] = [12.5, 25.0, 50.0, 100.0];

/// The errors of each mean and quantity; NaN where a mean gives no such quantity.
fn run(s: &Solid, n: f64, frac: [f64; 3]) -> Result<[[f64; 4]; 4], BoxError> {
    let h = s.size / n;
    let m = frac.map(|f| f * h);
    let mut g = Graph::new(Unit::Millimetre);
    let mut root = (s.build)(&mut g)?;
    let mut r = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    if let Some((axis, angle)) = s.turned {
        root = g.add(Node::Transform(Transform::new(root).turned(axis, angle)))?;
        r = rotation(axis, angle);
    }
    if m != [0.0; 3] {
        root = g.add(Node::Transform(Transform::new(root).moved(m)))?;
    }
    let want = placed(s.props, r, m);
    let sdf = evaluate(&g, root, &Settings::new(h, Settings::DEFAULT_BAND)?)?;
    let (props, delta) = measured(&sdf, h)?;
    let mut out = [[f64::NAN; 4]; 4];
    for k in 0..3 {
        out[k] = errors(&props[k], &want, s.size);
    }
    out[1][3] = f64::NAN;
    out[2][3] = f64::NAN;
    out[3] = [f64::NAN, f64::NAN, f64::NAN, (delta - want.area).abs() / want.area];
    Ok(out)
}

/// M1's impeller at a voxel of `h` mm: `regions`, the least budget of regions its evaluation
/// passes, found by halving (each refusal comes before anything is allocated); `evaluate`,
/// its leaves and the volume and area by each mean, for `timed.py` to time.
fn m1(what: &str, h: f64) -> Result<(), BoxError> {
    let path = format!("{}/../../crates/stampino/tests/golden/m1_radial_impeller.json", env!("CARGO_MANIFEST_DIR"));
    let (g, root) = stampino_param::read(&std::fs::read(path)?)?;
    let settings = Settings::new(h, Settings::DEFAULT_BAND)?;
    if what == "regions" {
        let (mut over, mut within) = (0_u64, Settings::MOST_MAX_REGIONS);
        while within - over > 1 {
            let mid = over + (within - over) / 2;
            match evaluate(&g, root, &settings.with_max_regions(mid)?) {
                Ok(_) => within = mid,
                Err(stampino::EvalError::OverBudget { .. } | stampino::EvalError::JoinsOverBudget { .. }) => over = mid,
                Err(e) => return Err(e.into()),
            }
        }
        println!("m1 at h {h}: the least budget of regions it passes {within}");
        return Ok(());
    }
    let sdf = evaluate(&g, root, &settings)?;
    let leaves = sdf.grid.topology().leaf_count();
    let ([mesh, occ, cor], delta) = measured(&sdf, h)?;
    println!(
        "m1 at h {h}: {leaves} leaves; volume by mesh {:.6}, occupancy {:.6}, corrected {:.6}; area by mesh {:.6}, delta {:.6}",
        mesh.volume, occ.volume, cor.volume, mesh.area, delta
    );
    Ok(())
}

/// `grow <what> <target h> <h₁> <count₁> <h₂> <count₂> …`, counts measured by `m1` at voxels
/// from coarse to fine: the exponent p of count ∝ h⁻ᵖ between each two, and the count at the
/// target h from the finest by the last exponent and by p = 3, the growth of a box's regions.
fn grow(args: &[String]) -> Result<(), BoxError> {
    let what = args.first().ok_or("grow <what> <target> <h count>…")?;
    let target: f64 = args.get(1).ok_or("a target h")?.parse()?;
    let pairs: Vec<(f64, f64)> = args[2..].chunks(2).map(|c| Ok::<_, BoxError>((c[0].parse()?, c.get(1).ok_or("a count")?.parse()?))).collect::<Result<_, _>>()?;
    let mut last = f64::NAN;
    for w in pairs.windows(2) {
        let ((h1, c1), (h2, c2)) = (w[0], w[1]);
        last = (c2 / c1).ln() / (h1 / h2).ln();
        println!("{what} from h {h1} to {h2}: exponent {last:.3}");
    }
    let (h, c) = *pairs.last().ok_or("a count")?;
    for p in [last, 3.0] {
        println!("{what} at h {target}, from h {h} at the exponent {p:.3}: {:.0}", c * (h / target).powf(p));
    }
    Ok(())
}

fn main() -> Result<(), BoxError> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("m1") {
        let h: f64 = args.get(3).ok_or("m1 <regions|evaluate> <h>")?.parse()?;
        return m1(&args[2], h);
    }
    if args.get(1).map(String::as_str) == Some("grow") {
        return grow(&args[2..]);
    }
    let placements = [[0.0; 3], [0.5; 3], [0.0371, 0.0529, 0.0613]];
    let mut plates: Vec<(f64, String, [[f64; 4]; 4])> = Vec::new();
    for s in solids() {
        // The largest error over the placements, by size, mean and quantity.
        let mut worst = [[[0.0_f64; 4]; 4]; 4];
        for (si, &n) in SIZES.iter().enumerate() {
            for frac in placements {
                let e = run(&s, n, frac)?;
                for k in 0..4 {
                    for q in 0..4 {
                        worst[si][k][q] = if e[k][q].is_nan() { f64::NAN } else { worst[si][k][q].max(e[k][q]) };
                    }
                }
                if let Some(t) = s.plate {
                    // t/h to four places, so that 0.16/0.02 is 8 and not 7.999….
                    plates.push(((t * n / s.size * 1e4).round() / 1e4, format!("{} at 1/{n}", s.name), e));
                }
            }
        }
        for (si, &n) in SIZES.iter().enumerate() {
            for (k, mean) in MEANS.iter().enumerate() {
                let line: Vec<String> = (0..4).filter(|&q| !worst[si][k][q].is_nan()).map(|q| format!("{} {:.6e}", QUANTITIES[q], worst[si][k][q])).collect();
                println!("{} 1/{n} {mean}: {}", s.name, line.join(", "));
            }
        }
        // At 1/50: within the bounds; and the order, the slope of log error over log h.
        for (k, mean) in MEANS.iter().enumerate() {
            for q in 0..4 {
                if worst[2][k][q].is_nan() {
                    continue;
                }
                let pts: Vec<(f64, f64)> = SIZES.iter().enumerate().filter(|(si, _)| worst[*si][k][q] > 0.0).map(|(si, &n)| ((s.size / n).ln(), worst[si][k][q].ln())).collect();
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
                    "{} at 1/50 {mean} {}: {:.6e}, {} the bound {}, order {:.3}",
                    s.name, QUANTITIES[q], worst[2][k][q],
                    if worst[2][k][q] <= TOLERANCE[q] { "within" } else { "past" }, TOLERANCE[q], order
                );
            }
        }
    }
    // The plates by t/h: each run's errors, and per mean and quantity the least t/h past which
    // every run is within its bound.
    plates.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("## plates by t/h");
    for (r, name, e) in &plates {
        let line: Vec<String> = (0..4).flat_map(|k| (0..4).map(move |q| (k, q))).filter(|&(k, q)| !e[k][q].is_nan()).map(|(k, q)| format!("{} {} {:.4e}", MEANS[k], QUANTITIES[q], e[k][q])).collect();
        println!("t/h {r:.4} {name}: {}", line.join(", "));
    }
    // Per mean and quantity, of the plates at one voxel of their side (1/n) or at all: the
    // largest error at each t/h, over the placements, along the axes and turned; and the least
    // t/h from which every run is within the bound.
    let groups: Vec<(String, Option<f64>)> = std::iter::once(("all".to_string(), None)).chain(SIZES.iter().map(|&n| (format!("1/{n}"), Some(n)))).collect();
    for k in 0..4 {
        for q in 0..4 {
            if plates.iter().all(|p| p.2[k][q].is_nan()) {
                continue;
            }
            for (label, n) in &groups {
                let mine: Vec<&(f64, String, [[f64; 4]; 4])> = plates.iter().filter(|p| n.is_none_or(|n| p.1.ends_with(&format!("at 1/{n}")))).collect();
                let mut ratios: Vec<f64> = mine.iter().map(|p| p.0).collect();
                ratios.dedup();
                let worst: Vec<(f64, f64)> = ratios.iter().map(|&r| (r, mine.iter().filter(|p| p.0 == r).map(|p| p.2[k][q]).fold(0.0, f64::max))).collect();
                let mut need = None;
                for &(r, e) in worst.iter().rev() {
                    if e > TOLERANCE[q] {
                        break;
                    }
                    need = Some(r);
                }
                let line: Vec<String> = worst.iter().map(|(r, e)| format!("{r} {e:.4e}")).collect();
                let verdict = need.map_or_else(|| "past it at every t/h".to_string(), |r| format!("within it from t/h {r}"));
                println!("plates {label} {} {} by t/h: {}; the bound {}, {verdict}", MEANS[k], QUANTITIES[q], line.join(", "), TOLERANCE[q]);
                // The error times (t/h)(L/h), L the plate's side: constant where the error is
                // its rim's, a share of h² per length of edge.
                if let Some(n) = n {
                    let scaled: Vec<String> = worst.iter().map(|(r, e)| format!("{r} {:.3}", e * r * n)).collect();
                    println!("plates {label} {} {} times (t/h)(L/h) by t/h: {}", MEANS[k], QUANTITIES[q], scaled.join(", "));
                }
            }
        }
    }
    Ok(())
}
