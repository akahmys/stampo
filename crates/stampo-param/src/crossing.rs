//! Whether a polygon crosses itself, found by sweeping a line across it (ARCHITECTURE.md
//! §4.1): a profile that does is refused, a polygon's when its node is added and a curve's
//! when its turn is taken, so that no SDF is given a wrong sign and no B-rep a face it lacks.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Unbounded};

/// The polygon's edges, the last from its last vertex to its first.
fn edges(points: &[[f64; 2]]) -> impl Iterator<Item = ([f64; 2], [f64; 2])> + '_ {
    points.iter().copied().zip(points.iter().copied().cycle().skip(1))
}

/// Whether two of the polygon's edges meet other than at the vertex two neighbours share,
/// found by sweeping a line across it (Shamos and Hoey): the edges the line crosses, kept in
/// order up it, change only at their ends, and the leftmost meeting is between two edges
/// next to each other in that order at an end before it, so that only those are tried,
/// with every two edges ending at one point. Neighbours meet elsewhere only by folding back
/// along each other. A polygon of n vertices takes O(n log n) steps: 0.09 s for 100 000
/// vertices all on the line at once, 1.9 s for 1.6 × 10⁶, a curve's samples at most (the dev
/// profile, 2026-12-29). The points are finite, as the graph's checks leave them, of
/// any size: no step passes the largest float ([`scaled`], [`direction`]). A polygon with an
/// edge whose one component is past 10³⁰⁰ times its other may be refused though it does not
/// cross itself, the lesser then taken for zero.
#[must_use]
pub fn crosses(points: &[[f64; 2]]) -> bool {
    let points = &scaled(points);
    // Each edge from its lesser end to its greater, by x and then y.
    let edges: Vec<[[f64; 2]; 2]> = edges(points)
        .map(|(a, b)| if lex(a, b) == Ordering::Greater { [b, a] } else { [a, b] })
        .collect();
    let pair = |i: usize, j: usize| pair(points, &edges, i, j);
    // Each edge's two ends, the start before the end at one point.
    let mut events: Vec<(usize, bool, [f64; 2])> =
        edges.iter().enumerate().flat_map(|(e, &[a, b])| [(e, true, a), (e, false, b)]).collect();
    events.sort_by(|a, b| lex(a.2, b.2));
    let mut line = BTreeSet::new();
    for group in events.chunk_by(|a, b| lex(a.2, b.2) == Ordering::Equal) {
        for (k, a) in group.iter().enumerate() {
            if group.iter().skip(k + 1).any(|b| a.0 != b.0 && pair(a.0, b.0)) {
                return true;
            }
        }
        // Edges ending here are ordered as just before it, those starting as just after.
        let Some(&(_, _, here)) = group.first() else { continue };
        for &(edge, _, _) in group.iter().filter(|(_, start, _)| !start) {
            let key = Key { edges: &edges, edge, at: here, before: true };
            let (below, above) = beside(&line, &key);
            // An edge not found where its order says has changed places with another: they
            // meet, or come within rounding of it.
            if !line.remove(&key) {
                return true;
            }
            if let (Some(below), Some(above)) = (below, above)
                && pair(below, above)
            {
                return true;
            }
        }
        for &(edge, _, _) in group.iter().filter(|(_, start, _)| *start) {
            let key = Key { edges: &edges, edge, at: here, before: false };
            let (below, above) = beside(&line, &key);
            if below.into_iter().chain(above).any(|other| pair(edge, other)) {
                return true;
            }
            line.insert(key);
        }
    }
    false
}

/// The points, a quarter of their size where one is so large that the difference of two may
/// pass the largest float: the sweep asks only on which side of an edge a point lies.
fn scaled(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let large = points.iter().flatten().any(|c| c.abs() > f64::MAX / 4.0);
    let by = if large { 0.25 } else { 1.0 };
    points.iter().map(|p| p.map(|c| c * by)).collect()
}

/// The power of two at or below `length`, not negative; the least normal one for a length
/// below it. A number no larger than the length is divided by it exactly, to below two,
/// unless what is left is below the least normal number.
fn unit(length: f64) -> f64 {
    const EXPONENT: u64 = 0x7ff0_0000_0000_0000;
    f64::from_bits(length.to_bits() & EXPONENT).max(f64::MIN_POSITIVE)
}

/// The way from `a` to `b`, divided by its greater component's [`unit()`]: a product of two
/// such neither passes the largest float nor, of their greater components, falls to zero.
fn direction(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let [x, y] = [b[0] - a[0], b[1] - a[1]];
    let by = unit(x.abs().max(y.abs()));
    [x / by, y / by]
}

/// Whether the polygon's edges `i` and `j`, of `edges` as the sweep orders their ends, meet
/// other than where neighbours do. Edges and points are numbered below the count; one past
/// it, never met, is taken as a crossing, so that the polygon is refused rather than passed.
fn pair(points: &[[f64; 2]], edges: &[[[f64; 2]; 2]], i: usize, j: usize) -> bool {
    let count = points.len();
    let (i, j) = if (j + 1) % count == i { (j, i) } else { (i, j) };
    if (i + 1) % count == j {
        match (points.get(j), points.get(i), points.get((j + 1) % count)) {
            (Some(&a), Some(&b), Some(&c)) => folds(a, b, c),
            _ => true,
        }
    } else {
        match (edges.get(i), edges.get(j)) {
            (Some(&a), Some(&b)) => meet(a, b),
            _ => true,
        }
    }
}

/// The edges next below and next above `key` on the sweep line.
fn beside(line: &BTreeSet<Key<'_>>, key: &Key<'_>) -> (Option<usize>, Option<usize>) {
    let below = line.range(..key).next_back().map(|k| k.edge);
    let above = line.range((Excluded(key), Unbounded)).next().map(|k| k.edge);
    (below, above)
}

/// Points ordered by x, then y.
fn lex(a: [f64; 2], b: [f64; 2]) -> Ordering {
    compare(a[0], b[0]).then(compare(a[1], b[1]))
}

/// Two numbers ordered, the graph's being finite.
fn compare(s: f64, t: f64) -> Ordering {
    s.partial_cmp(&t).unwrap_or(Ordering::Equal)
}

/// An edge on the sweep line, of `edges`, each from its lesser end, with the point the line
/// stood at when the key was made and whether it was ordered just before that point or just
/// after. Two keys are ordered where the later of their points says: the tree compares only
/// the key it is given, made at the line's point, with those it holds, made at points
/// before, so that it orders them where the line stands. That order holds while no two
/// edges on the line meet, the first meeting ending the sweep.
struct Key<'e> {
    edges: &'e [[[f64; 2]; 2]],
    edge: usize,
    at: [f64; 2],
    before: bool,
}

impl Key<'_> {
    /// The edge's height at `at`: at its x, or, on an upright edge, the point's height held
    /// within the edge.
    fn height(&self, edge: usize, at: [f64; 2]) -> f64 {
        // The keys' edges are the sweep's own, so always found.
        let Some(&[[x0, y0], [x1, y1]]) = self.edges.get(edge) else { return f64::NAN };
        let [x, y] = at;
        if x1 - x0 == 0.0 {
            y.clamp(y0, y1)
        } else if x1 - x == 0.0 {
            y1
        } else {
            // Both lengths by their units, so that their product is a float.
            let (across, up) = (unit(x1 - x0), unit((y1 - y0).abs()));
            y0 + ((y1 - y0) / up) * ((x - x0) / across) / ((x1 - x0) / across) * up
        }
    }

    /// The edge's slope, an upright edge's the steepest, as a pair ordered as slopes are and
    /// never past the largest float: whether it is steeper than one, down or up, and the
    /// rise by the run, or, of a steep one, the run by the rise, its sign changed.
    fn slope(&self, edge: usize) -> (i8, f64) {
        let Some(&[[x0, y0], [x1, y1]]) = self.edges.get(edge) else { return (0, f64::NAN) };
        let (run, rise) = (x1 - x0, y1 - y0);
        if rise.abs() <= run {
            (0, rise / run)
        } else {
            (if rise > 0.0 { 1 } else { -1 }, -(run / rise))
        }
    }
}

impl Ord for Key<'_> {
    /// The two edges ordered up the line at the later point: by height, then, where they
    /// meet, by slope, the steeper above after the point and below before it, then by
    /// number.
    fn cmp(&self, other: &Self) -> Ordering {
        let (at, before) = match lex(self.at, other.at) {
            Ordering::Greater => (self.at, self.before),
            Ordering::Less => (other.at, other.before),
            Ordering::Equal => (self.at, self.before && other.before),
        };
        let (a, b) = (self.edge, other.edge);
        let ((steep, of), (other_steep, other_of)) = (self.slope(a), self.slope(b));
        let slopes = steep.cmp(&other_steep).then(compare(of, other_of));
        let slopes = if before { slopes.reverse() } else { slopes };
        compare(self.height(a, at), self.height(b, at)).then(slopes).then(a.cmp(&b))
    }
}

impl PartialOrd for Key<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Key<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.edge == other.edge
    }
}

impl Eq for Key<'_> {}

/// Whether the edges from `shared` to `u` and to `v` overlap: on one line, on one side.
fn folds(shared: [f64; 2], u: [f64; 2], v: [f64; 2]) -> bool {
    let ([ux, uy], [vx, vy]) = (direction(shared, u), direction(shared, v));
    turn(shared, u, v) == 0.0 && ux * vx + uy * vy > 0.0
}

/// Whether the segments meet, at a point inside both or at an end of either.
fn meet([a, b]: [[f64; 2]; 2], [c, d]: [[f64; 2]; 2]) -> bool {
    let sides = [turn(c, d, a), turn(c, d, b), turn(a, b, c), turn(a, b, d)];
    let apart = |s: f64, t: f64| (s < 0.0 && t > 0.0) || (s > 0.0 && t < 0.0);
    if apart(sides[0], sides[1]) && apart(sides[2], sides[3]) {
        return true;
    }
    [(sides[0], [c, d], a), (sides[1], [c, d], b), (sides[2], [a, b], c), (sides[3], [a, b], d)]
        .iter()
        .any(|&(side, segment, p)| side == 0.0 && between(segment, p))
}

/// The turn from `a` to `b` to `p`, by their [`direction`]s from `a`: positive when `p` lies
/// to the left of `a` to `b`, zero on its line.
fn turn(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    let ([bx, by], [px, py]) = (direction(a, b), direction(a, p));
    bx * py - by * px
}

/// Whether `p`, on the segment's line, lies within its box, so on the segment.
fn between([a, b]: [[f64; 2]; 2], p: [f64; 2]) -> bool {
    a.iter().zip(b).zip(p).all(|((a, b), p)| a.min(b) <= p && p <= a.max(b))
}

#[cfg(test)]
mod tests {
    use super::{crosses, folds, meet, unit};

    /// Asserts that the sweep answers `expected` for `points`, and for them at a size whose
    /// differences pass the largest float, one whose products do, one whose products are zero
    /// and one below the least normal number: each a power of two, so that every size of
    /// these grids' points is exact and the answer one.
    fn assert_at_every_size(points: &[[f64; 2]], expected: bool) {
        assert_eq!(crosses(points), expected, "the sweep disagrees on {points:?}");
        let widest = points.iter().flatten().fold(1.0_f64, |m, c| m.max(c.abs()));
        let largest = unit(f64::MAX) / unit(widest);
        // About zero and twice as wide: differences past the largest float, no point past it.
        let about: Vec<[f64; 2]> = points.iter().map(|p| p.map(|c| 2.0 * c - widest)).collect();
        for (points, size) in [
            (&about[..], largest),
            (points, largest),
            (points, 2.0_f64.powi(700)),
            (points, 2.0_f64.powi(-700)),
            (points, 2.0_f64.powi(-1022) * 2.0_f64.powi(-40)),
        ] {
            let sized: Vec<[f64; 2]> = points.iter().map(|p| p.map(|c| c * size)).collect();
            assert!(sized.iter().flatten().all(|c| c.is_finite()), "past the largest float");
            assert_eq!(crosses(&sized), expected, "the sweep disagrees on {points:?} × {size:e}");
        }
    }

    /// Whether an edge is of length zero, its ends the same bits.
    fn repeats(points: &[[f64; 2]]) -> bool {
        let bits = |p: [f64; 2]| p.map(f64::to_bits);
        (0..points.len()).any(|k| bits(points[k]) == bits(points[(k + 1) % points.len()]))
    }

    /// Every two edges tried: what the sweep must agree with.
    fn crosses_by_pairs(points: &[[f64; 2]]) -> bool {
        let count = points.len();
        let edge = |k: usize| [points[k], points[(k + 1) % count]];
        (0..count).any(|i| {
            (i + 1..count).any(|j| {
                if j == i + 1 {
                    folds(points[j], points[i], points[(j + 1) % count])
                } else if i == 0 && j == count - 1 {
                    folds(points[0], points[1], points[count - 1])
                } else {
                    meet(edge(i), edge(j))
                }
            })
        })
    }

    /// The sweep agrees with every pair tried on 20 000 polygons of 3 to 12 vertices on a
    /// grid of 5 × 5 points, a pseudo-random sequence of its own, so that edges upright,
    /// along one line, through another's vertex and folding back are common; edges of length
    /// zero, which the graph refuses, are left out.
    #[test]
    fn the_sweep_finds_what_every_pair_finds() {
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let (mut found, mut tried) = (0, 0);
        while tried < 20_000 {
            let count = 3 + next(10);
            let points: Vec<[f64; 2]> = (0..count)
                .map(|_| [0, 0].map(|_: i32| f64::from(u8::try_from(next(5)).unwrap_or(0))))
                .collect();
            if repeats(&points) {
                continue;
            }
            tried += 1;
            let expected = crosses_by_pairs(&points);
            assert_at_every_size(&points, expected);
            found += usize::from(!expected);
        }
        assert!(found > 1000, "only {found} polygons do not cross: too few to test the sweep");
    }

    /// The sweep agrees with every pair tried on 5000 polygons of 3 to 40 vertices on a grid
    /// of 9 × 9 points ordered by their angle about a point off the grid, star-shaped and so
    /// mostly not crossing, many edges on the sweep line at once; every other one with two
    /// vertices swapped.
    #[test]
    fn the_sweep_finds_what_every_pair_finds_on_long_polygons() {
        let mut state: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let mut found = 0;
        for k in 0..5000 {
            let count = 3 + next(38);
            let mut points: Vec<[f64; 2]> = (0..count)
                .map(|_| [0, 0].map(|_: i32| f64::from(u8::try_from(next(9)).unwrap_or(0))))
                .collect();
            let angle = |p: &[f64; 2]| (p[1] - 4.3).atan2(p[0] - 4.1);
            points.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
            points.dedup();
            if points.len() < 3 {
                continue;
            }
            if k % 2 == 1 {
                let len = u64::try_from(points.len()).unwrap_or(u64::MAX);
                let (i, j) = (next(len), next(len));
                points.swap(usize::try_from(i).unwrap_or(0), usize::try_from(j).unwrap_or(0));
            }
            if repeats(&points) {
                continue;
            }
            let expected = crosses_by_pairs(&points);
            assert_at_every_size(&points, expected);
            found += usize::from(!expected);
        }
        assert!(found > 1000, "only {found} polygons do not cross: too few to test the sweep");
    }

    /// The one crossing of two edges a removal brings together, nothing put between them
    /// after, is found: the edge from (0, 0) to (9, 2) and the edge from (10, 0) to (0, 2),
    /// apart on the line until the two between them end at (2, 1), the lower of the two
    /// leaving it first, at (9, 2), still in its place on the line.
    #[test]
    fn a_crossing_a_removal_brings_together_is_found() {
        let points = [
            [0.0, 0.0],
            [9.0, 2.0],
            [12.0, 1.0],
            [10.0, 0.0],
            [0.0, 2.0],
            [-2.0, 3.0],
            [-1.0, 1.0],
            [2.0, 1.0],
        ];
        assert!(crosses_by_pairs(&points), "the polygon does not cross itself");
        assert!(crosses(&points), "the sweep misses the crossing");
    }

    /// The sweep agrees with every pair tried on 5000 combs of 5 to 40 pointed teeth, each
    /// tooth from the spine at x = 1 between y = 2k and 2k + 1 to a tip at x from 3 to 12, so
    /// that up to 80 edges lie on the sweep line at once, more than one node of its tree
    /// holds, and two edges end at each tip; every other comb with one tip moved anywhere
    /// on the grid of halves, which may cross; every other two run backwards, so that the
    /// upper edge at a tip is the first of the two.
    #[test]
    fn the_sweep_finds_what_every_pair_finds_on_combs() {
        let mut state: u64 = 0x1405_7b7e_f767_814f;
        let mut next = |n: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let half = |n: u64| f64::from(u32::try_from(n).unwrap_or(0)) / 2.0;
        let (mut found, mut crossing) = (0, 0);
        for k in 0..5000 {
            let teeth = 5 + next(36);
            let mut points = vec![[0.0, 0.0]];
            for tooth in 0..teeth {
                let y = half(4 * tooth);
                points.extend([
                    [1.0, y],
                    [half(6 + 2 * next(10)), y + half(next(3))],
                    [1.0, y + 1.0],
                ]);
            }
            points.push([0.0, half(4 * teeth - 2)]);
            if k % 2 == 1 {
                let tooth = usize::try_from(next(teeth)).unwrap_or(0);
                points[2 + 3 * tooth] = [half(next(26)), half(next(4 * teeth))];
            }
            if k % 4 >= 2 {
                points.reverse();
            }
            if repeats(&points) {
                continue;
            }
            let expected = crosses_by_pairs(&points);
            assert_at_every_size(&points, expected);
            found += usize::from(!expected);
            crossing += usize::from(expected);
        }
        assert!(found > 2000 && crossing > 500, "{found} combs not crossing, {crossing} crossing");
    }
}
