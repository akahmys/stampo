# Q17: may a curve profile meet the axis, and how are its poles evaluated and built?

The spike of ROADMAP.md §3, Q17, run 2026-11-09 against stampino at d408052 and arris 0.9.1
(MIT or Apache, ADR-0007), in the release profile. Its plan was approved by the human in
the session: a profile meeting the axis is a closed curve, its control points' ρ at least
zero, those on the axis one run of spans along it, as a polygon's may be; a sphere and a
curve of no circle's both measured. OpenCASCADE 7.9.3 was run as a program, DRAWEXE, its
source never read (AGENTS.md S1). Every figure below is printed in [OUTPUT.txt](OUTPUT.txt),
the times by `scripts/audit/timed.py`.

## Summary

**Yes, with the spans on the axis left out of the distance, and each pole a degenerate
edge.**

- **The field.** Today's distance to a curve profile, taken to the whole closed curve,
  takes the run along the axis for a surface: inside a sphere of radius 5, within a voxel
  of the axis, it is off by up to 4.213e0, and its gradient there all but vanishes. Left
  out of the distance, as a polygon's run along the axis is (`sdf::off_axis`), the run
  gives the exact distance, |p| − 5 to 3.553e-15 over every point of the band, and a
  gradient of length 1 within 1.207e-6 degrees of p / |p| at each pole. A cubic profile's
  distance so taken agrees with the distance to a million points of its span to 1.179e-9;
  the same span moved 0.1 up differs by 9.976e-2, so the comparison sees a wrong curve.
- **The B-rep.** Each span off the axis turned by `NurbsSurface::revolution`, its side on a
  pole a degenerate edge, as `kernel.rs` makes a cone's apex, gives a solid that passes
  arris's full check, of the exact volume to 4.34e-16 for the sphere and 0.00e0 for the
  cubic, and that OpenCASCADE reads valid, closed, of the exact volume and areas. The pole's
  side left out passes for the sphere, whose faces keep three sides, but not for the cubic,
  one face whose loop is then its seam twice, of no area; an edge of zero length is refused
  by arris's builder, used by one face only. arris's `revolve` turns the half circle as an
  arc into one spherical face, exact too, but takes only lines and arcs.
- **Not measured:** Hermite data, which needs a graph that takes such a curve; its inputs,
  the field and its gradient, are above. A curve touching the axis at a lone point, or along
  more than one run, which the plan leaves refused as a polygon's is.

## Cases

| Case | Profile in (ρ, z) | Reference |
| :--- | :--- | :--- |
| sphere | (0, −5) to (5, 0) to (0, 5), two rational quadratic quarters, closed by a quadratic span down the axis | \|p\| − 5; volume 4π·5³/3, area 4π·5² |
| bulb | one cubic span (0, 0), (4, 0), (4, 6), (0, 6), closed by a cubic span down the axis | the distance to 10⁶ points of the span, signed by the even-odd rule; volume π∫ρ²z′dt by 5-point Gauss–Legendre, exact for its degree 8; area by Simpson's rule |

The field is compared at the voxel centres of a lattice of half a millimetre over the cube
of side 14 about the origin, within the band of three voxels; the bulb's at the quarter of
them with x and y not below zero, the reference's cost.

## Measured: the field

| | Worst in the band | Over 1e-6 | Worst inside, within a voxel of the axis |
| :--- | ---: | ---: | ---: |
| S-a sphere, the whole curve (today's) | 8.798e-1 | 40 of 7856 | 4.213e0 |
| S-b sphere, the axis left out | 3.553e-15 | 0 of 7856 | 1.332e-15 |
| S-d bulb, the axis left out | 1.179e-9 | 0 of 742 | 1.234e-11 |
| S-d's break: the reference's span moved 0.1 up | 9.976e-2 | 737 of 737 | 9.951e-2 |

S-c, the gradient by central differences at eight points within a voxel of a pole or of the
axis: S-b's is of length 1 at each, at most 1.207e-6 degrees from p / |p|. S-a's is of
length 1 off the axis but nearly 0 on it inside the sphere (0.000008 and 0.000049): a field
whose gradient vanishes there gives no normal.

The field's run took 10.25 s, its reference's million points the most of it.

## Measured: the B-rep

| Case | Faces | arris's checks | Volume off the exact | OpenCASCADE |
| :--- | ---: | :--- | ---: | :--- |
| B-a sphere, `revolve` of an arc, either winding | 1 | fast and full ok | 2.17e-16 | valid, a solid, no free boundary; 523.599, its face 314.159 |
| B-b sphere, poles degenerate edges | 2 | fast and full ok | 4.34e-16 | valid, a solid, no free boundary; 523.599, its faces 157.08 each |
| B-b sphere, poles' sides left out | 2 | fast and full ok | 4.34e-16 | as above |
| B-b sphere, poles edges of zero length | | refused by the builder: an edge used by one face | | |
| B-c bulb, poles degenerate edges | 1 | fast and full ok | 0.00e0 | valid, a solid, no free boundary; 116.329, its face 115.272 |
| B-c bulb, poles' sides left out | 1 | refused: a loop of no area (`ZeroArea`) | 0.00e0 | read as valid |
| B-c bulb, poles edges of zero length | | refused by the builder, as the sphere's | | |

The exact values, as the program prints them: the sphere's volume 523.598775598299 and area
314.159265; the bulb's volume 116.328687973 and area 115.271668. The B-rep's run took 3.54
s.

## What it means for stampino

- `Node::check_operands` would take a turned curve whose control points' ρ is at least zero
  and whose points on the axis make one run of spans along it, as `revolution.rs`'s
  `off_axis` takes a polygon's.
- The field (`Profiled`) would leave the spans on the axis out of the nearest point's
  search, keeping the whole curve for the sign.
- `stampino-brep` would make a span's side on a pole a degenerate edge, as `kernel.rs`
  already allows for a cone's apex, and leave the spans on the axis unbuilt.
- A sphere would then be `primitives::sphere`, the half circle and the axis, a curve; built
  as NURBS faces, the general way, not by `revolve`'s arcs.
