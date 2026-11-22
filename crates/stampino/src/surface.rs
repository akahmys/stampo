//! Surfaces (ARCHITECTURE.md §4.1): the ruled surface between two paths.
//!
//! S(s, t) = (1 − s)·A(t) + s·B(t), s and t in [0, 1]. For a fixed t the squared distance
//! from p is a quadratic in s, least at s* = (p − A)·(B − A)/|B − A|², clamped to [0, 1]:
//! so the nearest point is a search in t alone, of |p − S(s*(t), t)|², by the sampled
//! brackets and golden-section search curves use (`curve::minimum`), over the spans both
//! paths' curves break t into.

use stampino_param::{Graph, Kind, Node, NodeId};

use crate::curve::{Search, Side, minimum_by_slope};
use crate::error::EvalError;
use crate::path::Path;

/// The ruled surface between two paths.
#[derive(Debug, Clone)]
pub struct Ruled<'a> {
    from: Path<'a>,
    to: Path<'a>,
    /// Where either path's curve has a knot, in t, in order.
    breaks: Vec<f64>,
}

/// The point of a surface nearest a given point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearestOnSurface {
    /// Its first parameter, across the paths.
    pub s: f64,
    /// Its second, along them.
    pub t: f64,
    /// The point.
    pub point: [f64; 3],
    /// Its distance from the given point.
    pub distance: f64,
}

impl<'a> Ruled<'a> {
    /// The surface from `from`, at s = 0, to `to`, at s = 1.
    #[must_use]
    pub fn new(from: Path<'a>, to: Path<'a>) -> Self {
        let mut breaks: Vec<f64> = [&from, &to]
            .iter()
            .flat_map(|path| {
                let [a, b] = path.domain();
                path.knots().iter().map(move |k| ((k - a) / (b - a)).clamp(0.0, 1.0))
            })
            .collect();
        breaks.sort_by(f64::total_cmp);
        breaks.dedup_by(|a, b| a.to_bits() == b.to_bits());
        Self { from, to, breaks }
    }

    /// The surface the ruled node `id` of `graph` makes.
    ///
    /// # Errors
    ///
    /// [`EvalError::WrongKind`] if `id` is not a ruled surface; those of [`Path::of`].
    pub fn of(graph: &'a Graph, id: NodeId) -> Result<Self, EvalError> {
        let Node::Ruled(ruled) = graph.get(id)? else {
            return Err(EvalError::WrongKind { node: id, expected: Kind::Surface });
        };
        Ok(Self::new(Path::of(graph, ruled.from())?, Path::of(graph, ruled.to())?))
    }

    /// The paths' points at `t`, each path's parameter scaled to its domain.
    fn ends(&self, t: f64) -> Result<[[f64; 3]; 2], EvalError> {
        let at = |path: &Path<'_>| {
            let [a, b] = path.domain();
            path.point(a + t * (b - a))
        };
        Ok([at(&self.from)?, at(&self.to)?])
    }

    /// The point at (`s`, `t`).
    ///
    /// # Errors
    ///
    /// Those of [`Path::point`].
    pub fn point(&self, s: f64, t: f64) -> Result<[f64; 3], EvalError> {
        let [a, b] = self.ends(t)?;
        Ok([0, 1, 2].map(|i| (1.0 - s) * a[i] + s * b[i]))
    }

    /// S_t at (`s`, `t`): the paths' derivatives by t blended, from the side within the
    /// domain at its end.
    fn along(&self, s: f64, t: f64) -> Result<[f64; 3], EvalError> {
        let side = if t >= 1.0 { Side::Before } else { Side::After };
        let rate = |path: &Path<'_>| -> Result<[f64; 3], EvalError> {
            let [lo, hi] = path.domain();
            Ok(path.tangent(lo + t * (hi - lo), side)?.map(|d| d * (hi - lo)))
        };
        let (da, db) = (rate(&self.from)?, rate(&self.to)?);
        Ok([0, 1, 2].map(|i| (1.0 - s) * da[i] + s * db[i]))
    }

    /// The surface's normal at (`s`, `t`), S_s × S_t, of no set length: S_s = B(t) − A(t), and
    /// S_t as [`Ruled::along`] gives it.
    pub(crate) fn normal(&self, s: f64, t: f64) -> Result<[f64; 3], EvalError> {
        let [a, b] = self.ends(t)?;
        let across = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let along = self.along(s, t)?;
        Ok([
            across[1] * along[2] - across[2] * along[1],
            across[2] * along[0] - across[0] * along[2],
            across[0] * along[1] - across[1] * along[0],
        ])
    }

    /// The point of the surface nearest `p`, by `search`.
    ///
    /// # Errors
    ///
    /// Those of [`Path::point`]; [`EvalError::NotConverged`] as [`crate::curve::nearest`].
    pub fn nearest(&self, p: [f64; 3], search: &Search) -> Result<NearestOnSurface, EvalError> {
        let squared = |t: f64| -> Result<f64, EvalError> {
            let [a, b] = self.ends(t)?;
            Ok(foot(p, a, b).2)
        };
        // The squared distance's derivative by t at the nearest s, 2 (S − p)·S_t, s held
        // there since the derivative by s vanishes or s is clamped.
        let slope = |t: f64| -> Result<f64, EvalError> {
            let [a, b] = self.ends(t)?;
            let (s, point, _) = foot(p, a, b);
            let along = self.along(s, t)?;
            Ok(2.0 * (0..3).map(|i| (point[i] - p[i]) * along[i]).sum::<f64>())
        };
        let (t, best) = minimum_by_slope(&self.breaks, search, &squared, Some(&slope))?;
        let [a, b] = self.ends(t)?;
        let (s, point, _) = foot(p, a, b);
        Ok(NearestOnSurface { s, t, point, distance: best.sqrt() })
    }
}

/// The point of the segment from `a` to `b` nearest `p`: its parameter, the point, and its
/// squared distance from `p`.
fn foot(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, [f64; 3], f64) {
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let length = d.iter().map(|c| c * c).sum::<f64>();
    let along: f64 = (0..3).map(|i| (p[i] - a[i]) * d[i]).sum();
    let s = if length > 0.0 { (along / length).clamp(0.0, 1.0) } else { 0.0 };
    let point = [0, 1, 2].map(|i| a[i] + s * d[i]);
    let squared = (0..3).map(|i| (p[i] - point[i]).powi(2)).sum();
    (s, point, squared)
}
