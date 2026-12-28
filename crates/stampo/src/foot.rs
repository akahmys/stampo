//! A surface's point nearest a point, its foot, found from a start near it: a TPMS sheet's
//! for its gradient, and an offset's or a shell's operand's for theirs, by one search
//! (ADR-0020, ADR-0036).

use crate::vector::{dot, length, sub};

/// The most of Newton's steps onto the surface after each move.
const PROJECTIONS: usize = 4;

/// The part of the gradient's length below which a field's value leaves the point one step
/// from the surface, within its square.
const NEAR: f64 = 1e-9;

/// The field's value, as a part of the gradient's length times the shape's own length and the
/// coordinates' size, at which a point lies on a face to rounding, where a distance's own
/// gradient is none or rounding's, and so its length: the last point's is taken. The
/// coordinates alone are too small beside the origin.
const ON_FACE: f64 = 1e-13;

/// How far from 1 the cosine of two gradients of one face may lie.
const ONE_FACE: f64 = 1e-6;

/// The most moves the search takes before it finds no foot.
const MOVES: usize = 60;

/// The half move, as a part of the distance to the point, below which the search has
/// settled: the sine between the way to the point and the normal, halved.
const SETTLED: f64 = 1e-9;

/// The move, as a part of the length the caller gives, below which the search has settled
/// where the point lies on the surface itself.
const SETTLED_AT: f64 = 1e-12;

/// How far from 1 the cosine between the normals before and after a move lies where it
/// counts as a turn, and the most turns before the search is given up, going to and fro
/// between two faces: fitted to the shapes of `spikes/r6-normals`, unconfirmed where smaller.
const TURN: f64 = 1e-3;
const TURNS: usize = 6;

/// The least determinant, as a part of its diagonal's product, two changes are told apart by.
const APART: f64 = 1e-14;

/// A field and its gradient at a point; none where it has none.
type Valued = Option<(f64, [f64; 3])>;

/// A point on a surface and the surface's gradient there.
type OnSurface = Option<([f64; 3], [f64; 3])>;

/// `x` projected onto the surface by Newton's steps along its gradient, with the gradient
/// there; `last` the gradient of the last point, taken where one on a face to rounding has
/// another; `own` a length of the shape's. None where the gradient is none, zero or not
/// finite.
fn projected<E>(
    surface: &mut impl FnMut([f64; 3]) -> Result<Valued, E>,
    mut x: [f64; 3],
    mut last: Option<[f64; 3]>,
    own: f64,
) -> Result<OnSurface, E> {
    for turn in 0..=PROJECTIONS {
        let Some((f, found)) = surface(x)? else { return Ok(None) };
        let g = match last {
            Some(l) if f.abs() <= ON_FACE * (own + length(x)) * length(l) => {
                let same = dot(found, l) / (length(found) * length(l));
                if same > 1.0 - ONE_FACE { found } else { l }
            }
            _ => found,
        };
        last = Some(g);
        let gg = dot(g, g);
        if !(gg > 0.0 && gg.is_finite()) {
            return Ok(None);
        }
        if turn == PROJECTIONS || f == 0.0 {
            return Ok(Some((x, g)));
        }
        x = [0, 1, 2].map(|k| x[k] - f * g[k] / gg);
        if f.abs() <= NEAR * gg.sqrt() {
            return Ok(Some((x, g)));
        }
    }
    Ok(None)
}

/// Half the part of `p` − `x` normal to `g`: the plain move along the surface.
fn half(p: [f64; 3], x: [f64; 3], g: [f64; 3]) -> [f64; 3] {
    let n = g.map(|c| c / length(g));
    let away = sub(p, x);
    let along = dot(away, n);
    [0, 1, 2].map(|k| 0.5 * (away[k] - along * n[k]))
}

/// The point the last of `past`, points each with its plain move, moves to by Anderson's
/// acceleration: the plain move less the least-squares combination of the changes between
/// them; the plain move where they do not tell one.
fn accelerated(past: &[([f64; 3], [f64; 3])]) -> Option<[f64; 3]> {
    let &(x, r) = past.last()?;
    let plain = [0, 1, 2].map(|k| x[k] + r[k]);
    let change = |w: &[([f64; 3], [f64; 3])]| match w {
        [(x, r), (y, s)] => (sub(*y, *x), sub(*s, *r)),
        _ => ([0.0; 3], [0.0; 3]),
    };
    let changes: Vec<_> = past.windows(2).map(change).collect();
    Some(match changes.as_slice() {
        [(dx, dr)] if dot(*dr, *dr) > 0.0 => {
            let y = dot(*dr, r) / dot(*dr, *dr);
            [0, 1, 2].map(|k| plain[k] - y * (dx[k] + dr[k]))
        }
        [(ax, ar), (bx, br)] => {
            let (a, b, c) = (dot(*ar, *ar), dot(*ar, *br), dot(*br, *br));
            let det = a * c - b * b;
            if det > APART * a * c {
                let (u, v) = (dot(*ar, r), dot(*br, r));
                let (y, z) = ((c * u - b * v) / det, (a * v - b * u) / det);
                [0, 1, 2].map(|k| plain[k] - y * (ax[k] + ar[k]) - z * (bx[k] + br[k]))
            } else {
                plain
            }
        }
        _ => plain,
    })
}

/// The point of a surface nearest `p` and the surface's gradient there, found from `start`
/// near it: projected onto the surface, then moved half the way along it towards the point
/// whose normal passes through `p`, each move taken on by Anderson's acceleration over the
/// last two and projected again, until the way to `p` is along the normal. `surface` gives
/// the surface's field and gradient at a point, or none where it has none. None where the
/// gradient is none, zero or not finite, where the normal turns to and fro as at an edge,
/// which is no face's foot, or where it has not settled within [`MOVES`]. `length`, one of the
/// shape's own, bounds the settled move where `p` lies on the surface, and rounding.
///
/// The plain moves alone settle to the same normals, up to 16.264 times today's time
/// (`spikes/r6-normals`, ADR-0020).
///
/// # Errors
///
/// Those of `surface`.
pub(crate) fn foot<E>(
    mut surface: impl FnMut([f64; 3]) -> Result<Valued, E>,
    p: [f64; 3],
    start: [f64; 3],
    length: f64,
) -> Result<OnSurface, E> {
    let Some((mut x, mut g)) = projected(&mut surface, start, None, length)? else {
        return Ok(None);
    };
    let mut past: Vec<([f64; 3], [f64; 3])> = Vec::new();
    let mut turns = 0;
    for _ in 0..MOVES {
        let r = half(p, x, g);
        let away = sub(p, x);
        let far = dot(away, away);
        if dot(r, r) < SETTLED.powi(2) * far || r.iter().all(|c| c.abs() < SETTLED_AT * length) {
            return Ok(Some((x, g)));
        }
        // A move that has grown tells nothing of the next.
        if past.last().is_some_and(|(_, q)| dot(*q, *q) < dot(r, r)) {
            past.clear();
        }
        past.push((x, r));
        if past.len() > 3 {
            past.remove(0);
        }
        let mut next = accelerated(&past).unwrap_or(x);
        let step = sub(next, x);
        // Past half the distance, or not finite, the changes have told wrong.
        let within = dot(step, step) <= 0.25 * far;
        if !within {
            next = [0, 1, 2].map(|k| x[k] + r[k]);
            past.clear();
        }
        let Some((y, h)) = projected(&mut surface, next, Some(g), length)? else { return Ok(None) };
        turns += usize::from(dot(g, h) < (1.0 - TURN) * (dot(g, g) * dot(h, h)).sqrt());
        if turns > TURNS {
            return Ok(None);
        }
        (x, g) = (y, h);
    }
    Ok(None)
}
