//! Surfaces (ARCHITECTURE.md §4.1): the ruled surface between two paths.
//!
//! S(s, t) = (1 − s)·A(t) + s·B(t), s and t in [0, 1]. For a fixed t the squared distance
//! from p is a quadratic in s, least at s* = (p − A)·(B − A)/|B − A|², clamped to [0, 1]:
//! so the nearest point is a search in t alone, of |p − S(s*(t), t)|², by `along`'s bounds of
//! it over the cells both paths' curves break t into.

use std::sync::OnceLock;

use stampo_param::{Graph, Kind, Node, NodeId};

use crate::along::{self, Ready};
use crate::curve::Side;
use crate::error::EvalError;
use crate::path::Path;
use crate::scalar::{Scalar, Sens};
use crate::sens;
use crate::vector::{self, blend, cross, dot, sub};

/// The ruled surface between two paths.
#[derive(Debug, Clone)]
pub struct Ruled<'a> {
    from: Path<'a>,
    to: Path<'a>,
    /// Both paths' cells, made when it is first searched.
    ready: OnceLock<Result<Ready, EvalError>>,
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
    pub const fn new(from: Path<'a>, to: Path<'a>) -> Self {
        Self { from, to, ready: OnceLock::new() }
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
        Ok(blend(1.0 - s, a, s, b))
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
        Ok(cross(sub(b, a), self.along(s, t)?))
    }

    /// The point of the surface nearest `p`, none missed: no farther than the nearest by more
    /// than 10⁻¹⁰ of the surface's size (ADR-0012).
    ///
    /// # Errors
    ///
    /// Those of [`Path::nearest`].
    pub fn nearest(&self, p: [f64; 3]) -> Result<NearestOnSurface, EvalError> {
        self.from.within_reach(p)?;
        self.to.within_reach(p)?;
        let ready = self.ready.get_or_init(|| {
            let cells = along::both(&self.from.cells()?, &self.to.cells()?);
            Ready::new(cells, |t| self.ends(t))
        });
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
        let (t, best) = ready.as_ref().map_err(Clone::clone)?.nearest(p, &squared, &slope)?;
        let [a, b] = self.ends(t)?;
        let (s, point, _) = foot(p, a, b);
        Ok(NearestOnSurface { s, t, point, distance: best.sqrt() })
    }

    /// The paths' points at `t` carrying its tangent (ADR-0055).
    pub(crate) fn ends_s(&self, t: Sens) -> Result<[[Sens; 3]; 2], EvalError> {
        let at = |path: &Path<'_>| {
            let [a, b] = path.domain();
            path.point_at(sens::c(a) + t * sens::c(b - a))
        };
        Ok([at(&self.from)?, at(&self.to)?])
    }

    /// `S_t` at `(s, t)` carrying their tangents, as [`Ruled::along`] (ADR-0055).
    pub(crate) fn along_s(&self, s: Sens, t: Sens) -> Result<[Sens; 3], EvalError> {
        let side = if t.v >= 1.0 { Side::Before } else { Side::After };
        let rate = |path: &Path<'_>| -> Result<[Sens; 3], EvalError> {
            let [lo, hi] = path.domain();
            let u = sens::c(lo) + t * sens::c(hi - lo);
            Ok(path.tangent_at(u, side)?.map(|d| d * sens::c(hi - lo)))
        };
        let (da, db) = (rate(&self.from)?, rate(&self.to)?);
        Ok(sens::blend3(sens::c(1.0) - s, da, s, db))
    }
}

/// [`foot`] carrying tangents: the parameter and the point on the segment from `a` to `b`
/// nearest `p` (ADR-0055).
pub(crate) fn foot_s(p: [Sens; 3], a: [Sens; 3], b: [Sens; 3]) -> (Sens, [Sens; 3]) {
    let d = sens::sub3(b, a);
    let length = sens::dot3(d, d);
    let along = sens::dot3(sens::sub3(p, a), d);
    let s = if length.v > 0.0 {
        (along / length).larger(sens::c(0.0)).smaller(sens::c(1.0))
    } else {
        sens::c(0.0)
    };
    (s, sens::blend3(sens::c(1.0), a, s, d))
}

/// The point of the segment from `a` to `b` nearest `p`: its parameter, the point, and its
/// squared distance from `p`.
pub(crate) fn foot(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> (f64, [f64; 3], f64) {
    let d = sub(b, a);
    let length = dot(d, d);
    let along = dot(sub(p, a), d);
    let s = if length > 0.0 { (along / length).clamp(0.0, 1.0) } else { 0.0 };
    let point = vector::along(a, d, s);
    let off = sub(p, point);
    let squared = dot(off, off);
    (s, point, squared)
}
