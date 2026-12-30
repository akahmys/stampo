//! The point nearest a given one along a path on a map or a ruled surface, whose distance's
//! slope is no polynomial, none missed (ADR-0012): by a lower bound of the distance over each
//! piece of the parameter, a piece that cannot hold a nearer point left out and any other
//! halved.
//!
//! The parameter is cut into cells, on each of which a path moves no faster than `speed` and
//! bends no harder than `bend`, its second derivative's length. The squared distance from p to
//! the ruling at t is φ(t) = min over s of |S(s, t) − p|², and for the s nearest at any t, φ
//! there is F(s, t) while φ ≤ F(s, ·) elsewhere. So, on a piece from a to b, h = b − a:
//!
//! - √φ ≥ (√φ(a) + √φ(b) − speed·h)/2;
//! - F_tt = 2 (|S_t|² + (S − p)·S_tt) ≤ K = 2 (speed² + r·bend), r the farthest S(s, ·) gets
//!   from p on the piece, the best distance and speed·h at most where φ is under the best: so
//!   there φ(t) ≥ the chord of φ(a) and φ(b) less K (t − a)(b − t)/2.
//!
//! A path alone is a surface whose rulings have no length.

use stampo_param::internal::{Spline, bezier};
use stampo_param::{Curve, Curve3d};

use crate::curve::{self, Side};
use crate::error::EvalError;
use crate::map::Meridional;
use crate::piece::Hull;
use crate::surface::foot;
use crate::vector::{dot, sub};

/// The most pieces halved for one point.
const MOST_HALVED: u32 = 1 << 23;

/// The most cells a path is cut into: these, and as many a span.
const MOST_CELLS: usize = 256;
const CELLS_A_SPAN: usize = 16;

/// A cell is cut while it bends by more than this of its speed over its width.
const TURN: f64 = 0.5;

/// The length, over the shape's size, under which a cell is cut no further: one that turns
/// smoothly, and one across a meridian's corner.
const SHORT: f64 = 1e-6;
const SHORT_AT_CORNER: f64 = 1e-9;

/// How much farther than the nearest a point found may be, over the shape's size.
const WITHIN: f64 = 1e-10;

/// The most the bounds' own rounding takes off them, a few operations'.
const ROUNDED_UP: f64 = 1.0 + 1e-12;

/// Two unit tangents no farther apart than this are one: a meridian is smooth there.
const SMOOTH: f64 = 1e-12;

/// The most steps that bracket a turn of the slope, and that close the bracket.
const BRACKETING: u32 = 60;
const CLOSING: u32 = 80;

/// A piece of a path's parameter, and the most the path moves and bends on it: `bend` is
/// infinite across a corner of the meridian.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cell {
    from: f64,
    to: f64,
    speed: f64,
    bend: f64,
}

/// A rational polynomial on a piece of the parameter: its homogeneous Bernstein rows.
#[derive(Debug, Clone)]
struct Arc {
    from: f64,
    to: f64,
    degree: f64,
    rows: Vec<[f64; 4]>,
}

/// What an arc's rows bound: its box, its speed, its bend and its first coordinate's speed.
struct Bounds {
    lo: [f64; 3],
    hi: [f64; 3],
    speed: f64,
    bend: f64,
    first: f64,
}

/// The point a homogeneous row is of.
fn place(r: &[f64; 4]) -> [f64; 3] {
    [r[0] / r[3], r[1] / r[3], r[2] / r[3]]
}

/// The rows' differences.
fn differences(rows: &[[f64; 4]]) -> Vec<[f64; 4]> {
    rows.windows(2).map(|w| core::array::from_fn(|c| w[1][c] - w[0][c])).collect()
}

/// The greatest `f` gives of the rows, 0 for none.
fn most(rows: &[[f64; 4]], f: impl Fn(&[f64; 4]) -> f64) -> f64 {
    rows.iter().map(f).fold(0.0, f64::max)
}

/// The longest side of the box of `points`.
fn extent<const D: usize>(points: &[[f64; D]]) -> f64 {
    let Hull([lo, hi]) = Hull::of(points.iter().copied());
    (0..D).map(|c| hi[c] - lo[c]).fold(0.0, f64::max)
}

impl Arc {
    /// The halves, by de Casteljau's algorithm.
    fn halved(&self) -> [Self; 2] {
        let (mut left, mut right) = (Vec::new(), Vec::new());
        let mut rows = self.rows.clone();
        while let (Some(first), Some(last)) = (rows.first(), rows.last()) {
            left.push(*first);
            right.push(*last);
            rows = rows
                .windows(2)
                .map(|w| core::array::from_fn(|c| 0.5 * (w[0][c] + w[1][c])))
                .collect();
        }
        right.reverse();
        let mid = 0.5 * (self.from + self.to);
        [
            Self { from: self.from, to: mid, degree: self.degree, rows: left },
            Self { from: mid, to: self.to, degree: self.degree, rows: right },
        ]
    }

    /// The curve is C = A/w, so that C′ = (A′ − C·w′)/w and C″ = (A″ − C·w″ − 2C′·w′)/w; a
    /// polynomial lies in its Bernstein rows' hull, and its derivatives' rows are their
    /// differences. A is taken about the box's middle, where C is no longer than the box.
    fn bounds(&self) -> Bounds {
        let Hull([lo, hi]) = Hull::of(self.rows.iter().map(place));
        let o: [f64; 3] = core::array::from_fn(|c| 0.5 * (lo[c] + hi[c]));
        let long = |r: &[f64; 4]| (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
        let about: Vec<[f64; 4]> = self
            .rows
            .iter()
            .map(|r| [r[0] - o[0] * r[3], r[1] - o[1] * r[3], r[2] - o[2] * r[3], r[3]])
            .collect();
        let radius = most(&about, |r| long(r) / r[3]);
        let heavy = most(&self.rows, |r| r[3]);
        let least = self.rows.iter().map(|r| r[3]).fold(f64::INFINITY, f64::min);
        // The differences' rounding, a few operations of the rows' own sizes; weights all one
        // number have none.
        let size = most(&self.rows, |r| (0..3).map(|c| r[c].abs() + o[c].abs() * r[3]).sum());
        let e = 16.0 * f64::EPSILON * size;
        let of_weight = if heavy > least { 16.0 * f64::EPSILON * heavy } else { 0.0 };
        let weight = |r: &[f64; 4]| r[3].abs();
        let h = self.to - self.from;
        let (once, twice) = (self.degree / h, self.degree * (self.degree - 1.0) / h / h);
        let first = differences(&about);
        let second = differences(&first);
        let w1 = once * (most(&first, weight) + of_weight);
        let w2 = twice * (most(&second, weight) + of_weight);
        let speed = (once * (most(&first, long) + e) + radius * w1) / least * ROUNDED_UP;
        let bend = twice * (most(&second, long) + e) + radius * w2 + 2.0 * speed * w1;
        let half = 0.5 * (hi[0] - lo[0]);
        let across = once * (most(&first, |r| r[0].abs()) + e) + half * w1;
        // A coordinate that stays has no speed, not its rounding's.
        let first = if half > 0.0 { across / least * ROUNDED_UP } else { 0.0 };
        Bounds { lo, hi, speed, bend: bend / least * ROUNDED_UP, first }
    }

    const fn cell(&self, speed: f64, bend: f64) -> Cell {
        Cell { from: self.from, to: self.to, speed, bend }
    }
}

/// A curve's spans, and the stretches before its first span and past its last, where it stands
/// still.
struct Spans {
    arcs: Vec<Arc>,
    still: Vec<Cell>,
}

impl Spans {
    /// Those of the curve of `degree`; none where the parts do not fit together.
    fn of<const D: usize>(
        (degree, knots): (u32, &[f64]),
        (points, weights): (&[[f64; D]], &[f64]),
    ) -> Option<Self> {
        let first = usize::try_from(degree).ok()?;
        let row = |i: usize| -> Option<[f64; 4]> {
            let (q, w) = (points.get(i)?, *weights.get(i)?);
            let part = |c: usize| if c < D { w * q[c] } else { 0.0 };
            Some([part(0), part(1), part(2), w])
        };
        let mut arcs = Vec::new();
        for k in first..points.len() {
            let [from, to] = [*knots.get(k)?, *knots.get(k + 1)?];
            if from < to {
                let spline = Spline { degree, knots, count: points.len(), row };
                let rows = bezier(&spline, k, [from, to])?;
                arcs.push(Arc { from, to, degree: f64::from(degree), rows });
            }
        }
        let ends =
            [(*knots.first()?, *knots.get(first)?), (*knots.get(points.len())?, *knots.last()?)];
        let still = ends
            .into_iter()
            .filter(|(from, to)| from < to)
            .map(|(from, to)| Cell { from, to, speed: 0.0, bend: 0.0 })
            .collect();
        Some(Self { arcs, still })
    }

    /// The cells, each bounded by `bounded`: the arcs halved, the longest first and one across a
    /// corner before any, until each turns little or is short; those left at the most there may
    /// be, as they are, their bounds as true but looser.
    fn cells(self, size: f64, bounded: impl Fn(&Arc) -> Cell) -> Vec<Cell> {
        let at_most = CELLS_A_SPAN * self.arcs.len() + MOST_CELLS;
        let (mut out, mut left) = (self.still, Vec::new());
        let mut made = self.arcs;
        loop {
            for arc in made {
                let cell = bounded(&arc);
                if cell.is_fine(size) { out.push(cell) } else { left.push((arc, cell)) }
            }
            if left.len() + out.len() >= at_most {
                break;
            }
            let longest = left.iter().enumerate().max_by(|(_, (_, a)), (_, (_, b))| {
                let corner = |c: &Cell| !c.bend.is_finite();
                corner(a).cmp(&corner(b)).then(a.length().total_cmp(&b.length()))
            });
            let Some((k, _)) = longest else { break };
            made = left.swap_remove(k).0.halved().into();
        }
        out.extend(left.into_iter().map(|(_, cell)| cell));
        out.sort_by(|a, b| a.from.total_cmp(&b.from));
        out
    }
}

impl Cell {
    /// The most the path goes over the cell.
    fn length(&self) -> f64 {
        self.speed * (self.to - self.from)
    }

    /// Whether the cell needs no cutting, on a shape of `size`.
    fn is_fine(&self, size: f64) -> bool {
        let short = if self.bend.is_finite() { SHORT } else { SHORT_AT_CORNER };
        self.bend * (self.to - self.from) <= TURN * self.speed || self.length() <= short * size
    }

    /// The cell of the same path by the parameter that runs from 0 to 1 as its own does over
    /// `width` from `start`.
    fn scaled(&self, start: f64, width: f64) -> Self {
        let t = |k: f64| ((k - start) / width).clamp(0.0, 1.0);
        let (speed, bend) = (self.speed * width, self.bend * width * width);
        Self { from: t(self.from), to: t(self.to), speed, bend }
    }
}

/// The cells of a curve in space; none where its parts do not fit together.
pub(crate) fn of_3d(curve: &Curve3d) -> Option<Vec<Cell>> {
    let spans = Spans::of((curve.degree(), curve.knots()), (curve.points(), curve.weights()))?;
    Some(spans.cells(extent(curve.points()), |arc| {
        let b = arc.bounds();
        arc.cell(b.speed, b.bend)
    }))
}

/// A piece of a meridian by m′, its greatest radius and curvature.
struct Stretch {
    from: f64,
    to: f64,
    rho: f64,
    curvature: f64,
}

/// What a map's meridian bounds of a path on it.
struct Bent {
    stretches: Vec<Stretch>,
    /// Where the meridian turns at a corner, and its ends, past which a point stays, in m′.
    corners: Vec<f64>,
    length: f64,
    size: f64,
}

impl Bent {
    /// That of `map`'s meridian.
    fn of(map: &Meridional<'_>) -> Result<Self, EvalError> {
        let meridian = map.meridian();
        let spans = Spans::of(
            (meridian.degree(), meridian.knots()),
            (meridian.points(), meridian.weights()),
        )
        .ok_or(EvalError::InvalidCurve)?;
        let mut corners = vec![0.0, map.length()];
        for arc in spans.arcs.iter().skip(1) {
            let unit = |side: Side| -> Result<[f64; 2], EvalError> {
                let [x, y]: [f64; 2] = curve::tangent(meridian, arc.from, side)?;
                Ok([x / x.hypot(y), y / x.hypot(y)])
            };
            let (a, b) = (unit(Side::Before)?, unit(Side::After)?);
            let apart = (a[0] - b[0]).hypot(a[1] - b[1]);
            // Not a number where a tangent vanishes, which may turn anyhow.
            if apart.is_nan() || apart > SMOOTH {
                corners.push(map.coordinate(arc.from)?);
            }
        }
        let size = extent(meridian.points());
        let stretches = Self::stretches(map, spans.arcs, size)?;
        Ok(Self { stretches, corners, length: map.length(), size })
    }

    /// The meridian's `arcs`, halved until each one's speed is within a factor of two or it is
    /// short: a curvature is no more than |C″|/|C′|².
    fn stretches(
        map: &Meridional<'_>,
        arcs: Vec<Arc>,
        size: f64,
    ) -> Result<Vec<Stretch>, EvalError> {
        let (mut left, mut out) = (arcs, Vec::new());
        let at_most = left.len() + MOST_CELLS;
        while let Some(arc) = left.pop() {
            let (b, h) = (arc.bounds(), arc.to - arc.from);
            let ends = [arc.rows.first(), arc.rows.last()].map(|r| r.map_or([0.0; 3], place));
            let chord = sub(ends[1], ends[0]);
            // The speed is the chord's mean somewhere, in each direction, and turns by bend·h.
            let slowest = dot(chord, chord).sqrt() / h - b.bend * h;
            if slowest < 0.5 * b.speed
                && b.speed * h > SHORT * size
                && left.len() + out.len() < at_most
            {
                left.extend(arc.halved());
                continue;
            }
            let curvature = if b.bend <= 0.0 {
                0.0
            } else if slowest > 0.0 {
                b.bend / slowest / slowest
            } else {
                f64::INFINITY
            };
            let (from, to) = (map.coordinate(arc.from)?, map.coordinate(arc.to)?);
            out.push(Stretch { from, to, rho: b.hi[0], curvature });
        }
        Ok(out)
    }

    /// The greatest radius and curvature of the meridian from m′ of `lo` to `hi`: the curvature
    /// infinite where a corner lies between.
    fn over(&self, [lo, hi]: [f64; 2]) -> (f64, f64) {
        let little = 1e-13 * self.length;
        let [from, to] = [lo, hi].map(|m| m.clamp(0.0, self.length));
        let (mut rho, mut curvature) = (0.0_f64, 0.0_f64);
        for s in self.stretches.iter().filter(|s| s.from <= to + little && s.to >= from - little) {
            rho = rho.max(s.rho);
            // One that only ends here bends nothing here, but for a path that stays here.
            if (s.from < to - little && s.to > from + little) || to - from <= 2.0 * little {
                curvature = curvature.max(s.curvature);
            }
        }
        if self.corners.iter().any(|m| lo + little < *m && *m < hi - little) {
            curvature = f64::INFINITY;
        }
        (rho, curvature)
    }

    /// The cell of a path on the map over `arc` of its curve (m′, θ). The map scales both
    /// directions by ρ, so the path's speed is ρ·|c′|; its second derivative is ρ·c″ turned
    /// into space, a vector no longer than ρ·|c′|², and the meridian's own curvature κ's,
    /// κ·ρ²·m′ₜ².
    fn cell(&self, arc: &Arc) -> Cell {
        let mut b = arc.bounds();
        // Past the meridian's end the point turns about the axis alone.
        if b.lo[0] >= self.length || b.hi[0] <= 0.0 {
            let rows = arc.rows.iter().map(|r| [b.lo[0] * r[3], r[1], r[2], r[3]]).collect();
            b = Arc { rows, ..*arc }.bounds();
        }
        let (rho, curvature) = self.over([b.lo[0], b.hi[0]]);
        let along = rho * b.first;
        let own = if along > 0.0 { curvature * along * along } else { 0.0 };
        let bend = rho * (b.bend + b.speed * b.speed) + own;
        arc.cell(rho * b.speed * ROUNDED_UP, bend * ROUNDED_UP)
    }
}

/// The cells of the path `on` makes, in (m′, θ), on `map`.
///
/// # Errors
///
/// [`EvalError::InvalidCurve`] where a curve's parts do not fit together; those of
/// [`Meridional::coordinate`].
pub(crate) fn on_map(map: &Meridional<'_>, on: &Curve) -> Result<Vec<Cell>, EvalError> {
    let bent = Bent::of(map)?;
    let spans = Spans::of((on.degree(), on.knots()), (on.points(), on.weights()))
        .ok_or(EvalError::InvalidCurve)?;
    Ok(spans.cells(bent.size, |arc| bent.cell(arc)))
}

/// Two paths' cells over the one parameter from 0 to 1, on each the greater speed and bend: a
/// ruling's point moves between its ends'.
pub(crate) fn both(a: &[Cell], b: &[Cell]) -> Vec<Cell> {
    let [a, b] = [a, b].map(|cells| {
        let (start, end) =
            (cells.first().map_or(0.0, |c| c.from), cells.last().map_or(1.0, |c| c.to));
        cells.iter().map(|c| c.scaled(start, end - start)).collect::<Vec<_>>()
    });
    let mut breaks: Vec<f64> = a.iter().chain(&b).flat_map(|c| [c.from, c.to]).collect();
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| a.total_cmp(b).is_eq());
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::with_capacity(breaks.len());
    for w in breaks.windows(2) {
        let [from, to] = [w[0], w[1]];
        let past = |cells: &[Cell], k: usize| k + 1 < cells.len() && cells[k].to <= from;
        while past(&a, i) {
            i += 1;
        }
        while past(&b, j) {
            j += 1;
        }
        let (speed, bend) = (a[i].speed.max(b[j].speed), a[i].bend.max(b[j].bend));
        out.push(Cell { from, to, speed, bend });
    }
    out
}

/// The cells of a path or of two, ready to be asked.
#[derive(Debug, Clone)]
pub(crate) struct Ready {
    cells: Vec<Cell>,
    /// The ruling at each cell's start, and at the last one's end.
    rulings: Vec<[[f64; 3]; 2]>,
    /// The longest side of the rulings' box, and their greatest coordinate.
    size: f64,
    far: f64,
}

/// A function of the parameter: the squared distance, or its slope.
pub(crate) trait By: Fn(f64) -> Result<f64, EvalError> {}

impl<F: Fn(f64) -> Result<f64, EvalError>> By for F {}

/// A piece of a cell, and the squared distance at its ends.
#[derive(Debug, Clone, Copy)]
struct Piece {
    from: f64,
    to: f64,
    at_from: f64,
    at_to: f64,
}

impl Piece {
    /// Whether no point of the piece, of `cell`, is nearer than `target`, where a point that is
    /// nearer than that is no farther than `target` and `cell`'s speed over the piece allow.
    fn beyond(&self, cell: &Cell, target: f64) -> bool {
        if target <= 0.0 {
            return true;
        }
        let (h, a, b) = (self.to - self.from, self.at_from, self.at_to);
        let step = cell.speed * h;
        if 0.5 * (a.sqrt() + b.sqrt() - step) >= target {
            return true;
        }
        if !cell.bend.is_finite() {
            return false;
        }
        // The chord less k·x(1 − x)/2, over x = (t − a)/h from 0 to 1.
        let k = 2.0 * (step * step + (target + step) * cell.bend * h * h);
        let x = if k > 0.0 {
            (0.5 - (b - a) / k).clamp(0.0, 1.0)
        } else if b < a {
            1.0
        } else {
            0.0
        };
        a + (b - a) * x - 0.5 * k * x * (1.0 - x) >= target * target
    }
}

impl Ready {
    /// `cells`, of the paths whose ruling at a parameter `at` gives.
    ///
    /// # Errors
    ///
    /// Those of `at`; [`EvalError::InvalidCurve`] for no cells.
    pub(crate) fn new(
        cells: Vec<Cell>,
        at: impl Fn(f64) -> Result<[[f64; 3]; 2], EvalError>,
    ) -> Result<Self, EvalError> {
        let end = cells.last().ok_or(EvalError::InvalidCurve)?.to;
        let rulings =
            cells.iter().map(|c| c.from).chain([end]).map(at).collect::<Result<Vec<_>, _>>()?;
        let points: Vec<[f64; 3]> = rulings.iter().flatten().copied().collect();
        let far = points.iter().flatten().fold(0.0_f64, |m, c| m.max(c.abs()));
        Ok(Self { cells, rulings, size: extent(&points), far })
    }

    /// The parameter where the point nearest `p` is, and its squared distance: `squared` gives
    /// it by the parameter, and `slope` its derivative.
    ///
    /// # Errors
    ///
    /// Those of `squared` and `slope`; [`EvalError::NotConverged`] past [`MOST_HALVED`] pieces.
    pub(crate) fn nearest(
        &self,
        p: [f64; 3],
        squared: &impl By,
        slope: &impl By,
    ) -> Result<(f64, f64), EvalError> {
        self.nearest_within(MOST_HALVED, p, squared, slope)
    }

    /// [`Ready::nearest`], halving `at_most` pieces.
    fn nearest_within(
        &self,
        at_most: u32,
        p: [f64; 3],
        squared: &impl By,
        slope: &impl By,
    ) -> Result<(f64, f64), EvalError> {
        let values: Vec<f64> = self.rulings.iter().map(|[a, b]| foot(p, *a, *b).2).collect();
        let (mut best, beside) = self.first(&values);
        best.narrow(beside, squared, slope)?;
        let far = p.iter().fold(self.far, |m, c| m.max(c.abs()));
        let slack = WITHIN * self.size + 32.0 * f64::EPSILON * far;
        let (mut halved, mut left) = (0_u32, Vec::new());
        for (cell, ends) in self.cells.iter().zip(values.windows(2)) {
            left.push(Piece { from: cell.from, to: cell.to, at_from: ends[0], at_to: ends[1] });
            while let Some(piece) = left.pop() {
                let t = 0.5 * (piece.from + piece.to);
                if piece.beyond(cell, best.least.sqrt() - slack) || t <= piece.from || t >= piece.to
                {
                    continue;
                }
                if halved >= at_most {
                    return Err(EvalError::NotConverged { steps: at_most });
                }
                halved += 1;
                let at = squared(t)?;
                if at.sqrt() < best.least.sqrt() - slack {
                    best = Best { at: t, least: at };
                    best.narrow([piece.from, piece.to], squared, slope)?;
                }
                // The half by the nearer end first: what it finds may leave the other out.
                let halves =
                    [Piece { to: t, at_to: at, ..piece }, Piece { from: t, at_from: at, ..piece }];
                let [first, then] = if piece.at_from < piece.at_to { [0, 1] } else { [1, 0] };
                left.extend([halves[then], halves[first]]);
            }
        }
        Ok((best.at, best.least))
    }

    /// The nearest of the cells' ends, whose squared distances are `values`, and the ends either
    /// side of it.
    fn first(&self, values: &[f64]) -> (Best, [f64; 2]) {
        let (mut k, mut least) = (0, f64::INFINITY);
        for (i, v) in values.iter().enumerate() {
            if *v < least {
                (k, least) = (i, *v);
            }
        }
        let last = self.cells.last().map_or(0.0, |c| c.to);
        let at = |k: usize| self.cells.get(k).map_or(last, |c| c.from);
        (Best { at: at(k), least }, [at(k.saturating_sub(1)), at(k + 1)])
    }
}

/// The nearest found: its parameter and squared distance.
struct Best {
    at: f64,
    least: f64,
}

impl Best {
    /// The least about `at`, no farther than `ends`: where the slope turns from falling to
    /// rising, on whichever side the distance falls away from `at`. The distance is flat at its
    /// least, and its slope is not, so that this places it within a rounding of the parameter.
    fn narrow(
        &mut self,
        ends: [f64; 2],
        squared: &impl By,
        slope: &impl By,
    ) -> Result<(), EvalError> {
        let from = self.at;
        for end in ends {
            // x runs from 0 at `from` to 1 at `end`.
            let t = |x: f64| from + x * (end - from);
            let rate = |x: f64| Ok((end - from) * slope(t(x))?);
            let Some(bracket) = bracket(self.least, &|x| squared(t(x)), &rate)? else { continue };
            let rounding = 4.0 * f64::EPSILON * from.abs().max(end.abs());
            let at = t(zero(bracket, rounding / (end - from).abs(), &rate)?);
            let found = squared(at)?;
            // No farther, but for the rounding of a squared distance flat at its least.
            if found <= self.least + 1e3 * f64::EPSILON * self.least {
                (self.at, self.least) = (at, found);
            }
        }
        Ok(())
    }
}

/// A bracket of `rate`'s turn from falling to rising: its ends and the rates there.
type Bracket = [(f64, f64); 2];

/// A bracket between 0, where `f` is `value`, and 1 of a turn of its derivative `rate` from
/// falling to rising; none where `f` does not fall away from 0. Where the rate turns nowhere,
/// at a corner, both of its ends are by the least.
fn bracket(mut value: f64, f: &impl By, rate: &impl By) -> Result<Option<Bracket>, EvalError> {
    let (mut a, mut b) = (1e-9, 1.0 - 1e-9);
    let mut falling = rate(a)?;
    if falling.is_nan() || falling >= 0.0 {
        return Ok(None);
    }
    let mut rising = rate(b)?;
    for _ in 0..BRACKETING {
        if rising > 0.0 {
            break;
        }
        let c = 0.5 * (a + b);
        let (at, found) = (rate(c)?, f(c)?);
        if at < 0.0 && found <= value {
            (a, falling, value) = (c, at, found);
        } else {
            (b, rising) = (c, at);
        }
    }
    Ok(Some([(a, falling), (b, rising)]))
}

/// Where `rate` is 0 in the bracket, by the secant kept within it (the Illinois rule), to
/// `width`; its middle where the rate does not turn in it.
fn zero(
    [(mut a, mut falling), (mut b, mut rising)]: Bracket,
    width: f64,
    rate: &impl By,
) -> Result<f64, EvalError> {
    let mut moved = None;
    for _ in 0..CLOSING {
        if rising <= 0.0 || b - a <= width {
            break;
        }
        let secant = (a * rising - b * falling) / (rising - falling);
        let c = if secant > a && secant < b { secant } else { 0.5 * (a + b) };
        let at = rate(c)?;
        if at == 0.0 {
            return Ok(c);
        }
        // Where the same end moves twice, the other's rate is halved, so that it moves too.
        let side = if at < 0.0 { Side::Before } else { Side::After };
        let other = if moved == Some(side) { 0.5 } else { 1.0 };
        moved = Some(side);
        match side {
            Side::Before => (a, falling, rising) = (c, at, other * rising),
            Side::After => (b, rising, falling) = (c, at, other * falling),
        }
    }
    Ok(0.5 * (a + b))
}

#[cfg(test)]
mod tests {
    use stampo_param::{Curve, Curve3d};

    use super::{Cell, Ready, both, of_3d};
    use crate::curve::Side;
    use crate::error::EvalError;
    use crate::path::Path;

    fn long(v: [f64; 3]) -> f64 {
        v.iter().map(|c| c * c).sum::<f64>().sqrt()
    }

    /// `cell`'s bounds hold of `path`'s own tangent, and of its difference over a thousandth of
    /// the cell, at points inside, and between the cell's ends, where a corner inside shows: the
    /// greatest of their parts the path has.
    fn held(path: &Path<'_>, cell: &Cell) -> Result<[f64; 2], EvalError> {
        let h = cell.to - cell.from;
        if cell.speed <= 0.0 {
            // Where the curve stands still, whatever its tangent is said to be.
            let [a, b] = [path.point(cell.from)?, path.point(cell.to)?];
            assert_eq!(a.map(f64::to_bits), b.map(f64::to_bits));
            return Ok([0.0; 2]);
        }
        let change = |(from, before), (to, after)| -> Result<f64, EvalError> {
            let (a, b) = (path.tangent(from, before)?, path.tangent(to, after)?);
            Ok(long([0, 1, 2].map(|c| b[c] - a[c])))
        };
        if cell.bend.is_finite() {
            let turned = change((cell.from, Side::After), (cell.to, Side::Before))?;
            let most = cell.bend * h * (1.0 + 1e-9) + 1e-12 * cell.speed;
            assert!(turned <= most, "{turned} over {cell:?}");
        }
        let mut part = [0.0_f64; 2];
        for k in 0..8 {
            let t = cell.from + h * (f64::from(k) + 0.5) / 8.0;
            let speed = long(path.tangent(t, Side::After)?);
            assert!(speed <= cell.speed * (1.0 + 1e-9), "{speed} at {t} of {cell:?}");
            part[0] = part[0].max(speed / cell.speed);
            if cell.bend.is_finite() {
                let e = 1e-3 * h;
                let bend = change((t - e, Side::After), (t + e, Side::After))? / (2.0 * e);
                assert!(bend <= cell.bend * (1.0 + 1e-3), "{bend} at {t} of {cell:?}");
                part[1] = part[1].max(bend / cell.bend);
            }
        }
        Ok(part)
    }

    /// Every cell's bounds hold; and the cells follow one another from the path's start to its
    /// end, a curve whose knots are not clamped standing still before its first span and past
    /// its last.
    #[test]
    fn a_path_is_no_faster_and_no_more_bent_than_its_cells() -> Result<(), EvalError> {
        let knots = vec![0.0, 0.0, 0.0, 0.0, 0.3, 1.0, 1.0, 1.0, 1.0];
        let weights = [1.0, 30.0, 0.2, 4.0, 1.0];
        let meridian = Curve::new(
            3,
            knots.clone(),
            vec![[1.5, 2.0], [1.9, -0.3], [4.0, -0.7], [6.5, 0.4], [9.0, 0.0]],
            vec![1.0, 0.8, 1.0, 1.3, 1.0],
        );
        let lines = Curve::polyline(vec![[1.5, 0.0], [4.0, 1.7], [6.1, -0.9], [9.0, 0.0]]);
        let flat = vec![[-0.3, 0.0], [0.9, 1.1], [0.4, -0.7], [2.9, 0.2], [1.5, 2.0]];
        let on = Curve::new(3, knots.clone(), flat, weights.to_vec());
        let points =
            vec![[0.0, 0.0, 1.0], [4.0, 1.0, 0.0], [2.0, -5.0, 3.0], [0.1; 3], [7.0, 2.0, 1.0]];
        let space = Curve3d::new(3, knots, points.clone(), weights.to_vec());
        // A meridian of a small arc far from the axis, whose curvature is most of the bend.
        let tight = Curve::new(
            2,
            vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            vec![[6.0, 0.0], [6.5, 0.0], [6.5, 0.5]],
            vec![1.0, 0.5_f64.sqrt(), 1.0],
        );
        let straight = Curve::polyline(vec![[0.0, 0.0], [0.12, 0.01]]);
        let unclamped = (0..9).map(f64::from).collect();
        let open = Curve3d::new(3, unclamped, points, weights.to_vec());
        for path in [
            Path::new(&meridian, &on)?,
            Path::new(&lines, &on)?,
            Path::new(&tight, &straight)?,
            Path::from_curve3d(&space),
            Path::from_curve3d(&open),
        ] {
            let cells = path.cells()?;
            let ends: Vec<_> = cells.iter().map(|c| [c.from.to_bits(), c.to.to_bits()]).collect();
            assert!(ends.windows(2).all(|w| w[0][1] == w[1][0]), "a gap between cells");
            let whole = [ends[0][0], ends[ends.len() - 1][1]];
            assert_eq!(whole, path.domain().map(f64::to_bits));
            let mut most = [0.0_f64; 2];
            for cell in &cells {
                let part = held(&path, cell)?;
                most = [0, 1].map(|k| most[k].max(part[k]));
            }
            // The bounds are not merely great: a bend's on a map is the sum of three parts.
            assert!(most[0] > 0.9 && most[1] > 1.0 / 3.0, "{most:?} of them at most");
        }
        Ok(())
    }

    /// Two paths' cells over the one parameter bound each path by it, whatever its own runs over:
    /// a path's by a parameter from 3 to 13 are those of the same path by one from 0 to 1, its
    /// speed ten times as great and its bend a hundred.
    #[test]
    fn a_path_s_cells_are_its_own_by_any_parameter() -> Result<(), EvalError> {
        let points =
            vec![[0.0, 0.0, 1.0], [4.0, 1.0, 0.0], [2.0, -5.0, 3.0], [0.1; 3], [7.0, 2.0, 1.0]];
        let of = |from: f64, width: f64| {
            let knots = [0.0, 0.0, 0.0, 0.0, 0.25, 1.0, 1.0, 1.0, 1.0].map(|k| from + width * k);
            let curve = Curve3d::new(3, knots.to_vec(), points.clone(), vec![1.0; 5]);
            of_3d(&curve).ok_or(EvalError::InvalidCurve)
        };
        let (own, other) = (of(0.0, 1.0)?, of(3.0, 10.0)?);
        for made in [both(&other, &other), both(&own, &other), both(&other, &own)] {
            assert_eq!(made.len(), own.len());
            for (made, want) in made.iter().zip(&own) {
                let near = |a: f64, b: f64| (a - b).abs() <= 1e-9 * b.abs();
                let place = near(made.from, want.from) && near(made.to, want.to);
                assert!(want.bend > 0.0 && place, "{made:?} of {want:?}");
                assert!(
                    near(made.speed, want.speed) && near(made.bend, want.bend),
                    "{made:?} of {want:?}"
                );
            }
        }
        Ok(())
    }

    /// Past the most pieces it may halve, the search says so and gives no point.
    #[test]
    fn a_search_past_its_most_pieces_says_so() -> Result<(), EvalError> {
        let meridian = Curve::polyline(vec![[1.0, 0.0], [3.0, 1.0]]);
        let on = Curve::polyline(vec![[9.0, 0.0], [9.0, 3.0]]);
        let path = Path::new(&meridian, &on)?;
        let ready = Ready::new(path.cells()?, |t| path.point(t).map(|q| [q, q]))?;
        // As near every point of the arc: no piece can be left out early.
        let squared = |t: f64| Ok(path.point(t)?.iter().map(|c| c * c).sum());
        let slope = |_: f64| Ok(0.0);
        let of = |at_most| ready.nearest_within(at_most, [0.0; 3], &squared, &slope);
        assert_eq!(of(100).err(), Some(EvalError::NotConverged { steps: 100 }));
        assert!(of(super::MOST_HALVED).is_ok());
        Ok(())
    }
}
