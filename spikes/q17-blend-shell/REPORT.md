# A blend's, a chamfer's and a shell's B-rep by arris

Q17 (ROADMAP.md §3, ADR-0035), its plan approved by the owner in the session (2026-12-05),
measuring arris 0.9.1 and 0.13.0 side by side and the chamfer with the blend and the shell.
It ran against the base commit 726994f, copied twice by `run.sh`, each copy with
`phi.patch`, which makes the product's pointwise field public as `stampino::phi_at` beside
`faces_at` (the measure, not an API), one copy also with `arris-0.13.patch`, which raises
arris to 0.13.0 in the workspace and the spike and changes nothing else. Run it again from
the repository's root:

    sh spikes/q17-blend-shell/run.sh >> spikes/q17-blend-shell/OUTPUT.txt 2>&1

arris (its licence MIT or Apache's, on `deny.toml`'s allow-list, checked before reading)
was read for its API only. OpenCASCADE 7.9.3 was run as a program, DRAWEXE, its source
never read (AGENTS.md S1). Every figure below is printed in [OUTPUT.txt](OUTPUT.txt).

## The question

`Node::Blend`, `Node::Chamfer` and `Node::Shell` are SDF-only (ADR-0013, ADR-0035,
ADR-0054). Does arris build their B-rep from the B-rep of the hard node beneath them (the
union, the difference, the shell's solid), agreeing with the SDF the product evaluates; and
which edges must a graph name for it?

## How

For each fixture the program builds a graph holding the hard node and the soft one over the
same operands, and:

1. builds the hard node's B-rep by `stampino_brep::brep` and fuses it (`Brep::fused`),
   each face named as the product names it;
2. finds the **seams**, the edges between the two operands' faces, twice: by the names of
   the faces on each side (each operand's own B-rep giving its faces' names), and by both
   operands' fields lying within 10 times the reference's error of 0 at the edge's middle;
   and prints each seam's angle between the operands' normals and its faces' surfaces;
3. gives arris the seams by name: `fillet` at the blend's radius, `chamfer` at the
   chamfer's distance, or `shell` inward at the shell's thickness, with no opening,
   stopped at 600 s; where arris refuses the seams together, each alone;
4. checks the result at `Level::Full`, writes its STEP and reads it with DRAWEXE
   (`checkshape`, solids, free wires, `vprops`);
5. takes **points on each face** of the result: its tessellation at a chord of 1e-5 mm,
   each triangle's corners' (u, v) on a lattice of spacing 0.05 mm or its centre alone, each
   point the face's surface there, so on the face and within the chord of its trimmed
   boundary; and the soft node's field at each, by the product's `phi_at`, at h = 0.1 and
   h/2, at a band of 8 voxels;
6. sets arris's volume (`mass_properties`) against the SDF's, `stampino::mass::estimated`
   at h = 0.1, with ADR-0047's estimate of its error.

Every plane and radius lies off the lattices of h and h/2. The faces arris made are those
its provenance records as generated from a seam given, or for a shell, every face that is
not the solid's or a piece of one.

## The rule for deciding, set before measuring

A fixture **agrees** when arris builds it, it passes `Level::Full`, OpenCASCADE reads one
valid solid with no free wire, no point on it lies past the bound in |φ|, and the volumes
lie within ADR-0047's estimate. The **bound** is 1e-4 mm, or ten times the reference's own
error where that is larger. The reference's error is the larger of the hard B-rep's points'
most |φ| in the hard node's field (the ruler, before any blend) and the most difference
between the field at h and at h/2 over the result's points where both lie within the
narrower band.

A node kind is answered "B-rep made" when every fixture of it agrees; otherwise it stays
SDF-only, the fixtures that fail and why named.

## The fixtures, and what each exercises

| | Fixture | Its property, as printed |
| :--- | :--- | :--- |
| B1 | a box standing in a plate, union | four plane seams, normals 90.000 degrees apart, meeting the box's edges |
| B2 | a cylinder standing in a plate | one seam, plane to cylinder, 90.000 degrees |
| B3 | a cylinder taken out of a plate | two convex seams, plane to cylinder, 90.000 degrees |
| B4 | an L wall standing in a plate | six plane seams, two meeting the wall's own concave edge |
| B5 | a hub and tests/occt.rs's blade | ten seams, cylinder to NURBS, from 55.313 to 124.278 degrees |
| B6 | a wall leaning at 60 degrees in a plate | seams at 60.000 and 120.000 degrees, and two at 90.000 |
| C1, C2, C3 | B1, B2, B6 chamfered | as theirs |
| S1 | a box hollowed | convex edges only |
| S2 | an L prism hollowed | one concave edge |
| S3 | a cylinder hollowed | a curved face |
| S4 | a sphere hollowed | NURBS faces of revolution |

## Measured

The figures are arris 0.9.1's. arris 0.13.0 gave every line the same but B3's most |φ| on
the new faces, 7.772e-16 for 8.882e-16, each rounding.

**The ruler.** The hard B-reps' points lay within 9.984e-6 of their fields, the chord's own
reach past a trimmed boundary, and within 3.553e-15 where no curved boundary was cut. The
blade's, a fit of its field (ADR-0030), within 6.621e-6. The field at h and h/2 agreed to
0.000e0 for every blend and chamfer, their operands' fields closed forms (ADR-0035 item 2);
to 5.960e-9 on S1 and S2, and to 4.589e-4 on S3, a shell's wall being the distance to its
solid's meshed surface (ADR-0036), so S3's bound is 4.589e-3.

**The seams.** By name and by field the same edges on every fixture: 4, 1, 2, 6, 10, 4.

| | arris | Most \|φ\| on the new faces | Farther than 2r (2c, 2t) from a seam's end | Volume apart, estimate | Agrees |
| :--- | :--- | ---: | ---: | ---: | :--- |
| B1 | made, valid, read | 9.314e-2 | 8.882e-16 | 0.016320, 2.121637 | no: corners |
| B2 | made, valid, read | 1.110e-15 | 1.110e-15 | 0.113293, 2.074749 | yes |
| B3 | made, valid, read | 8.882e-16 | 8.882e-16 | 0.133261, 2.651571 | yes |
| B4 | made, valid, read | 6.620e-2 | 8.882e-16 | 0.053561, 2.696247 | no: corners |
| B5 | refused | | | | no |
| B6 | refused together, made alone | 2.159e-1 | 2.159e-1 | | no |
| C1 | made, valid, read | 1.892e-1 | 8.882e-16 | 0.084011, 3.167526 | no: corners |
| C2 | made, valid, read | 7.772e-16 | 7.772e-16 | 0.108344, 1.981921 | yes |
| C3 | refused together, made alone | 5.807e-2 | 5.807e-2 | | no |
| S1 | made, valid, read | 5.722e-9 | 5.722e-9 | 0.008818, 0.162980 | yes |
| S2 | made, valid, read | 2.953e-1 | 2.953e-1 | 0.276151, 0.292794 | no: the concave edge |
| S3 | made, valid, read | 4.136e-4 | 4.136e-4 | 0.028335, 1.102402 | yes, by its bound |
| S4 | refused | | | | no |

- **Corners (B1, B4, C1).** Along each seam arris's fillet or bevel is the SDF's to
  rounding; where two seams meet at the foot of an operand's edge, arris carries each
  fillet to the corner and mitres them, where the SDF rolls the ball around the edge: of
  B1's 35098 points on its fillets, the 11552 past the bound all lie within 2r of a seam's
  end, the most 9.314e-2. B4's corner at the wall's own concave edge is the same, 6.620e-2.
  C1's bevels, 1.892e-1.
- **Seams not at right angles (B6, C3).** arris refused the four seams together,
  `Blend(VertexBlend)`, and made each alone. Alone, a 90-degree seam's fillet lies on the
  SDF's to 2.979e-11; the 120-degree seam's lies off it by 2.159e-1 and the 60-degree's by
  1.656e-1, at every point along it, not at its ends. The chamfer's, 5.807e-2 at both. The
  SDF's round join is the rolling ball only where the normals are 90 degrees apart, and its
  bevel the plane at c from each face only there (ADR-0054); arris's are the rolling ball
  and the bevel at any angle.
- **NURBS (B5, S4).** arris refused B5's ten seams together in 44.191 s, `VertexBlend`, and
  each alone, all ten, as `Unsupported` between two NURBS surfaces, though each seam's
  B-rep faces are a cylinder and a NURBS surface; the slowest alone 6.506 s. S4's shell it
  refused as `Offset(NoExactOffset)`.
- **The concave edge (S2).** arris's inner wall meets sharp behind the L's concave edge,
  where the SDF's is rounded by the thickness: 2.953e-1 apart, the thickness times √2 − 1.
  The volumes lie within the estimate (0.276151 of 0.292794), the points do not.
- **The SDF's names.** The SDF names its own fillet `blend#N:fillet`, its bevel
  `chamfer#N:bevel` and its shell's inner wall `shell#N:inner`; on every fixture that agrees
  these are the names it gives the points on arris's new faces, so that a B-rep could name
  its new faces after the node as the SDF does.

Each fixture's run, by `timed.py`: B5 137.60 s and 446971904 bytes at most, at a load of
2.10 at its start; every other under 10 s and 604848128 bytes. arris's own operations took
0.005 s at most, but for B5's refusal.

## What it answers

- **Blend, chamfer and shell stay SDF-only**, by the rule: each has a fixture that does not
  agree. A blend fails at corners where seams meet an operand's edge, at seams not at right
  angles, and on NURBS; a chamfer alike; a shell behind a concave edge and on NURBS.
- **Where arris builds, it agrees except at those places**: right-angled seams between
  planes and cylinders, convex or concave, and shells of convex analytic solids, to
  rounding, or to the SDF's own error.
- **A graph names an edge by its two faces' names.** The edges between the faces of two
  operands, by the names the product already gives them, are the seams the operands'
  fields find, on every fixture.
- **arris 0.13.0 changes nothing here.** The same answers, the workspace building and the
  spike running with no change to stampino's code.

## What it did not measure

- An intersection's blend, an asymmetric chamfer, a shell with an opening, a blend whose
  operand is not a single shape (redistanced, ADR-0035 item 2), nor M1's own hub and blades.
- Whether the SDF's joins could be made arris's at other angles and corners, or arris's
  the SDF's: no change to either was tried.
- stampino's tests at arris 0.13.0, and its time on them: only the build.
