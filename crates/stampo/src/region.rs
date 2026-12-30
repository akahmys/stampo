//! The plane region a closed profile bounds, a polygon or a curve (ARCHITECTURE.md §4.1,
//! ADR-0012, amended 2026-12-27): its signed distance, that distance's derivatives, and the
//! edge or span nearest a point, in one place for every shape made of a profile.
//!
//! A polygon is evaluated by its edges, inside by the even-odd rule ([`Edges`]). A curve is
//! evaluated by its knot spans ([`Spans`]): a straight one in closed form, as an edge is, a
//! bent one by the sign of its distance's slope ([`Piece`]), left out where its control points'
//! box is farther than the nearest found; inside by the even-odd rule too, no corner, cusp or
//! repeated control point then being a case of its own.

use std::sync::OnceLock;

use stampo_param::internal::MOST_ROWS;
use stampo_param::{Curve, Graph, Profile};

use crate::Scalar;
use crate::curve::{self, Side};
use crate::error::EvalError;
use crate::piece::{Form, Hull, Piece, halved};
use crate::scalar::Sens;
use crate::sdf;

/// The least the cosine between the normals either side of a knot is where the curve is
/// smooth there: a rounding or two below one.
const SMOOTH: f64 = 1.0 - 1e-12;

/// A plane region, one kind of profile a type, so that a shape tells the kinds apart once.
pub(crate) trait Region {
    /// Whether some of its distance is searched for, worth remembering.
    fn searched(&self) -> bool;

    /// Its sides: its edges, or its spans of positive length.
    fn sides(&self) -> usize;

    /// The signed distance at `q`, negative inside; infinite for a region with no side to
    /// take a distance to.
    fn distance(&self, q: [f64; 2]) -> Result<f64, EvalError>;

    /// The signed distance at `q`, whose value is `v`, in any scalar: a bent span's by the
    /// normal `normal` asks for at its nearest point.
    fn distance_in<T: Scalar>(
        &self,
        q: [T; 2],
        v: [f64; 2],
        normal: Normal,
    ) -> Result<T, EvalError>;

    /// The side nearest `q`; none for a region with none.
    fn nearest(&self, q: [f64; 2]) -> Result<Option<Nearest>, EvalError>;
}

/// Which normal a bent span's distance takes for its gradient.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Normal {
    /// The outward normal at the point the search found, a corner's pseudo-normal: a crossing's,
    /// where the distance is about zero (ADR-0020).
    Found,
    /// The distance's gradient ([`Spans::gradient`]): a sensitivity's (ADR-0055).
    Exact,
}

/// The side of a region nearest a point.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Nearest {
    /// The signed distance.
    pub(crate) distance: f64,
    /// The side's number: an edge's, or a span's among those of positive length, at a knot the
    /// one starting there.
    pub(crate) side: usize,
    /// The outward unit normal at the nearest point, at a corner its two sides' sum made one.
    pub(crate) normal: [f64; 2],
}

/// A polygon's region, turned about its first axis's zero if `TURNED`, an edge on the axis
/// then lying inside its solid, not on its surface.
pub(crate) struct Edges<'g, const TURNED: bool>(pub(crate) &'g [[f64; 2]]);

impl<const TURNED: bool> Edges<'_, TURNED> {
    fn by<T: Scalar>(&self, q: [T; 2]) -> T {
        if TURNED { sdf::polygon_to(q, self.0, sdf::off_axis) } else { sdf::polygon(q, self.0) }
    }
}

impl<const TURNED: bool> Region for Edges<'_, TURNED> {
    fn searched(&self) -> bool {
        false
    }

    fn sides(&self) -> usize {
        self.0.len()
    }

    fn distance(&self, q: [f64; 2]) -> Result<f64, EvalError> {
        Ok(self.by(q))
    }

    fn distance_in<T: Scalar>(&self, q: [T; 2], _: [f64; 2], _: Normal) -> Result<T, EvalError> {
        Ok(self.by(q))
    }

    fn nearest(&self, q: [f64; 2]) -> Result<Option<Nearest>, EvalError> {
        let near = if TURNED {
            sdf::nearest_edge(q, self.0, sdf::off_axis)
        } else {
            sdf::nearest_edge(q, self.0, |_, _| true)
        };
        Ok(near.map(|(side, t)| Nearest {
            distance: self.by(q),
            side,
            normal: sdf::outward_normal(self.0, side, t),
        }))
    }
}

/// A closed curve's region, by its knot spans of positive length.
pub(crate) struct Spans<'g> {
    curve: &'g Curve,
    turn: f64,
    spans: Vec<Span>,
    /// Each span's first point, and whether it is bent: what a ray meets of most of them.
    starts: Vec<([f64; 2], bool)>,
}

/// A knot span of positive length.
struct Span {
    /// Its points at its ends.
    ends: [[f64; 2]; 2],
    /// Its knots.
    knots: [f64; 2],
    /// Whether it is the straight edge between its ends, run once.
    straight: bool,
    /// Whether no distance is taken to it: it lies on the axis of a turn, or is a point.
    out: bool,
    /// Whether it is a point, its neighbours meeting across it.
    point: bool,
    /// Its control points' box.
    hull: Hull<2>,
    /// The outward unit normals at its ends.
    normals: [[f64; 2]; 2],
    /// Its last control point's number, which is its first knot's.
    last: usize,
    /// What searches it, made when it is first searched: a loft's section, made anew at each
    /// point, searches few of its spans. None where the curve's parts do not fit together.
    piece: OnceLock<Option<Piece<2>>>,
    /// It in Bernstein form, made when a search or a ray first needs it.
    form: OnceLock<Option<Form<2>>>,
}

/// The nearest point of the spans.
struct Foot<'s> {
    span: &'s Span,
    /// The span's number.
    side: usize,
    /// The nearest point, and its parameter for a bent span.
    point: [f64; 2],
    u: Option<f64>,
    /// The end of the span it is, if one, and the outward normal the span beside it there has,
    /// none where that span is on the axis.
    end: Option<(usize, Option<[f64; 2]>)>,
    /// The signed distance.
    distance: f64,
    /// The outward unit normal, at a corner the sum of the two sides' made one.
    normal: [f64; 2],
}

/// Where a span's nearest point is: the offset from an edge and the fraction along it, or a
/// bent span's parameter.
#[derive(Clone, Copy)]
enum Found {
    Straight([f64; 2], f64),
    Bent(f64),
}

/// `v` made a unit, zero for a zero one.
fn unit([x, y]: [f64; 2]) -> [f64; 2] {
    let length = x.hypot(y);
    if length > 0.0 { [x / length, y / length] } else { [0.0; 2] }
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// The offset of `p` from the edge from `a` to `b`, its square and the fraction along it.
fn edge<T: Scalar>([x, y]: [T; 2], a: [f64; 2], b: [f64; 2]) -> ([T; 2], T, T) {
    let ([ax, ay], [bx, by]) = (a.map(T::from_f64), b.map(T::from_f64));
    let (ex, ey, wx, wy) = (bx - ax, by - ay, x - ax, y - ay);
    let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey)).larger(T::zero()).smaller(T::from_f64(1.0));
    let (dx, dy) = (wx - ex * t, wy - ey * t);
    ([dx, dy], dx * dx + dy * dy, t)
}

/// The place of `p` off the right of the edge from `a` to `b`, times its length.
fn right_of<T: Scalar>([x, y]: [T; 2], a: [f64; 2], b: [f64; 2]) -> T {
    let ([ax, ay], [bx, by]) = (a.map(T::from_f64), b.map(T::from_f64));
    (by - ay) * (x - ax) - (bx - ax) * (y - ay)
}

impl<'g> Spans<'g> {
    /// The region of the closed `curve` of `turn` ([`curve::orientation`]), turned
    /// about its first axis's zero if `turned`, a span on the axis then sweeping nothing and
    /// left out.
    ///
    /// # Errors
    ///
    /// [`EvalError::InvalidCurve`] as [`curve::point`].
    pub(crate) fn new(curve: &'g Curve, turn: f64, turned: bool) -> Result<Self, EvalError> {
        let on_axis = if turned { curve.spans_on_axis() } else { Vec::new() };
        let mut spans = Vec::new();
        for (k, (knots, range)) in curve.spans().into_iter().enumerate() {
            let mut span = Span::of(curve, knots, range, turn)?;
            span.out |= on_axis.get(k) == Some(&true);
            spans.push(span);
        }
        let starts = spans.iter().map(|s| (s.ends[0], !s.straight)).collect();
        Ok(Self { curve, turn, spans, starts })
    }

    /// The span at the end `end` of span `k`, past those that are points: before it for 0,
    /// after it for 1; and its number.
    fn beside(&self, k: usize, end: usize) -> Option<(usize, &Span)> {
        let n = self.spans.len();
        let step = if end == 0 { n.checked_sub(1)? } else { 1 };
        let mut at = k;
        for _ in 0..n {
            at = (at + step) % n;
            let span = self.spans.get(at)?;
            if !span.point {
                return Some((at, span));
            }
        }
        None
    }

    /// The outward normal the span beside span `k`'s end `end` has there, none where it is on
    /// the axis.
    fn across(&self, k: usize, end: usize) -> Option<[f64; 2]> {
        let (_, span) = self.beside(k, end).filter(|(_, span)| !span.out)?;
        span.normals.get(1 - end).copied()
    }

    /// The span nearest `q` and where on it: the straight ones first, then each bent one whose
    /// control points' box is no farther than the nearest found; none where every one is out.
    fn closest(&self, q: [f64; 2]) -> Result<Option<(usize, Found)>, EvalError> {
        let (mut best, mut least) = (None, f64::INFINITY);
        let taken = |straight: bool| {
            let of = move |(_, s): &(usize, &Span)| !s.out && s.straight == straight;
            self.spans.iter().enumerate().filter(of)
        };
        for (k, s) in taken(true) {
            let (d, squared, t) = edge(q, s.ends[0], s.ends[1]);
            if squared < least {
                (best, least) = (Some((k, Found::Straight(d, t))), squared);
            }
        }
        for (k, s) in taken(false) {
            if s.hull.squared_from(q) > least {
                continue;
            }
            let (u, found) = self.searched_for(s, q)?;
            if found < least {
                (best, least) = (Some((k, Found::Bent(u))), found);
            }
        }
        Ok(best)
    }

    /// The parameter of the point of `span` nearest `q`, and its squared distance.
    fn searched_for(&self, span: &Span, q: [f64; 2]) -> Result<(f64, f64), EvalError> {
        let curve = self.curve;
        let made = || Piece::new(span.form(curve).ok()?, span.hull);
        let piece = span.piece.get_or_init(made).as_ref().ok_or(EvalError::InvalidCurve)?;
        piece.nearest(q, |u| self.squared(u, q))
    }

    /// The square of the distance from `q` to the curve's point at `u`.
    fn squared(&self, u: f64, q: [f64; 2]) -> Result<f64, EvalError> {
        let [x, y]: [f64; 2] = curve::point(self.curve, u)?;
        Ok((x - q[0]).powi(2) + (y - q[1]).powi(2))
    }

    /// The nearest point of the spans to `q`, and its outward normal, at a corner the sum of those
    /// either side of it: the distance's sign is [`Spans::holds`]'s.
    fn foot(&self, q: [f64; 2]) -> Result<Option<Foot<'_>>, EvalError> {
        let Some((k, found)) = self.closest(q)? else { return Ok(None) };
        let Some(span) = self.spans.get(k) else { return Ok(None) };
        let (point, size, end, u) = match found {
            Found::Straight([dx, dy], t) => {
                let end = if t <= 0.0 {
                    Some(0)
                } else if t >= 1.0 {
                    Some(1)
                } else {
                    None
                };
                ([q[0] - dx, q[1] - dy], dx.hypot(dy), end, None)
            }
            Found::Bent(u) => {
                let (point, size, end, u) = self.settled(span, u, q)?;
                (point, size, end, Some(u))
            }
        };
        let own = match (end, u) {
            (Some(end), _) => span.normals.get(end).copied().unwrap_or([0.0; 2]),
            (None, None) => span.normals[0],
            (None, Some(u)) => outward(curve::tangent(self.curve, u, Side::After)?, self.turn),
        };
        let end = end.map(|end| (end, self.across(k, end)));
        let sum = end.and_then(|(_, n)| n).map_or(own, |n| [own[0] + n[0], own[1] + n[1]]);
        let distance = if size <= 0.0 {
            0.0
        } else if self.holds(q)? {
            -size
        } else {
            size
        };
        let made = unit(sum);
        let normal = if dot(made, made) > 0.0 { made } else { own };
        // At a knot, the span starting there, unless it is on the axis.
        let after = if let Some((1, Some(_))) = end { self.beside(k, 1) } else { None };
        let side = after.map_or(k, |(k, _)| k);
        Ok(Some(Foot { span, side, point, u, end, distance, normal }))
    }

    /// Whether `q` is inside, by the even-odd rule: whether the ray from it towards +x crosses
    /// the curve an odd number of times, as a polygon's edges are counted.
    fn holds(&self, q: [f64; 2]) -> Result<bool, EvalError> {
        let mut inside = false;
        // Each knot's point is one span's, so that its two spans agree which side of the ray it
        // lies on.
        let Some(mut end) = self.starts.first().map(|(start, _)| *start) else { return Ok(false) };
        let mut end_above = end[1] > q[1];
        for (k, (start, bent)) in self.starts.iter().enumerate().rev() {
            let above = [start[1] > q[1], end_above];
            if *bent {
                let span = self.spans.get(k).ok_or(EvalError::InvalidCurve)?;
                inside ^= span.crossed(self.curve, q, above)?;
            } else if above[0] != above[1] {
                let along = (q[1] - start[1]) * (end[0] - start[0]) / (end[1] - start[1]);
                inside ^= q[0] < start[0] + along;
            }
            (end, end_above) = (*start, above[0]);
        }
        Ok(inside)
    }

    /// The bent span's point at `u`, where the search found it nearest `q`, the point's
    /// distance, the end of the span it is, if one, and its parameter: an end within
    /// [`curve::tolerance_at`] of it and no farther from `q` is taken for it, so that a corner's
    /// normals are its two sides'.
    fn settled(
        &self,
        span: &Span,
        u: f64,
        q: [f64; 2],
    ) -> Result<([f64; 2], f64, Option<usize>, f64), EvalError> {
        let from = |[x, y]: [f64; 2]| (x - q[0]).hypot(y - q[1]);
        let point: [f64; 2] = curve::point(self.curve, u)?;
        let size = from(point);
        let mut out = (point, size, None, u);
        for (end, (at, knot)) in span.ends.into_iter().zip(span.knots).enumerate() {
            if (knot - u).abs() <= curve::tolerance_at(knot) && from(at) <= size {
                out = (at, from(at), Some(end), knot);
            }
        }
        Ok(out)
    }

    /// The distance's gradient at `q`, whose nearest point is `foot`: at a corner, along the
    /// way from it to `q`, the distance to a point; else the outward normal, on a bent span
    /// where one Newton step on `(C(u) − q)·C′(u) = 0` takes the point the search found.
    fn gradient(&self, q: [f64; 2], foot: &Foot<'_>) -> Result<[f64; 2], EvalError> {
        let smooth = |(end, across): (usize, Option<[f64; 2]>)| {
            let own = foot.span.normals.get(end).copied().unwrap_or([0.0; 2]);
            across.is_some_and(|n| dot(n, own) >= SMOOTH)
        };
        if foot.end.is_some_and(|end| !smooth(end)) && foot.distance.abs() > 0.0 {
            let away = [q[0] - foot.point[0], q[1] - foot.point[1]];
            return Ok(away.map(|c| c / foot.distance));
        }
        let Some(u) = foot.u else { return Ok(foot.normal) };
        let normal = curve::polished(self.curve, q, (u, foot.span.knots), foot.normal)?.0;
        // At a cusp within a span the curve has no way, and the distance is to its point.
        let away = [q[0] - foot.point[0], q[1] - foot.point[1]];
        let far = foot.distance.abs() > curve::tolerance_at(foot.point[0].hypot(foot.point[1]));
        let to = away.map(|c| c / foot.distance);
        Ok(if far && dot(normal, to) < 0.99 { to } else { normal })
    }

    /// The signed distance at `q`, whose value is the corner `foot` is on; none elsewhere. The
    /// point `q` moves to is told by both the corner's sides, each a ray from it, inside where
    /// it is inside both, or either at a corner turning inwards, and its distance the nearer's
    /// (ADR-0044): their normals' sum tells only a point the corner itself is nearest to.
    fn at_corner<T: Scalar>(&self, q: [T; 2], v: [f64; 2], foot: &Foot<'_>) -> Option<T> {
        let (end, across) = foot.end?;
        let (own, across) = (foot.span.normals.get(end).copied()?, across?);
        if foot.distance.abs() > 0.0 || dot(own, across) >= SMOOTH {
            return None;
        }
        let [before, after] = if end == 0 { [across, own] } else { [own, across] };
        let w = [q[0] - T::from_f64(v[0]), q[1] - T::from_f64(v[1])];
        let along = |a: [f64; 2]| T::from_f64(a[0]) * w[0] + T::from_f64(a[1]) * w[1];
        let (a, b) = (along(before), along(after));
        let outwards = self.turn * (before[0] * after[1] - before[1] * after[0]) >= 0.0;
        let side = if outwards { a.larger(b) } else { a.smaller(b) };
        // A side's way from the corner: against the curve's for the one before it.
        let ray = |n: [f64; 2], way: f64| {
            let e = [-n[1], n[0]].map(|c| way * self.turn * c);
            let t = along(e).larger(T::zero());
            (w[0] - T::from_f64(e[0]) * t).hypotenuse(w[1] - T::from_f64(e[1]) * t)
        };
        let size = ray(before, -1.0).smaller(ray(after, 1.0));
        Some(if side < T::zero() { -size } else { size })
    }

    /// The signed distance at `q`, whose value is `v`, to the straight span `foot` is on.
    fn straight<T: Scalar>(&self, q: [T; 2], foot: &Foot<'_>) -> T {
        let [a, b] = foot.span.ends;
        let ([dx, dy], squared, t) = edge(q, a, b);
        let distance = if squared > T::zero() { squared.square_root() } else { dx.hypotenuse(dy) };
        let end = if t <= T::zero() {
            Some((0, a))
        } else if t >= T::from_f64(1.0) {
            Some((1, b))
        } else {
            None
        };
        let side = match end {
            None => T::from_f64(self.turn) * right_of(q, a, b),
            Some((_, at)) => {
                let part = |c: usize| T::from_f64(foot.normal[c]) * (q[c] - T::from_f64(at[c]));
                part(0) + part(1)
            }
        };
        let inside = if foot.distance.abs() > 0.0 { foot.distance < 0.0 } else { side < T::zero() };
        if inside { -distance } else { distance }
    }

    /// The signed distance at `q`, a point carrying its tangent by a parameter, of the region
    /// whose curve moves by it too, `moving` the tangent of its point at a parameter: the
    /// distance's gradient along the point's motion less the nearest point's own, the
    /// envelope's derivative (ADR-0055).
    pub(crate) fn distance_moving(
        &self,
        q: [Sens; 2],
        moving: impl Fn(f64) -> Result<[f64; 2], EvalError>,
    ) -> Result<Sens, EvalError> {
        let v = q.map(|e| e.v);
        let Some(foot) = self.foot(v)? else { return Ok(Sens { v: f64::INFINITY, d: 0.0 }) };
        let knots = foot.span.knots;
        let u = if let Some((end, _)) = foot.end {
            knots.get(end).copied().unwrap_or(0.0)
        } else {
            // A straight span's parameter does not run evenly along it: searched for.
            let u = match foot.u {
                Some(u) => u,
                None => self.searched_for(foot.span, v)?.0,
            };
            curve::polished(self.curve, v, (u, knots), foot.normal)?.1
        };
        let [mx, my] = moving(u)?;
        let [nx, ny] = self.gradient(v, &foot)?;
        Ok(Sens { v: foot.distance, d: nx * (q[0].d - mx) + ny * (q[1].d - my) })
    }
}

impl Span {
    /// Whether the ray from `q` towards +x crosses it, bent, an odd number of times, its ends
    /// above the ray as `above` says: where a part of it lies on one side of `q` along the ray,
    /// its ends tell; the rest is halved, by de Casteljau, until it does or is a rounding wide.
    fn crossed(&self, curve: &Curve, q: [f64; 2], above: [bool; 2]) -> Result<bool, EvalError> {
        let Hull([lo, hi]) = self.hull;
        if hi[0] <= q[0] || (above[0] == above[1] && (q[1] < lo[1] || q[1] > hi[1])) {
            return Ok(false);
        }
        if lo[0] > q[0] {
            return Ok(above[0] != above[1]);
        }
        let Form { origin, rows, .. } = self.form(curve)?;
        let from = [q[0] - origin[0], q[1] - origin[1]];
        let (mut odd, n) = (false, rows.len());
        let (mut x, mut y) = ([0.0; MOST_ROWS], [0.0; MOST_ROWS]);
        for ((r, x), y) in rows.iter().zip(&mut x).zip(&mut y) {
            (*x, *y) = (r[0] - from[0] * r[3], r[1] - from[1] * r[3]);
        }
        let mut left = vec![(x, y, above, 1.0)];
        while let Some((mut x, mut y, above, width)) = left.pop() {
            let (xs, ys) = (&mut x[..n], &mut y[..n]);
            if xs.iter().all(|x| *x > 0.0) {
                odd ^= above[0] != above[1];
            } else if xs.iter().any(|x| *x > 0.0)
                && !ys.iter().all(|y| (*y > 0.0) == above[0] && above[0] == above[1])
            {
                if width <= f64::EPSILON {
                    odd ^= above[0] != above[1] && xs[0] > 0.0;
                    continue;
                }
                let (after_x, after_y) = (halved(xs), halved(ys));
                let middle = after_y[0] > 0.0;
                left.push((x, y, [above[0], middle], 0.5 * width));
                left.push((after_x, after_y, [middle, above[1]], 0.5 * width));
            }
        }
        Ok(odd)
    }

    /// It in Bernstein form.
    fn form(&self, curve: &Curve) -> Result<&Form<2>, EvalError> {
        let (shape, net) = ((curve.degree(), curve.knots()), (curve.points(), curve.weights()));
        let made = || Form::new(shape, net, self.last);
        self.form.get_or_init(made).as_ref().ok_or(EvalError::InvalidCurve)
    }

    /// The span of `curve`, of `turn`, between `knots`, blended from its control points `held`.
    fn of(
        curve: &Curve,
        knots: [f64; 2],
        held: core::ops::RangeInclusive<usize>,
        turn: f64,
    ) -> Result<Self, EvalError> {
        let number = *held.end();
        let points = curve.points().get(held).ok_or(EvalError::InvalidCurve)?;
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return Err(EvalError::InvalidCurve);
        };
        // Straight: every control point on the line from the first to the last, none before
        // the one before it.
        let along = |p: &[f64; 2]| {
            dot([p[0] - first[0], p[1] - first[1]], [last[0] - first[0], last[1] - first[1]])
        };
        let on_line = |p: &[f64; 2]| {
            let off =
                (p[0] - first[0]) * (last[1] - first[1]) - (p[1] - first[1]) * (last[0] - first[0]);
            off.abs() <= 0.0
        };
        let onward = points.iter().zip(points.iter().skip(1)).all(|(a, b)| along(a) <= along(b));
        let point = points.iter().all(|p| (p[0] - first[0]).hypot(p[1] - first[1]) <= 0.0);
        let straight = point || (points.iter().all(on_line) && onward && along(last) > 0.0);
        let ends = if curve.degree() == 1 {
            [*first, *last]
        } else {
            [curve::point(curve, knots[0])?, curve::point(curve, knots[1])?]
        };
        let hull = Hull::of(points.iter().copied());
        let still = curve::standing(hull.0.as_flattened(), knots[1] - knots[0]);
        let way = |u: f64, side: Side| -> Result<[f64; 2], EvalError> {
            let rate = curve::tangent(curve, u, side)?;
            if rate[0].abs().max(rate[1].abs()) > still {
                Ok(rate)
            } else {
                curve::way(curve, u, side)
            }
        };
        let normals = if straight {
            [outward([ends[1][0] - ends[0][0], ends[1][1] - ends[0][1]], turn); 2]
        } else {
            [
                outward(way(knots[0], Side::After)?, turn),
                outward(way(knots[1], Side::Before)?, turn),
            ]
        };
        let (piece, form) = (OnceLock::new(), OnceLock::new());
        let last = number;
        Ok(Self { ends, knots, straight, out: point, point, hull, normals, last, piece, form })
    }
}

/// The outward unit normal of a curve of `turn` along `tangent`, zero for a zero one: the
/// right of an anticlockwise curve.
fn outward([tx, ty]: [f64; 2], turn: f64) -> [f64; 2] {
    unit([ty, -tx]).map(|c| turn * c)
}

impl Region for Spans<'_> {
    fn searched(&self) -> bool {
        self.spans.iter().any(|s| !s.straight && !s.out)
    }

    fn sides(&self) -> usize {
        self.spans.len()
    }

    fn distance(&self, q: [f64; 2]) -> Result<f64, EvalError> {
        Ok(self.foot(q)?.map_or(f64::INFINITY, |foot| foot.distance))
    }

    fn distance_in<T: Scalar>(
        &self,
        q: [T; 2],
        v: [f64; 2],
        normal: Normal,
    ) -> Result<T, EvalError> {
        let Some(foot) = self.foot(v)? else { return Ok(T::from_f64(f64::INFINITY)) };
        if let Some(d) = self.at_corner(q, v, &foot) {
            return Ok(d);
        }
        if foot.span.straight {
            return Ok(self.straight(q, &foot));
        }
        let n = match normal {
            Normal::Found => foot.normal,
            Normal::Exact => self.gradient(v, &foot)?,
        };
        let part = |c: usize| T::from_f64(n[c]) * (q[c] - T::from_f64(v[c]));
        Ok(T::from_f64(foot.distance) + (part(0) + part(1)))
    }

    fn nearest(&self, q: [f64; 2]) -> Result<Option<Nearest>, EvalError> {
        Ok(self.foot(q)?.map(|foot| Nearest {
            distance: foot.distance,
            side: foot.side,
            normal: foot.normal,
        }))
    }
}

/// A profile's region of either kind, for a shape whose own work at a point outweighs
/// telling them apart there.
pub(crate) enum Bounded<'g> {
    /// A polygon's.
    Edges(Edges<'g, false>),
    /// A curve's.
    Spans(Spans<'g>),
}

impl<'g> Bounded<'g> {
    /// The region `profile`, a node's of `graph`, bounds.
    ///
    /// # Errors
    ///
    /// Those of [`curve::of`], [`curve::orientation`] and [`Spans::new`].
    pub(crate) fn new(graph: &'g Graph, profile: &'g Profile) -> Result<Self, EvalError> {
        Ok(match profile {
            Profile::Polygon(polygon) => Self::Edges(Edges(polygon)),
            Profile::Curve(c) => {
                let curve = curve::of(graph, *c)?;
                Self::Spans(Spans::new(curve, curve::orientation(curve)?, false)?)
            }
        })
    }

    /// The farthest any of its points lies from the origin, its control points for a curve.
    pub(crate) fn reach(&self) -> f64 {
        let points = match self {
            Self::Edges(edges) => edges.0,
            Self::Spans(spans) => spans.curve.points(),
        };
        points.iter().map(|[a, b]| a.hypot(*b)).fold(0.0, f64::max)
    }
}

impl Region for Bounded<'_> {
    fn searched(&self) -> bool {
        match self {
            Self::Edges(edges) => edges.searched(),
            Self::Spans(spans) => spans.searched(),
        }
    }

    fn sides(&self) -> usize {
        match self {
            Self::Edges(edges) => edges.sides(),
            Self::Spans(spans) => spans.sides(),
        }
    }

    fn distance(&self, q: [f64; 2]) -> Result<f64, EvalError> {
        match self {
            Self::Edges(edges) => edges.distance(q),
            Self::Spans(spans) => spans.distance(q),
        }
    }

    fn distance_in<T: Scalar>(
        &self,
        q: [T; 2],
        v: [f64; 2],
        normal: Normal,
    ) -> Result<T, EvalError> {
        match self {
            Self::Edges(edges) => edges.distance_in(q, v, normal),
            Self::Spans(spans) => spans.distance_in(q, v, normal),
        }
    }

    fn nearest(&self, q: [f64; 2]) -> Result<Option<Nearest>, EvalError> {
        match self {
            Self::Edges(edges) => edges.nearest(q),
            Self::Spans(spans) => spans.nearest(q),
        }
    }
}
