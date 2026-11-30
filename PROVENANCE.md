# Provenance

What each source file under `crates/*/src/` and `xtask/src/` drew on, and for what
(AGENTS.md S3), and the scripts that drew on code from outside (below). Only papers, public documentation and permissively licensed code may appear
here (S1), and code with its version and file.

## References

| Key | Reference |
| :--- | :--- |

## Files

| File | Draws on | For |
| :--- | :--- | :--- |
| `crates/stampino-param/src/lib.rs` | none | crate root |
| `crates/stampino/src/lib.rs` | brodo's `docs/formats.md` §4.1 at v0.6.0 and v1.0.0, a Hermite set's metadata, and its documented `GridMeta` and `SDF_KEY` | crate root |
| `crates/stampino-brep/src/lib.rs` | arris 0.9.1's documented `topo::Model` (MIT OR Apache-2.0) | crate root, the B-rep's API, copies turned, and its faces counted against their limit before and after building |
| `crates/stampino-brep/src/kernel.rs` | arris 0.9.1's `topo::builder` (`Assembly`, `Builder::assemble`, `finish`, `effective_uses`, `EdgeSpec`), `topo::entity` (`EdgeGeometry::Degenerate`, `Edge::curve`, `range`), `check::check`, `topo::provenance` (`Provenance::outputs`, `origins`, `Origin`), and its geometry's constructors and accessors, read in its source (MIT OR Apache-2.0); Q8's spikes' converter, the project's own | a solid as arris takes it, read from a body, turned and assembled, and a Boolean's faces named for the faces they are pieces of |
| `crates/stampino-brep/src/nurbs.rs` | arris 0.9.1's `geom` (`NurbsCurve`, `NurbsCurve2`, `NurbsSurface`, `Curve2::Line`, `Surface::Plane`) and `math::Frame`, read in its source (MIT OR Apache-2.0); Q8's second spike's exact pcurves along boundary rows, the project's own | NURBS faces joined at shared edges, their pcurves exact, and planes bounded by them |
| `crates/stampino-brep/src/error.rs` | none | errors in building a B-rep and writing its STEP |
| `crates/stampino-brep/src/fit.rs` | `stampino_param::interpolate`, the project's own, at uniform parameters, recorded once for each number of points | splines through points, as control nets |
| `crates/stampino-brep/src/blade.rs` | the writing spike's `src/main.rs`, the project's own: the patches, Coons patches of great-circle arcs and the boundaries' points shared; the planes the rounds turn in, worked out from the nearest point's conditions (ADR-0030); its faces' SDF numbers, Q19's spike's measurement, the project's own (ADR-0038) | a thickened ruled surface as a solid |
| `crates/stampino-brep/src/cylinder.rs` | arris 0.9.1's documented `geom::ProfileLoop::Circle` (MIT OR Apache-2.0) | a cylinder as a solid, its faces exact |
| `crates/stampino-brep/src/profile.rs` | textbook geometry: the shoelace formula; an edge's number reversed, derived here | a profile's polygon scaled and wound one way, its edges numbered as given |
| `crates/stampino-brep/src/curve.rs` | arris 0.9.1's `geom::NurbsCurve::new` and `segment`, read in its source (MIT OR Apache-2.0); `stampino::curve`'s `orientation`; W4c's probe, the project's own | a closed curve profile cut into a NURBS row for each knot span |
| `crates/stampino-brep/src/extrusion.rs` | arris 0.9.1's `ops::extrude`, `geom::Profile` and `topo::provenance` (`Role::Extrude`, `SweepPart`), read in its source (MIT OR Apache-2.0) | an extrusion of a polygon or a closed curve as a solid, its faces exact |
| `crates/stampino-brep/src/revolution.rs` | arris 0.9.1's `ops::revolve`, `geom::NurbsSurface::revolution` and `topo::provenance::Role::Revolve`, read in its source (MIT OR Apache-2.0); W4b's probe, the project's own | a revolution of a polygon or a closed curve as a solid, its faces exact |
| `crates/stampino-brep/src/clear.rs` | the Bernstein form's bounds and products (Farouki and Rajan, "Algorithms for polynomials in Bernstein form", 1988, not read here); blossoming (Ramshaw, "Blossoms are polar forms", 1989, not read here) as de Boor's algorithm with an argument for each level, the project's own; arris-math 0.9.1's `Precision::DEFAULT`, read in its source (MIT OR Apache-2.0), for the margin | whether a scroll keeps off the z axis, its scale above zero, over its whole turn, and a curve's least first coordinate |
| `crates/stampino-brep/src/scroll.rs` | `stampino::scroll`'s definition of a scroll (ARCHITECTURE.md §4.1) and `stampino::law::value`, the project's own; arris 0.9.1's `math::Frame`, read in its source (MIT OR Apache-2.0), and `nurbs::Net`'s patches and planes, and `clear`, the project's own; W5's and W6's probes, the project's own | a scroll as a solid, its sides fitted and its ends planes |
| `crates/stampino-brep/src/difference.rs` | arris 0.9.1's `ops::cut`, read in its source (MIT OR Apache-2.0); W6's probes of M1's volute, the project's own | a difference as one solid cut by arris, each face named for the shape's face it is a piece of; the faces of a difference's and an intersection's shapes counted |
| `crates/stampino-brep/src/place.rs` | arris 0.9.1's `ops::transform` and `ops::mirror`, read in its source, and its `math::Isometry` and `Reflection` (MIT OR Apache-2.0); nalgebra 0.35.0's `UnitQuaternion::from_rotation_matrix`, read in its source (Apache-2.0); Q11's spike | a solid placed by a transform's general part, mirrored and turned by arris |
| `crates/stampino-brep/src/intersection.rs` | arris 0.9.1's `ops::common`, read in its source (MIT OR Apache-2.0); Q11's spike and its probe of two scrolls, the project's own | an intersection as one solid made by arris, each face named as a difference's |
| `crates/stampino-brep/src/fuse.rs` | arris 0.9.1's `ops::fuse_many`, read in its source (MIT OR Apache-2.0); the probes of M1's impeller and of scrolls fused, the project's own | a B-rep's solids fused into one by arris, each face named for the face it is a piece of |
| `crates/stampino-brep/src/read.rs` | OpenCASCADE's DRAWEXE run as a program, its `help` and what it showed (docs/tools/opencascade.md), its source never read; Wikipedia, "STL (file format)", read 2026-10-24: the binary layout, as `stampino::stl` writes it; the reading spike's per-face measurements, the project's own | a STEP file read through DRAWEXE as one closed triangulation, its faces and names |
| `crates/stampino-brep/src/instance.rs` | none: the walk of `stampino`'s `parts` and its instances (ARCHITECTURE.md §4.1), the project's own, written again for the nodes a B-rep is built of; Q12's spike | the shape instances a root reaches, and the general parts they are placed by |
| `crates/stampino-brep/src/step.rs` | arris 0.9.1's documented `io::step::write` (MIT OR Apache-2.0) and the text it writes, as run (docs/tools/arris.md); ISO 10303-21's `FILE_NAME` and strings, from its third edition's working draft N304 (2015-07-30), §8, 5.2 and 6.4.3.1 to 6.4.3.4; arris-io 0.9.1's `src/step/mod.rs`, its `string` (MIT OR Apache-2.0): a character past ASCII as an `\X4\` run | STEP text, its header and its faces' names |
| `crates/stampino-param/src/canonical.rs` | `serde`'s and `sha2`'s documented APIs; depth-first numbering and hash-consing, textbook | the canonical serialization, the graph hash, and reading the serialization |
| `crates/stampino-param/src/crossing.rs` | textbook geometry: segments meeting by the signs of their ends' turns, and the sweep line finding whether any two segments meet (Shamos and Hoey, 1976, as textbooks give it); moved from `stampino-brep`'s `profile.rs`, the project's own | whether a polygon crosses itself |
| `crates/stampino-param/src/curve.rs` | NURBS as textbooks define them; the circle's quarters with middle weight √2/2, checked by computation (2026-10-24); chord-length parameters as textbooks state them, chosen by Q18's spike | plane curves, and the curve through points |
| `crates/stampino-param/src/expr.rs` | the shunting-yard algorithm and stack evaluation of postfix programs, as textbooks state them | the expression language |
| `crates/stampino-param/src/scalar.rs` | none | parameters, formulas and values |
| `crates/stampino-param/src/template.rs` | none | templates, their expansion and composite nodes |
| `crates/stampino-param/src/unit.rs` | the definitions of the units (the inch as exactly 0.0254 m); moved from `stampino`'s `unit.rs`, the project's own | units of length, a graph's |
| `crates/stampino-param/src/law.rs` | NURBS as textbooks define them, of one dimension; interpolation at the abscissae, chosen by Q18's spike | laws, a value along a parameter, and the law through values |
| `crates/stampino-param/src/error.rs` | none | errors in building a graph, and in interpolating |
| `crates/stampino-param/src/interpolate.rs` | global B-spline interpolation with averaged knots, and Cox–de Boor's recurrence, as textbooks state them (Piegl and Tiller, The NURBS Book, §9.2.1, not read here); Gauss–Jordan elimination, textbook, recorded and replayed, the project's own; moved from `stampino-brep`'s `fit.rs` and given its parameters (ADR-0037, Q18's spike) | interpolation through points at given parameters |
| `crates/stampino-param/src/graph.rs` | none | the graph and its node ids |
| `crates/stampino-param/src/node.rs` | none | node kinds and their checks |
| `crates/stampino-param/src/primitives.rs` | none: textbook solids built from the project's own nodes | a box, a torus and a cone, as functions adding nodes |
| `crates/stampino/src/scroll.rs` | none: the field derived here | scrolls' fields, boxes and faces |
| `crates/stampino/src/surface.rs` | a segment's nearest point, textbook; the reduction to a search in t, derived here; the normal S_s × S_t, textbook | ruled surfaces, their nearest points and normals |
| `crates/stampino/src/path.rs` | the chain rule through the map, derived here | curves on a meridional map, in space |
| `crates/stampino/src/map.rs` | dm′ = dm/ρ and its conformality, derived here; Gauss–Legendre quadrature, its points by Newton's method on the Legendre recurrence, as textbooks state it; Newton's method kept in a bracket, as textbooks state it; Chebyshev interpolation at its nodes and Clenshaw's recurrence, as textbooks state them | the meridional map |
| `crates/stampino/src/law.rs` | de Boor's algorithm as textbooks state it, shared with curves | a law's values |
| `crates/stampino/src/curve.rs` | de Boor's algorithm as textbooks state it, on homogeneous points, iterative, and the derivative from its last level but one; golden-section search as textbooks state it; the sign by a pseudo-normal of the one-sided tangents, derived here and checked by computation (2026-10-24), and that pseudo-normal made a unit as the outward normal; `stampino_param::crosses` | a curve's points and derivative, its point nearest another, and a closed curve's turn, refused if it crosses itself, signed distance, outward normal and span |
| `crates/stampino/src/error.rs` | none | errors in evaluating a graph |
| `crates/stampino/src/raster.rs` | brodo's `Grid::edit`, read in its source at a release before 1.0.0, and its documented `Grid::par_update_leaves` and `Grid::set_tile` at v0.6.0; the classification by a region's centre derived from the Lipschitz bound of an SDF | the narrow band |
| `crates/stampino/src/hermite.rs` | brodo's `docs/formats.md` §4, version 1, and its `brodo::hermite` API, read at a release before 1.0.0, and §4 at version 3 with `Crossings::builder`, at v1.0.0; its `parallel::par_update`, `parallel::par_reduce` and `accessor::ValueAccessor`, read in its source at 1.4.0; bisection and central differences, textbook | Hermite data beside the SDF, made a leaf at a time in parallel, and the face deciding a crossing named alone |
| `crates/stampino/src/instance.rs` | none: moved from `lib.rs`; Q12's spike, the project's own | the instances a root reaches, their places and their table of general parts, their uses and the budget, the shapes' and the joins' |
| `crates/stampino/src/bounds.rs` | none: moved from `lib.rs` | the boxes a shape's band lies in |
| `crates/stampino/src/field.rs` | none: moved from `lib.rs` | each shape's field in its own frame |
| `crates/stampino/src/point.rs` | none | the field at any point, its gradient, and the shape and path deciding it, taken from the root down by each step's reach, the paths made on one string and bounded in length |
| `crates/stampino/src/qef.rs` | Dual Contouring of Hermite Data (Ju, Losasso, Schaefer and Warren, 2002, paper); 3×3 symmetric Jacobi eigendecomposition, textbook; Q30f's spike (`spikes/q30f-qef-distance`, ADR-0045) and Q16/Q16b spikes (`spikes/q16-dc-qef`, `spikes/q16b-dc-repair`, ADR-0049), the project's own | Hermite-QEF surface reconstruction, public `dual_contouring` mesher and Euclidean redistancing |
| `crates/stampino/src/repair.rs` | Möller–Trumbore ray/segment-triangle intersection (1997, paper); 2D orientation predicate, textbook; Q16b's spike (`spikes/q16b-dc-repair`, ADR-0049), the project's own | quad diagonal selection and bounded local self-intersection repair for `dual_contouring` |
| `crates/stampino/src/reach.rs` | a bounding-box tree split at the median along the longest side, textbook; Q28's spike (`spikes/q28-point-boxes`), the project's own | each step's reach, nested unions opened, a tree of a union's parts' reaches, and the walk's lists |
| `crates/stampino/src/scalar.rs` | forward-mode differentiation by dual numbers, as textbooks state it | the scalar trait, and a dual number for gradients |
| `crates/stampino/src/sdf.rs` | textbook geometry: the distance to a rectangle in the (ρ, z) half-plane, the distance to a segment by clamped projection, and the even-odd rule by crossings of a ray; a polygon's outward normals by the sign of its area | the signed distances of the cylinder, the extrusion, the revolution and the polygon, and a polygon's nearest edge and normal |
| `crates/stampino/src/layers.rs` | brodo's documented `Grid` and leaf numbering (its ARCHITECTURE.md §4.2, at a release before 1.0.0); brodo 1.4.0's `field::LEAF_VOXELS` and `TileLevel::Lower.edge()`, read in its source (MIT OR Apache-2.0) | the SDF and its sources, kept or not, edited alike; a leaf's size; each tile set |
| `crates/stampino/src/mass.rs` | none: a voxel's share inside by a plane at φ, derived here; moments of a cube and their carrying by an affine map, textbook; the spikes `q22-mass`, `q22b-area`, `q22c-m1-reference` and `q22d-estimate`, the project's own (ADR-0047) | a solid's volume, centroid, inertia and surface area, and an estimate of their error |
| `crates/stampino-brep/src/mass.rs` | arris 0.9.1's `ops::measure::mass_properties` (MIT OR Apache-2.0); parallel-axis theorem, textbook; Q22c's spike (`spikes/q22c-m1-reference`, ADR-0047), the project's own | a B-rep's mass properties and surface area in millimetres, fusing overlapping solids and combining disjoint lumps |
| `crates/stampino/src/mesh.rs` | surface nets as the method is named (Gibson, 1998, not read); the vertex and quad rules derived here, and the sign argument from the narrow band's construction (ADR-0016) | SDF to mesh |
| `crates/stampino/src/named.rs` | none: R1, from Q19's spike, the project's own (ADR-0038) | faces' names, one scheme for Hermite data, a mesh and a B-rep, and a mesh named by faces |
| `crates/stampino/src/source.rs` | none | the source-node field's API |
| `crates/stampino/src/stl.rs` | Wikipedia, "STL (file format)", read 2026-10-24: the binary layout, the header not beginning `solid`, the normal and the vertex order | binary STL |
| `crates/stampino-param/src/represent.rs` | none | a graph's root as a `Brepable` or an `SdfOnly` |
| `crates/stampino-param/src/role.rs` | none | what a node does in making a solid, the one match the walks of solids take their cases from |
| `crates/stampino/src/foot.rs` | the nearest point on an implicit surface by projection along the gradient and a tangential move, `tpms.rs`'s and `hermite.rs`'s, the project's own; the Q27 spike (`spikes/q27-foot-search`, ADR-0036) | one foot search for a TPMS sheet's gradient and a shell's inner normal |
| `crates/stampino/src/tpms.rs` | the gyroid's, Schwarz P's and the diamond's fields and their gradients, published mathematics; the Q10 spike (`spikes/q10-tpms`, ADR-0033), the project's own; the nearest point on an implicit surface by projection along the gradient and a tangential move, worked out in the project's TPMS test (ADR-0020) | TPMS sheets cut by a solid, and their field and normal at any point |
| `crates/stampino/src/vector.rs` | textbook vector algebra; √3 as IEEE 754's correctly rounded square root gives it | vectors in space and √3, the one home of their arithmetic, `stampino-brep`'s too |
| `crates/stampino/src/offset.rs` | none: the Q3 spike (`spikes/q3-redistance`, ADR-0032), its distance to a binned mesh and its closest point on a triangle by the region of the plane it lies in, worked out there; the search's end and its skipping of cubes and triangles no nearer than the best, from `spikes/nearest-search` (ADR-0032), the project's own | offsets, closings and openings; a mesh's nearest point, for TPMS sheets |
| `crates/stampino/src/thickness.rs` | none: thickness as twice the depth on the medial axis, the medial axis as the discrete local maxima of the depth, derived here; local thickness as maximal inscribed sphere diameter (Hildebrand and Rüegsegger, 1997, paper) | the minimum wall thickness check and the wall thickness field |
| `crates/stampino/src/voids.rs` | brodo 1.4.0's `analysis::label` and `Labels` (MIT OR Apache-2.0), read in its source | closed void detection and enclosed background volume counting |

| `crates/stampino/src/transform.rs` | textbook geometry: a turn about an axis by its sine and cosine, Rodrigues' formula, a mirror as I − 2nnᵀ, a similarity's inverse; the f64 nearest a quarter turn's multiple, the Q29c spike (`spikes/q29c-bounds`), the project's own | turns, similarities and placements, and placed boxes |
| `crates/stampino/src/settings.rs` | brodo's narrow-band SDF convention, version 1 (its `docs/formats.md` §5 at v0.6.0), and version 2 (§5 at v1.0.0) | settings, voxel centres and the grid's metadata; the budget's most, from brodo v0.7.0's `tree.rs` (`next_id`, leaves numbered below `u32::MAX`) and `topology.rs` (arenas rebuilt at each commit), MIT OR Apache-2.0 |
| `crates/stampino/src/band.rs` | none: the Q13 spike (`spikes/q13-smooth`, ADR-0035), the project's own; brodo 1.0.0's `Grid::new`, read in its source, having no setter of a grid's background | the band a graph with blends is evaluated at, and its narrowing back |
| `crates/stampino/src/shell.rs` | none: the shell's plan's probe (ADR-0036), the project's own; `offset.rs`'s mesh search | shells: a solid hollowed to a wall, its value and its term by where a point lies |
| `crates/stampino/src/csg.rs` | brodo's `Topology::locate` and `TopologyEditor`, read in its source at a release before 1.0.0, and its documented `Grid::par_update_leaves` and `Grid::set_tile` at v0.6.0; its example `spheres.rs`, for the edits a union makes; the round union of distances, the rolling ball's, worked out in the Q13 spike (ADR-0035) | the union, the difference and the intersection of grids, hard or blended |
| `xtask/src/main.rs` | none | the tooling's commands |
| `xtask/src/boundary.rs` | the cases of M4's and M4a's input boundary reviews (ADR-0024), kept then outside the repository, and M4b's (ADR-0043) | the input boundary's probe |

## Scripts

A script under `scripts/` that drew on code from outside the repository, which S3 does not
ask of scripts but the owner asked of these (2026-11-21).

| File | Draws on | For |
| :--- | :--- | :--- |
| `scripts/audit/source.py` | brodo's `scripts/audit/source.py` at d190057 (2026-11-17), MIT OR Apache-2.0: its lexer `blank` and `ident_before`, `closing`, `arrow`, `arguments`, and its Rule 8 and 9 patterns, its string types narrowed to `String` | Rules 8 and 9 read with strings and comments blanked |
| `scripts/audit/tests.py` | brodo's `scripts/audit/tests.py` at df061ce (2026-11-03), MIT OR Apache-2.0: its listing of each binary's tests by `--list` and of each crate's doctests by `cargo test --doc -- --list`, numbered within an item without rustdoc's line | every test listed in its package's `test-list.txt` (T2) |
