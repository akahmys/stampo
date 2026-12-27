# ADR-0044: A sample where φ is zero is signed by a fixed direction, and a test leaves P3 unjudged

- **Status**: Accepted
- **Date**: 2026-11-27, rewritten 2026-11-28

## Context

Where operands touch on a face or a cut is flush with one, φ was zero off the solid's
boundary, and a sample or a bisection's point there went wrong at placements whose faces
met lattice points: signs, skins, refusals (`NoNormal`) and Hermite signs (ROADMAP.md §3,
Q29, its problem I; `spikes/q29a-tie-bed`). The tests kept their fixtures off the lattice
(ADR-0042) and held at that placement alone.

Q29b (`spikes/q29b-ties/REPORT.md`, 2026-11-27) measured eight procedures on Q29a's bed of
eight fixtures at ten placements, against references mended while it ran (M by a cube of
27 points, M_d by a move of 10⁻⁹·h along d). **3lx** made every count none on seven
fixtures at every placement; on `m3` it left signs M_d does not take. Procedures 1, 2 and x
left exact zeros unresolved, 3 and 3l residuals traced to the probe in the world's frame
and to a rounded quarter turn, 3x normals on `ring` wrong. Three of stampino's tests failed
under the patch, each by a shortcut of the patch.

Q29c (`spikes/q29c-bounds/REPORT.md`, 2026-11-27) found that a quarter turn taken as the
f64 nearest a quarter's multiple (B) gives the bed's output and Q28's digests as a
tolerance does; that where faces meet samples 3lx's crossing counts are M_d's and `HEAD`'s
are not; and that 3lx's unexplained samples on `m3` are 132 on a torus, 16 off a cone and
2 on an edge.

Q29d (`spikes/q29d-torus-cost/REPORT.md`, 2026-11-28) measured them against an exact
reference of the stored inputs. The torus's error is the curve search's tolerance, at most
3.863e-10 on M3's curve; neither a tolerance of 10⁻¹² nor a search narrowed by the slope
leaves the bed without such samples, and the narrowed one costs more than a twentieth.
Q29c's 18 other samples lie within rounding of a face, none on one: f64 decides their sign,
and M_d's move crosses the face. 3lx's digest differs from `HEAD`'s, normals under 1e-05
degrees apart, by the patch's polygon distance, the order alone keeping M1's bits (U1's
measurement); and its time is a fixed share above
`HEAD`'s at two sizes more than ten times apart in voxels, more than a twentieth.

## Decision

The human decided (2026-11-27, items 1 to 4 and 6; 2026-11-28, items 7 to 9, item 6
rewritten, items 1 and 5 completed with U2's plan, and item 4 rewritten with U3's), item 5 by Q29c's rule, set before measuring and approved with its plan,
accepting this record:

1. **A sample is signed by Simulation of Simplicity along a fixed probe** (3lx): a shape's
   value exactly zero is ±ε, f32's least positive value, by the sign of its slope along
   d = (1, √2, √3)/√6, then along (√5, √7, √11) made a unit where that slope is zero; a
   value rounding to zero in f32 keeps its sign as ±ε. A field whose gradient is found
   numerically has no slope, and its zero stays zero, in the grid as at a point.
2. **Dual's order is lexicographic** on its value, then its slopes along the probe, so that a
   min or max of tied terms takes the one-sided derivative (Danskin's theorem); `absolute`,
   `hypotenuse` and `square_root` are one-sided at zero; a polygon's distance is the length
   of its nearest edge's offset.
3. **The probe is turned into each placed shape's own frame** before its comparisons, by
   the transpose of the placement's direction.
4. **A crossing's face and normal are taken at its bracket's middle, but where the term
   deciding there is flat along the edge, at the bracket's outside end**: there φ is zero
   on a face of the term's own inside the solid, as on two blocks' shared face, and the
   term rises just beyond. A gradient found numerically, NaN, is not flat. The probe the
   edge, outwards, and the term whose own value changes sign across the bracket, which
   U3's prototype tried first, decided no crossing of the suite or Q29a's bed, each
   broken alone changing neither by a byte, and are not taken (TESTING.md T3); the
   outside end always, the patch's, moved a sheet's normal 4e-8 rad off its operand's.
5. **A turn is a quarter turn when its angle is the f64 nearest a quarter's multiple**, its
   sine and cosine then 0 and ±1 exactly (Q29c's B); any other angle is turned as written.
   A B-rep's copy is turned by the same sine and cosine, `stampino::sin_cos`.
6. **No exact arithmetic library is taken, and a test's reference judges no sign at P3**:
   a sample within rounding of a face and not on it in exact arithmetic of the stored
   inputs, where f64 decides the sign; and a sample whose φ lies within 3.863e-10 of zero
   on a surface of a curve whose nearest point is searched, the bound Q29d measured at
   `HEAD`'s tolerance.
7. **The curve's search is kept** as it is at `HEAD`.
8. **3lx's cost is accepted**, a fixed share above `HEAD`'s; reducing it is later work.
9. **Dual carries its slopes along the probe's two directions**, the probe passed to each
   field as an argument and turned at each placement, no state held per thread; a
   polygon's distance is the root of its least square, or where that is zero, of the same
   zero, its offset's length, which keeps a slope.

## Consequences

- **Outputs change where φ was zero on a sample**: the SDF's signs and mesh, Hermite data
  and its crossings, and a named mesh's faces, a break for a user reading them
  (CHANGELOG.md). Placements whose faces miss lattice points are not changed by item 1,
  but are by item 5 where a turn is a quarter's multiple.
- **A test's reference classes a sample in exact rationals** of the stored inputs, as Q29d's
  `src/reference.rs` does, before judging its sign; how it does so in the tests is the units'
  plan's, measured first.
- **The bound of item 6 covers M3's curve alone**, the range Q29d measured; a curve other
  than M3's, or a scroll whose law varies, is measured before a test relies on it.
- **The patch's three shortcuts are mended in the implementation**: the polygon's
  distance one path in Dual and f64, every path taking a sample through the perturbation,
  and the normal taken at the bracket's outside end only where the middle's term is flat.
- **Tests hold at placements on the lattice** where their reference is M_d, decided
  exactly: six of Q29a's fixtures, their faces on voxels' corners and centres
  (`tests/ties.rs`, U4); `row`, whose step 0.3 is no dyadic rational, and `m3`, whose
  curve's distance needs Q29d's reference in fixed point, are not among them. The
  fixtures' rule of plane faces off the lattice (ADR-0042) is a rule, changed only as
  AGENTS.md sets.
- **A curve's corners and knots are told exactly** since R3's unit (ADR-0012, amended
  2026-12-27): the search's tolerance leaves unjudged a sample on a bent span between them.
- **Where 3lx's added time goes** (`Meridional::point`, `EvalError`'s drop) is not known.
- **Problem II, where φ is no distance, is untouched**: Q30.
