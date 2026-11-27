# ADR-0044: A sample where φ is zero is signed by a fixed direction, and a test leaves P3 unjudged

- **Status**: Accepted
- **Date**: 2026-11-27

## Context

Where operands touch on a face or a cut is flush with one, φ was zero off the solid's
boundary, and a sample or a bisection's point there went wrong at placements whose faces
met lattice points: signs, skins, refusals (`NoNormal`) and Hermite signs (ROADMAP.md §3,
Q29, its problem I; `spikes/q29a-tie-bed`). The tests kept their fixtures off the lattice
(ADR-0042) and held at that placement alone.

Q29b (`spikes/q29b-ties/REPORT.md`, 2026-11-27) measured eight procedures on Q29a's bed of
eight fixtures at ten placements, against references mended while it ran (M by a cube of
27 points, M_d by a move of 10⁻⁹·h along d). Its rule, set before measuring, asked I, N
and M_d none everywhere and M1's Hermite data at most a twentieth slower.

- **3lx** made every count none on seven fixtures, `ring`'s included, at every placement.
  On `m3` it left 25 signs on the boundary in 4 runs, each on a plane exactly, and
  Hermite's M_d 17072 in 10 runs. Those traced lay where a face passes through the sample
  in real numbers and not in f64, a boss's circle at a radius 3 within about 10⁻¹⁵ or a
  plane reached by a rounding (P3): no perturbation of the sample decides them.
- Procedures 1, 2 and x left exact zeros unresolved (`m3` 2084676 under 1); 3 and 3l left
  residuals on `ring` and `m3`, traced to the probe taken in the world's frame and to a
  rounded quarter turn; 3x left 11 normals on `ring` wrong.
- M1's Hermite data took 9.17 to 9.63 s under 3lx against 12.44 to 12.69 s at `HEAD`, on
  different work: 17224 crossings against 20268. Q28's digests changed on 18 of 19 lines.
- Three of stampino's tests failed under the patch, each by a shortcut of the patch.

So 3lx failed the rule's letter on `m3` alone, by P3's. The owner was asked whether an
exact arithmetic library was needed: P3 lies in the inputs' representation, so exact
predicates on the stored f64 give what f64 gives.

## Decision

The human decided (2026-11-27), accepting this record:

1. **A sample is signed by Simulation of Simplicity along a fixed probe** (3lx): a shape's
   value exactly zero is ±ε, f32's least positive value, by the sign of its slope along
   d = (1, √2, √3)/√6, then along (√5, √7, √11) made a unit where that slope is zero; a
   value rounding to zero in f32 keeps its sign as ±ε.
2. **Dual's order is lexicographic** on its value, then its slopes along the probe, so that a
   min or max of tied terms takes the one-sided derivative (Danskin's theorem); `absolute`,
   `hypotenuse` and `square_root` are one-sided at zero; a polygon's distance is the length
   of its nearest edge's offset.
3. **The probe is turned into each placed shape's own frame** before its comparisons, by
   the transpose of the placement's direction.
4. **A crossing's face and normal are decided with the probe the edge, outwards, then d**,
   by the term whose own value changes sign across the bracket.
5. **A turn by a multiple of a quarter is exact**, its sine and cosine 0 and ±1, as Q29b
   took it: an angle within 10⁻¹² of a quarter's multiple, as a fraction of a quarter.
6. **No exact arithmetic library is taken.** A test's reference judges no sign at a point
   a face passes through in real numbers and not in f64 (P3).

## Consequences

- **Outputs change where φ was zero on a sample**: the SDF's signs and mesh, Hermite data
  and its crossings, and a named mesh's faces, a break for a user reading them
  (CHANGELOG.md). Placements whose faces miss lattice points are not changed by item 1,
  but are by item 5 where a turn is a quarter's multiple.
- **Open, for the first unit's plan, measured before it is built**: how a test's reference
  finds P3's points mechanically, Q29b having classed them by trace and by "on a plane
  exactly" alone; whether item 5's tolerance or an angle's exactness as the user wrote it
  decides a quarter turn; the cost on the same work as `HEAD`'s; which crossing count is
  right, nothing checking one.
- **The patch's three shortcuts are mended in the implementation**: the polygon's
  distance one path in Dual and f64, every path taking a sample through the perturbation,
  and the normal taken at the crossing, not the bracket's outside end.
- **Tests may then hold at any placement**: the fixtures' rule of plane faces off the
  lattice (ADR-0042) is a rule, changed only as AGENTS.md sets, once the units land.
- **Problem II, where φ is no distance, is untouched**: Q30.
