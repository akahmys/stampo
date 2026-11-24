//! A surface's point nearest a point, its foot, found from a start near it: a TPMS sheet's
//! for its gradient and a shell's solid's for its inner surface's normal, by one search
//! (ADR-0036, Q27).

/// Newton's steps onto the surface before each move.
const PROJECTIONS: usize = 4;

/// The most moves the search takes before it finds no foot.
const MOVES: usize = 200;

/// The move, as a part of the length the caller gives, below which the search has settled.
const SETTLED: f64 = 1e-12;

/// The point of a surface nearest `p`, found from `start` near it: projected onto the
/// surface by [`PROJECTIONS`] Newton steps along its gradient, then moved half the way
/// along it towards the point whose normal passes through `p`, until a move is below
/// [`SETTLED`] of `length` along every axis. `surface` gives the surface's field and
/// gradient at a point, or none where it has none. None where the gradient is none, zero or
/// not finite, or the search has not settled within [`MOVES`] moves: a foot that has
/// settled lies where `p` − x is along the normal, which is all a caller takes it for.
///
/// One search serves both, whose two shapes Q27 weighed (`spikes/q27-foot-search`): a
/// shell's, moving the whole way, stopping relative to the distance and taking 20 moves,
/// found no foot and turned a sheet's normals up to 0.242 rad; this one kept every figure
/// of both.
///
/// # Errors
///
/// Those of `surface`.
pub(crate) fn foot<E>(
    surface: impl Fn([f64; 3]) -> Result<Option<(f64, [f64; 3])>, E>,
    p: [f64; 3],
    start: [f64; 3],
    length: f64,
) -> Result<Option<[f64; 3]>, E> {
    let mut x = start;
    for _ in 0..MOVES {
        for _ in 0..PROJECTIONS {
            let Some((f, g)) = surface(x)? else { return Ok(None) };
            let gg: f64 = g.iter().map(|c| c * c).sum();
            if !(gg > 0.0 && gg.is_finite()) {
                return Ok(None);
            }
            x = [0, 1, 2].map(|k| x[k] - f * g[k] / gg);
        }
        let Some((_, g)) = surface(x)? else { return Ok(None) };
        let norm = g.iter().map(|c| c * c).sum::<f64>().sqrt();
        if !(norm > 0.0 && norm.is_finite()) {
            return Ok(None);
        }
        let n = g.map(|c| c / norm);
        let away = [0, 1, 2].map(|k| p[k] - x[k]);
        let along: f64 = (0..3).map(|k| away[k] * n[k]).sum();
        let step = [0, 1, 2].map(|k| 0.5 * (away[k] - along * n[k]));
        x = [0, 1, 2].map(|k| x[k] + step[k]);
        if step.iter().all(|s| s.abs() < SETTLED * length) {
            return Ok(Some(x));
        }
    }
    Ok(None)
}
