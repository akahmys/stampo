# Provenance

What each source file under `crates/*/src/` and `xtask/src/` drew on, and for what
(AGENTS.md S3). Only papers, public documentation and permissively licensed code may appear
here (S1), and code with its version and file.

## References

| Key | Reference |
| :--- | :--- |

## Files

| File | Draws on | For |
| :--- | :--- | :--- |
| `crates/stampo-param/src/lib.rs` | none | crate root |
| `crates/stampo/src/lib.rs` | none | crate root |
| `crates/stampo-param/src/canonical.rs` | `serde`'s and `sha2`'s documented APIs; depth-first numbering and hash-consing, textbook | the canonical serialization, the graph hash, and reading the serialization |
| `crates/stampo-param/src/curve.rs` | NURBS as textbooks define them; the circle's quarters with middle weight √2/2, checked by computation (2026-10-24) | plane curves |
| `crates/stampo-param/src/expr.rs` | the shunting-yard algorithm and stack evaluation of postfix programs, as textbooks state them | the expression language |
| `crates/stampo-param/src/scalar.rs` | none | parameters, formulas and values |
| `crates/stampo-param/src/template.rs` | none | templates, their expansion and composite nodes |
| `crates/stampo-param/src/law.rs` | NURBS as textbooks define them, of one dimension | laws, a value along a parameter |
| `crates/stampo-param/src/error.rs` | none | errors in building a graph |
| `crates/stampo-param/src/graph.rs` | none | the graph and its node ids |
| `crates/stampo-param/src/node.rs` | none | node kinds and their checks |
| `crates/stampo/src/scroll.rs` | none: the field derived here | scrolls' fields and boxes |
| `crates/stampo/src/surface.rs` | a segment's nearest point, textbook; the reduction to a search in t, derived here | ruled surfaces and their nearest points |
| `crates/stampo/src/path.rs` | the chain rule through the map, derived here | curves on a meridional map, in space |
| `crates/stampo/src/map.rs` | dm′ = dm/ρ and its conformality, derived here; Gauss–Legendre quadrature, its points by Newton's method on the Legendre recurrence, as textbooks state it; Newton's method kept in a bracket, as textbooks state it; Chebyshev interpolation at its nodes and Clenshaw's recurrence, as textbooks state them | the meridional map |
| `crates/stampo/src/law.rs` | de Boor's algorithm as textbooks state it, shared with curves | a law's values |
| `crates/stampo/src/curve.rs` | de Boor's algorithm as textbooks state it, on homogeneous points, iterative, and the derivative from its last level but one; golden-section search as textbooks state it; the sign by a pseudo-normal of the one-sided tangents, derived here and checked by computation (2026-10-24) | a curve's points and derivative, its point nearest another, and a closed curve's signed distance |
| `crates/stampo/src/error.rs` | none | errors in evaluating a graph |
| `crates/stampo/src/raster.rs` | brodo's `Grid::edit`, `par_update` and `Field::set_tile`, read in its source at the pinned version; the classification by a region's centre derived from the Lipschitz bound of an SDF | the narrow band |
| `crates/stampo/src/scalar.rs` | none | the scalar trait |
| `crates/stampo/src/sdf.rs` | textbook geometry: the distance to a rectangle in the (ρ, z) half-plane, the distance to a segment by clamped projection, and the even-odd rule by crossings of a ray | the signed distances of the cylinder, the extrusion, the revolution and the polygon |
| `crates/stampo/src/layers.rs` | brodo's documented `Grid` and leaf numbering (its ARCHITECTURE.md §4.2, at the pinned version) | the SDF and its sources, edited alike |
| `crates/stampo/src/mesh.rs` | surface nets as the method is named (Gibson, 1998, not read); the vertex and quad rules derived here, and the sign argument from the narrow band's construction (ADR-0016) | SDF to mesh |
| `crates/stampo/src/source.rs` | none | the source-node field's API |
| `crates/stampo/src/stl.rs` | Wikipedia, "STL (file format)", read 2026-10-24: the binary layout, the header not beginning `solid`, the normal and the vertex order | binary STL |
| `crates/stampo/src/thickness.rs` | none: thickness as twice the depth on the medial axis, the medial axis as the discrete local maxima of the depth, derived here | the minimum wall thickness check |
| `crates/stampo/src/unit.rs` | the definitions of the units (the inch as exactly 0.0254 m) | units of length |
| `crates/stampo/src/transform.rs` | textbook geometry: a turn about an axis by its sine and cosine | turns, and turned boxes |
| `crates/stampo/src/settings.rs` | brodo's narrow-band SDF convention, version 1 (its `docs/formats.md` §5 at the pinned version, v0.5.0) | settings, voxel centres and the grid's metadata |
| `crates/stampo/src/csg.rs` | brodo's `Topology::locate`, `TopologyEditor` and `par_update`, read in its source at the pinned version; its example `spheres.rs`, for the edits a union makes | the union of grids |
