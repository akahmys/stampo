//! Whether a scroll keeps clear of the z axis and its scale above zero over its whole turn
//! (ARCHITECTURE.md §6), not only at the points its faces are fitted through. On a piece of
//! the turn both laws are polynomials over their weights, so ρ = ρc + s·u at the profile's
//! least u is a quotient of two polynomials, put in Bernstein form; a polynomial in
//! Bernstein form lies between its least and largest coefficients. A piece is clear where
//! the least numerator over the largest denominator passes the margin, refused where an end
//! of it does not, and halved otherwise.

use stampino_param::{Curve, Law, NodeId};

use crate::error::{BrepError, ProfileProblem};

/// The least distance from the z axis and the least scale, in millimetres, a scroll is
/// built with: arris's default length tolerance, below which two points are one
/// (arris-math 0.9.1, `Precision::DEFAULT.default_tolerance`). A scroll touching the axis
/// cannot be told from one clear of it by less than a rounding, so some margin is needed.
const MARGIN: f64 = 1e-7;

/// The most times a piece is halved; one still undecided then is refused.
const DEPTH: u32 = 52;

/// How far below a curve's least first coordinate, in the profile's own units, the bound
/// found for it may lie.
const BELOW: f64 = 1e-12;

/// A polynomial in Bernstein form, homogeneous: each coefficient's value times its weight,
/// and its weight.
type Bezier = Vec<[f64; 2]>;

/// A NURBS of one dimension, a law or a curve's first coordinate, evaluated as stampino
/// evaluates it: over its domain, from its knot `degree` to its knot `count`, and outside
/// it at the domain's nearer end.
struct Spline<'a> {
    degree: usize,
    knots: &'a [f64],
    rows: Vec<[f64; 2]>,
}

impl<'a> Spline<'a> {
    fn new(degree: u32, knots: &'a [f64], values: &[f64], weights: &[f64]) -> Option<Self> {
        let rows = values.iter().zip(weights).map(|(v, w)| [v * w, *w]).collect();
        Some(Self { degree: usize::try_from(degree).ok()?, knots, rows })
    }

    fn of(law: &'a Law) -> Option<Self> {
        Self::new(law.degree(), law.knots(), law.values(), law.weights())
    }

    fn knot(&self, i: usize) -> Option<f64> {
        self.knots.get(i).copied()
    }

    /// The domain, its first knot and its last, as stampino's evaluation clamps to it.
    fn domain(&self) -> Option<(f64, f64)> {
        Some((self.knot(self.degree)?, self.knot(self.rows.len())?))
    }

    /// The polynomial over [x0, x1], both clamped to the domain, which lies within one knot
    /// span: each of its p + 1 coefficients the blossom of the span's controls at x0 taken
    /// p − r times and x1 r times (Ramshaw's blossoming).
    fn bezier(&self, x0: f64, x1: f64) -> Option<Bezier> {
        let (lo, hi) = self.domain()?;
        let (x0, x1) = (x0.clamp(lo, hi), x1.clamp(lo, hi));
        let p = self.degree;
        // The span holding the middle: the last of positive length starting at or before it.
        let middle = 0.5 * (x0 + x1);
        let mut k = self.knots.partition_point(|v| *v <= middle).saturating_sub(1);
        k = k.clamp(p, self.rows.len().checked_sub(1)?);
        while k > p && self.knot(k)? >= self.knot(k + 1)? {
            k -= 1;
        }
        (0..=p).map(|r| self.blossom(k, |level| if level <= r { x1 } else { x0 })).collect()
    }

    /// De Boor's algorithm on the span `k`, level l taking the argument `at(l)`.
    fn blossom(&self, k: usize, at: impl Fn(usize) -> f64) -> Option<[f64; 2]> {
        let p = self.degree;
        let mut d: Vec<[f64; 2]> = self.rows.get(k.checked_sub(p)?..=k)?.to_vec();
        for level in 1..=p {
            let u = at(level);
            for j in (level..=p).rev() {
                let (left, right) = (self.knot(j + k - p)?, self.knot(j + 1 + k - level)?);
                let alpha = (u - left) / (right - left);
                let ([a0, a1], [b0, b1]) = (*d.get(j - 1)?, *d.get(j)?);
                *d.get_mut(j)? = [(1.0 - alpha) * a0 + alpha * b0, (1.0 - alpha) * a1 + alpha * b1];
            }
        }
        d.get(p).copied()
    }
}

/// The binomial coefficients C(n, k), n up to twice the most degree a law has.
struct Pascal(Vec<Vec<f64>>);

impl Pascal {
    fn new() -> Self {
        let most = 2 * usize::try_from(stampino_param::MAX_DEGREE).unwrap_or(usize::MAX);
        let mut rows: Vec<Vec<f64>> = vec![vec![1.0]];
        for _ in 0..most {
            let last = rows.last().cloned().unwrap_or_default();
            let next = (0..=last.len())
                .map(|k| {
                    let left = k.checked_sub(1).and_then(|i| last.get(i)).unwrap_or(&0.0);
                    left + last.get(k).unwrap_or(&0.0)
                })
                .collect();
            rows.push(next);
        }
        Self(rows)
    }

    fn at(&self, n: usize, k: usize) -> f64 {
        self.0.get(n).and_then(|row| row.get(k)).copied().unwrap_or(0.0)
    }

    /// The product of two polynomials in Bernstein form, of degrees p and q, in Bernstein
    /// form of degree p + q.
    fn product(&self, a: &[f64], b: &[f64]) -> Vec<f64> {
        let (p, q) = (a.len().saturating_sub(1), b.len().saturating_sub(1));
        let mut out = vec![0.0; p + q + 1];
        for (i, x) in a.iter().enumerate() {
            for (j, y) in b.iter().enumerate() {
                if let Some(c) = out.get_mut(i + j) {
                    *c += self.at(p, i) * self.at(q, j) / self.at(p + q, i + j) * x * y;
                }
            }
        }
        out
    }
}

/// A quotient's value at the start of its piece, at its end, and a bound under it that
/// holds where the bound is above zero: the least numerator over the largest denominator,
/// the denominator's coefficients all above zero.
fn bounds(numerator: &[f64], denominator: &[f64]) -> Option<[f64; 3]> {
    let start = numerator.first()? / denominator.first()?;
    let end = numerator.last()? / denominator.last()?;
    let least = numerator.iter().copied().fold(f64::INFINITY, f64::min);
    let most = denominator.iter().copied().fold(0.0, f64::max);
    Some([start, end, least / most])
}

/// A scroll's laws and its profile's least u, checked piece by piece.
struct Check<'a> {
    centre: Spline<'a>,
    centre_domain: (f64, f64),
    scale: Spline<'a>,
    scale_domain: (f64, f64),
    least: f64,
    factor: f64,
    pascal: Pascal,
}

impl Check<'_> {
    /// None if the turn from t = `a` to `b` is clear, else what it does.
    // Bounded recursion: each call halves the piece and adds one to `depth`, which stops at
    // `DEPTH`, 52.
    fn piece(&self, a: f64, b: f64, depth: u32) -> Option<Option<ProfileProblem>> {
        let at = |spline: &Spline, (lo, hi): (f64, f64)| {
            spline.bezier(lo + a * (hi - lo), lo + b * (hi - lo))
        };
        let (centre, scale) =
            (at(&self.centre, self.centre_domain)?, at(&self.scale, self.scale_domain)?);
        let parts =
            |b: &Bezier| -> (Vec<f64>, Vec<f64>) { b.iter().map(|[v, w]| (*v, *w)).unzip() };
        let (centre_value, centre_weight) = parts(&centre);
        let (scale_value, scale_weight) = parts(&scale);
        // ρc + s·u = (Cv·Sw + u·Sv·Cw) / (Cw·Sw), C and S each law's values times its
        // weights over its weights.
        let mut rho = self.pascal.product(&centre_value, &scale_weight);
        let across = self.pascal.product(&scale_value, &centre_weight);
        for (r, x) in rho.iter_mut().zip(across) {
            *r += self.least * x;
        }
        let weight = self.pascal.product(&centre_weight, &scale_weight);
        let [s_start, s_end, s_least] =
            bounds(&scale_value, &scale_weight)?.map(|v| v * self.factor);
        let [rho_start, rho_end, rho_least] = bounds(&rho, &weight)?.map(|v| v * self.factor);
        if s_start <= MARGIN || s_end <= MARGIN {
            return Some(Some(ProfileProblem::Scale));
        }
        if rho_start <= MARGIN || rho_end <= MARGIN {
            return Some(Some(ProfileProblem::Touch));
        }
        if s_least > MARGIN && rho_least > MARGIN {
            return Some(None);
        }
        if depth == DEPTH {
            let problem =
                if s_least > MARGIN { ProfileProblem::Touch } else { ProfileProblem::Scale };
            return Some(Some(problem));
        }
        let middle = 0.5 * (a + b);
        match self.piece(a, middle, depth + 1)? {
            None => self.piece(middle, b, depth + 1),
            refused @ Some(_) => Some(refused),
        }
    }
}

/// Whether the scroll `node`, its centre's ρ by `centre` and its scale by `scale`, each
/// with the domain t's [0, 1] is taken as, their values taken to millimetres by `factor`,
/// its profile's least u `least`, keeps more than [`MARGIN`] from the z axis and its scale
/// above it over each piece of its turn in `pieces`, t's from and to.
///
/// # Errors
///
/// [`ProfileProblem::Scale`] for a scale not above the margin somewhere in the turn,
/// [`ProfileProblem::Touch`] for a point of the profile not farther from the axis; either
/// for a piece halved [`DEPTH`] times and still not shown clear.
pub(crate) fn turn(
    node: NodeId,
    [(centre, centre_domain), (scale, scale_domain)]: [(&Law, (f64, f64)); 2],
    factor: f64,
    least: f64,
    pieces: impl IntoIterator<Item = (f64, f64)>,
) -> Result<(), BrepError> {
    let invalid = || BrepError::Eval(stampino::EvalError::InvalidCurve);
    let check = Check {
        centre: Spline::of(centre).ok_or_else(invalid)?,
        centre_domain,
        scale: Spline::of(scale).ok_or_else(invalid)?,
        scale_domain,
        least,
        factor,
        pascal: Pascal::new(),
    };
    for (a, b) in pieces {
        if let Some(problem) = check.piece(a, b, 0).ok_or_else(invalid)? {
            return Err(BrepError::Profile { node, problem });
        }
    }
    Ok(())
}

/// A bound at most [`BELOW`] under the least first coordinate of the curve `curve`: each
/// knot span's polynomial halved where its coefficients' least value may lie lower than the
/// least the curve has been found to reach.
///
/// # Errors
///
/// [`stampino::EvalError::InvalidCurve`] for a curve whose numbers do not fit together, as
/// one a graph has checked always does.
pub(crate) fn least_u(curve: &Curve) -> Result<f64, BrepError> {
    let invalid = || BrepError::Eval(stampino::EvalError::InvalidCurve);
    let first: Vec<f64> = curve.points().iter().map(|p| p[0]).collect();
    let spline =
        Spline::new(curve.degree(), curve.knots(), &first, curve.weights()).ok_or_else(invalid)?;
    let (lo, hi) = spline.domain().ok_or_else(invalid)?;
    let mut stack: Vec<(f64, f64, u32)> = crate::curve::spans(curve.knots())
        .map(|(a, b)| (a.max(lo), b.min(hi), 0))
        .filter(|(a, b, _)| a < b)
        .collect();
    let (mut found, mut bound) = (f64::INFINITY, f64::INFINITY);
    while let Some((a, b, depth)) = stack.pop() {
        let bezier = spline.bezier(a, b).ok_or_else(invalid)?;
        let value = |row: &[f64; 2]| row[0] / row[1];
        // The polynomial's ends are the curve's points there.
        found = found.min(bezier.first().map_or(f64::INFINITY, value));
        found = found.min(bezier.last().map_or(f64::INFINITY, value));
        let hull = bezier.iter().map(value).fold(f64::INFINITY, f64::min);
        if hull >= found - BELOW {
            continue;
        }
        if depth == DEPTH {
            bound = bound.min(hull);
            continue;
        }
        let middle = 0.5 * (a + b);
        stack.push((a, middle, depth + 1));
        stack.push((middle, b, depth + 1));
    }
    Ok(bound.min(found - BELOW))
}

#[cfg(test)]
mod tests {
    use stampino_param::Unit;
    use stampino_param::{Graph, Law, Node};

    use super::turn;

    /// The law of degree 25 with `spans` spans, its inner knots i/`spans` moved by `shift`
    /// of a span, its values `base` plus a tenth of i mod 7.
    fn law(spans: u32, base: f64, shift: f64) -> Law {
        let mut knots = vec![0.0; 26];
        knots.extend((1..spans).map(|k| (f64::from(k) + shift) / f64::from(spans)));
        knots.extend([1.0; 26]);
        let count = knots.len() - 26;
        let values = (0..count).map(|i| base + f64::from(u8::try_from(i % 7).unwrap_or(0)) * 0.1);
        Law::new(25, knots, values.collect(), vec![1.0; count])
    }

    /// The most pieces a scroll's turn is cut into, its laws of degree 25 with all knots
    /// apart, are checked in time: 21 839, a triangle's sides in each within 2¹⁶ faces.
    #[test]
    fn a_turn_at_the_limit_is_checked_in_time() {
        let (centre, scale) = (law(10_920, 100.0, 0.0), law(10_920, 1.0, 0.5));
        let mut breaks: Vec<f64> = centre.knots().iter().chain(scale.knots()).copied().collect();
        breaks.sort_by(f64::total_cmp);
        breaks.dedup();
        let pieces: Vec<(f64, f64)> = breaks.windows(2).map(|w| (w[0], w[1])).collect();
        assert_eq!(pieces.len(), 21_839);
        let started = std::time::Instant::now();
        let laws = [(&centre, (0.0, 1.0)), (&scale, (0.0, 1.0))];
        let node = Graph::new(Unit::Millimetre).add(Node::Law(Law::constant(1.0))).unwrap();
        assert_eq!(turn(node, laws, 1.0, -0.5, pieces), Ok(()));
        let seconds = started.elapsed().as_secs_f64();
        assert!(seconds < 10.0, "checked in {seconds} s");
    }
}
