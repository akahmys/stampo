# The claims register

The whole review's register (ROADMAP.md §1, the owner's method of 2026-11-21): every claim
README.md, ARCHITECTURE.md, CHANGELOG.md and TESTING.md make about what the software does,
each set against the test or check that would fail were it false. It is the review's
working record, removed when the review closes; what it finds lands as tests, document
changes and ADRs, each a unit of its own.

Drafted on 2026-11-22 by eight read-only subagents, each given one part of the documents
and the repository alone, never this session's expectations; then checked by the session:
every claim marked `none` that states an error, a refusal, a feature or a public value was
looked up in the code and the tests, and each cited test's name was found in the tree
(`scripts/` names aside). A row's strength:

- **checks**: an assertion fails if the claim is false;
- **touches**: a test runs the code, but would not fail;
- **none**: no test or check found;
- **scope**: a statement of scope or policy, no behaviour to test;
- **absent**: a claim about a feature the code does not have;
- **corrected**: a claim taken out of its document, or reworded to what the code does, by
  the group its note names; the line number is still 0445cd1's.

Line numbers are those of the documents at commit 0445cd1.

## What it finds

**Features the documents describe and the code does not have** (`absent`, 11): sweeps and
lofts, lattices and arbitrary implicit functions among the node kinds, local frames
(ARCHITECTURE.md:84–88); differentiation with respect to a design parameter, `Dual` taking
x, y and z alone (285–289); `rhai` scripts (291–294); a lattice's beams binned per leaf
(307); slicing to the CLI format, and slicing as stampo's (37, 310); interval-arithmetic
narrowing (314); a STEP reader's error naming the entity and its instance (561). Group 1
took each out of ARCHITECTURE.md or reworded it to the code (2026-11-22).

**Statements the code contradicts**: the free pair `sdf.version`, which brodo 1 writes
`brodo.sdf.version` (573, already on the review's list); `stampo-param` and
`stampo-brep` depending on `thiserror` too, which §2 leaves out (36–38); a face's name
said not to name its composite (471). Group 1 corrected each (2026-11-22).

**Errors no test brings about**: `EvalError::UnsupportedTile`, `SourcesApart`, `NoNormal`
and `HermiteRefused`; a transform inside a difference's or an intersection's operands
refused as `Unsupported` (470), and a revolution meeting the axis along two runs (499),
each tested only by another route or not at all; `faces_at` refusing `PathTooLong`
(CHANGELOG.md:19); `evaluate_with_sources`'s budget (573); a TPMS's period and thickness
refused when not finite and positive (208). Group 2 (2026-11-22) brought six about in a
test and documented four as a defect's guards; `NoNormal` stays held by none. M3's
bracket at a voxel of 0.5 reaches it, where two operands' faces meet on the lattice
(Q29, 2026-11-27).

**Public values no test states**: `ReadLimits::DEFAULT`'s nodes, profile vertices and
pattern copies (277–278); `stampo_brep::ReadLimits::DEFAULT`, 64 MiB, 2¹⁶ faces, 2²²
triangles, 300 s (550); `Settings::DEFAULT_BAND` of 3 (302); `DEFAULT_HERMITE_STEPS` of
160 (345); `MAX_PATH` of 1024 (395); the cache file's version 3 (349). Tests use each by
name, so a changed value fails nothing. Group 3 (2026-11-22) asserted each by value, and
`DEFAULT_MAX_REGIONS`, `MAX_POINTS`, `MAX_OPERANDS` and the curve's 256 points with them.

**Claims held only by a weaker test** (`touches`) are listed in the tables; the ones a user
relies on most: a union's operands keeping their order (267), the face numbering of a
scroll's pieces (491) and of an extrusion (479), and STL coordinates in units other than
millimetres (311). Group 4 (2026-11-22) made those four and a union's split tiles (304) fail when false, moved fifteen
rows with nothing of stampo's to test to scope, and left eighteen to the code's reading.

## ARCHITECTURE.md §1–3

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 8 | Pure Rust: no C compiled into any member | `checks.sh` `cc_reached` (controls.sh) | checks | catches the `cc` crate; a prebuilt `-sys` link would pass |
| 9 | A graph evaluates into an SDF | union.rs `every_voxel_is_the_smaller_reference_distance` | checks | |
| 10 | …into a mesh for making | mesh.rs `a_cylinder_is_closed_outward_and_near_its_surface` | checks | |
| 10 | …into a B-rep | stampo-brep write.rs `a_cylinder_is_its_radius_and_height` | checks | |
| 12 | A library; shapes are written in code | — | scope | |
| 12 | Shapes are viewed through files written: STL, STEP, GridView | acceptance_m3.rs, occt.rs | checks | no GridView file test |
| 13–30 | No viewer or GUI; no device nodes; no integration platform; out of scope: device procedures, judging manufacturability, importing meshes, the volume structure, numerical analysis; never SDF to B-rep | — | scope | 14 statements |
| 36 | `stampo-param` holds nodes, canonical form and serialization | canonical.rs `a_graph_read_back_writes_the_same_bytes` | checks | |
| 36 | …representability flags | represent.rs `a_tpms_is_sdf_only` | checks | |
| 36 | …templates | template.rs `a_template_expanded_is_its_shape_built_by_hand` | checks | |
| 36 | `stampo-param` depends on serde, serde_json, sha2, thiserror alone | — | none | no allow-list of outside dependencies; the rules stage, group 5 |
| 37 | `stampo` evaluates SDFs, Booleans, meshes, measurements, sources | union.rs, mesh.rs, thickness.rs, source.rs | checks | |
| 37 | `stampo` slices | — | corrected | taken out, group 1: slicing is brodo's, used in tests alone |
| 37 | `stampo` depends on `stampo-param` and brodo alone | `workspace.py` layers | scope | the layers' rule, the rules stage; group 4 |
| 38 | `stampo-brep` builds a B-rep and writes STEP | write.rs `the_step_text_is_an_exchange_structure` | checks | |
| 38 | …reads STEP back as a triangulation by face | read.rs `a_cylinder_reads_back_named_closed_and_in_the_unit_asked` | checks | DRAWEXE, push stage |
| 38 | …depends on `stampo-param`, `stampo` and arris | `workspace.py` layers | scope | the layers' rule, the rules stage; group 4 |
| 38 | OpenCASCADE is run as a program, not linked | read.rs `reading_is_refused_before_or_without_opencascade`; `cc_reached` | checks | |
| 40 | The crates' order is Rule 11's, in `project.py` | `workspace.py` (LAYERS), selftest | checks | |
| 43 | brodo comes from crates.io | `deny.toml` sources; `workspace.py` | checks | |
| 45 | brodo's release is recorded in ROADMAP.md §1 | — | scope | a record, by review |
| 49 | brodo's Topology, Field, Grid, GridView and file format are used | union.rs | scope | brodo's types and writer, tested by brodo; group 4 |
| 49 | PNG output in tests alone | impeller.rs `cross_sections_keep_their_golden_pixels` | touches | left to the code's reading, group 4 |
| 49 | brodo's PNG and VTK features are left out | gate's `png` step | checks | VTK unchecked |
| 50 | colino imports meshes, on the user's side | — | scope | |
| 54–62 | The documents, licences, settings and records lie where listed | `documents.py` | scope | a layout, `documents.py`'s; group 4 |
| 63 | `scripts/audit/` and `scripts/hooks/` hold the audit and hooks | `documents.py`, selftest | checks | |
| 65 | `crates/` holds every member but xtask | `workspace.py` | checks | |
| 66 | Golden images in `crates/*/tests/golden/` | impeller.rs golden test | checks | |
| 67 | Nothing depends on xtask | `workspace.py` (TOOLS) | checks | |
| 68 | `spikes/` never joins the build | `workspace.py` | checks | |
| 69 | `fuzz/` is its own workspace | `workspace.py` | checks | |
| 70 | `target/` and `out/` are ignored by git | — | scope | `.gitignore` alone |

## ARCHITECTURE.md §4.1 Nodes

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 77 | A shape is a declarative graph of generic nodes | graph.rs `a_valid_cylinder_is_added_and_read_back_bit_for_bit` | scope | a statement of design; group 4 |
| 81 | Scalars: variables, constants, expressions | scalars.rs, expr.rs `values_are_as_worked_out_by_hand` | checks | |
| 82 | Curves: B-splines, Béziers, arcs, polylines | curve.rs unit tests | checks | one NURBS kind; arcs as circles |
| 83 | Laws: a value along a curve's parameter | law.rs `a_law_of_several_spans_is_its_basis_sum` | checks | |
| 84 | Frames and maps: cylindrical, meridional, local frames | meridional.rs `the_map_keeps_angles` | corrected | local frames taken out, group 1: no frame node |
| 85 | Surfaces: sweeps, lofts, revolutions, mapped | ruled.rs | corrected | reworded to the ruled surface, group 1; scrolls listed as solids |
| 86 | Solids: thickening, revolution, extrusion, CSG | thickening.rs, revolution.rs, extrusion.rs, difference.rs | checks | |
| 87 | Circular and linear patterns | pattern.rs, linear.rs | checks | |
| 88 | SDF-only: TPMS, blends, shells, lattices, implicit functions | represent.rs | corrected | lattices and implicit functions taken out, group 1 |
| 90 | Node kinds are one closed enum | — | scope | the compiler's |
| 91–95 | One append-only Vec, `NodeId` its index; operands added before; acyclic; checked when added, a refusal not added; an unknown id an error | graph.rs unit tests; cylinder.rs `an_unknown_root_is_the_graphs_error` | checks | the walk's depth untested |
| 98–99 | Each node one `Kind`; a wrong kind refused as `WrongKind` | curves.rs, laws.rs, path.rs, ruled.rs | checks | |
| 100–103 | A curve is a NURBS checked when added: degree 1–25, knots, weights; conics exact | curves.rs, meridional.rs | checks | knots' finiteness untested |
| 103–104 | `Curve::circle`, `polyline`, `through` at chord length | curve.rs | checks | |
| 105–108 | A law is a scalar NURBS; `linear`, `constant`, `through`; `law::value` by de Boor | laws.rs, law.rs | checks | `constant`'s domain untested |
| 109–111 | Interpolation: 2 to 256 points, parameters increasing, knots averaged, elimination replayed bit for bit | interpolate.rs unit tests; curve.rs; law.rs | checks | |
| 113–116 | The meridional map: ρ above zero, dm′ = dm/ρ, conformal | meridional.rs | checks | |
| 116–119 | m′ by Gauss–Legendre to 10⁻¹⁴; its inverse by Newton and Chebyshev | meridional.rs | touches | accuracy held, the scheme not; left to the code's reading, group 4 |
| 120–122 | `OnMap` and a path's one-sided derivative | path.rs | checks | |
| 124–125 | A ruled surface and its nearest point | ruled.rs | checks | |
| 128–131 | Thickening: L ≥ 1, φ = d − τ/2, law above zero | thickening.rs, laws.rs | checks | |
| 131 | A thickening's box | thickening.rs | touches | fails only if too small; left to the code's reading, group 4 |
| 132 | A non-solid root is `NotASolid` | curve.rs, law.rs | checks | map, path, surface roots untested |
| 133–139 | `curve::point`, `nearest` (and `NotConverged`), `tangent` | curve.rs, nearest.rs, tangent.rs | checks | |
| 143–149 | Values and scalars; formulas: names, 1024 operands, checked on their value | scalars.rs | checks | |
| 145 | `Node::operands` lists scalars after the rest | scalars.rs `a_node_s_scalars_come_after_its_other_operands` | checks | group 5 |
| 152 | Lists of numbers stay plain numbers | — | scope | the type's |
| 153 | A cylinder on the z axis | cylinder.rs | checks | |
| 157–166 | Profiles: polygon or closed curve; clamped, closed, ρ ≥ 0, runs on the axis; distance and sign | curves.rs, curve_profile.rs, sphere.rs, nearest.rs, corners.rs | checks | an unclamped curve untested |
| 169 | A curve's turn by its samples' area | curve_profile.rs `a_clockwise_circle_gives_the_same_cylinder` | checks | |
| 169 | A curve's distance found once per column | — | scope | performance |
| 170 | A polygon by even-odd, nearest edge | extrusion.rs, revolution.rs | checks | |
| 172 | A self-crossing polygon refused by a line sweep | graph.rs, crossing.rs | checks | |
| 175–176 | A self-crossing curve refused by its samples, which may miss a crossing | curve_profile.rs `a_curve_crossing_itself_is_refused` | checks | the miss is a stated limit |
| 178–182 | Revolution and cylinder distances | revolution.rs, cylinder.rs, extrusion.rs | checks | |
| 185–188 | Union of two or more, an id repeated; difference; intersection | graph.rs, union.rs, difference.rs, intersection.rs | checks | |
| 189–192 | Transform p ↦ t + R·M·(s·p), field s·φ(G⁻¹p) | transform.rs | checks | the whole order, and a scalar value, untested |
| 192–199 | Scroll: at most a turn, scale above zero, its field, L ≥ 1 | scroll.rs, laws.rs | checks | |
| 199 | A scroll's profile keeping off the axis is not checked | — | scope | a stated non-check |
| 199–203 | Circular and linear patterns; a grid; the reader's copies limit | graph.rs, pattern.rs, linear.rs, canonical.rs | checks | zero step and count untested |
| 204–206 | Primitives add extrusions and revolutions | primitives.rs, sphere.rs | checks | |
| 207–210 | TPMS: kinds, max(solid, sheet), SDF-only, Hermite data | tpms.rs, represent.rs | checks | |
| 208 | A TPMS's period and thickness finite and positive | represent.rs `a_tpms_s_period_and_thickness_are_finite_and_positive` | checks | group 2 |
| 212–216 | Instances placed at G·Rz(α); copies' angles; a transform's operand; k·step | transform.rs, linear.rs, pattern.rs | checks | |
| 218–220 | At most 2²⁰ placements; a sheet placed as a shape is | transform.rs, linear.rs, tpms.rs | checks | |
| 221 | Copies taken one at a time against the budget | budget.rs `a_pattern_of_many_copies_is_refused_holding_little` | checks | |
| 222 | Instances evaluated in id order | — | none | not observable but by the first error; left to the code's reading, group 5 |
| 223 | A placed shape's box and band | transform.rs `a_scale_below_one_keeps_the_band` | checks | |
| 224 | A grid moved to its last user | union.rs | scope | not observable; group 4 |

## ARCHITECTURE.md §4.2–4.6

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 229–233 | A composite is its template's subgraph; another parameter, another shape | template.rs `a_template_expanded_is_its_shape_built_by_hand` | checks | |
| 234 | Any number a node holds may be a scalar | scalars.rs | touches | cylinder and pattern alone; left to the code's reading, group 4 |
| 236–241 | Templates: solid root, defaults, overrides, `UnknownParameter`, `NotAParameter`, written expanded | template.rs, acceptance.rs | checks | a composite in a pattern untested |
| 242 | A source does not say its composite | — | scope | a stated limit |
| 248 | Every node has both evaluations or a flag | represent.rs | touches | left to the code's reading, group 4 |
| 249–254 | `has_brep`; the flag propagates; only reached nodes count; `brep` takes a `Brepable` alone | represent.rs; stampo-brep `brep` doctest and `compile_fail` doctest | checks | |
| 254 | Only `representation` makes the two types | — | scope | privacy |
| 261–262 | Canonical form, stable hash; untrusted | canonical.rs, acceptance.rs | checks | |
| 265–266 | Only reached nodes, alike written once | canonical.rs | checks | |
| 265 | Numbered in depth-first finish order | acceptance.rs golden bytes | checks | by regression alone |
| 267 | A union keeps its operands' order | seeds.rs `a_union_s_operands_keep_their_order` | checks | operands swapped, group 4 |
| 268–271 | Hex floats, −0 as +0, format 3, values, formulas' text, SHA-256 | canonical.rs, minus_zero.rs, scalars.rs, acceptance.rs | checks | |
| 273–275 | Unknown fields and kinds, a bad float refused; nodes checked as added; non-canonical read | canonical.rs | checks | the name in the error unasserted |
| 277 | `read_with` takes the caller's limits | canonical.rs `each_limit_takes_its_most_and_refuses_one_more` | checks | |
| 277–278 | Defaults: 16 MiB, 100 000 nodes, 100 000 vertices, 10 000 copies | seeds.rs `the_documented_limits_hold_their_values` | checks | group 3, with 256 points a curve, `MAX_POINTS` and `MAX_OPERANDS` |
| 278 | Default 256 control points | canonical.rs `a_curve_s_points_are_held_to_the_limit` | checks | |
| 280–281 | Bytes refused before parsing; `OverLimit` naming the limit | canonical.rs | checks | |
| 285 | Evaluators generic over `Scalar` | layers.rs, point.rs | scope | the compiler's; group 4 |
| 286–289 | Dual numbers give ∂φ/∂p for a design parameter | — | corrected | reworded to x, y and z, the parameter's sensitivity M8's, group 1 |
| 291–294 | `rhai` scripts, excluded from caching | — | corrected | taken out, Q5's, group 1 |

## ARCHITECTURE.md §5.1–5.3

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 302 | f32 narrow band in brodo's convention 2, leaves and tiles; voxel i at i·h, sampled at its centre; clamped values; `brodo.sdf.version` = 2 | convention.rs `the_sdf_meets_brodo_s_convention`; interface.rs | checks | |
| 302 | The band defaults to 3 voxels | interface.rs `the_documented_defaults_hold_their_values` | checks | group 3 |
| 302 | A value not finite is `NotFinite` | layers.rs `a_value_not_finite_is_refused` | checks | a unit test |
| 303 | Regions classified by φ at their centres; a thickening by L·R | convention.rs, thickening.rs, scroll.rs | checks | |
| 304 | Booleans per leaf; difference's and intersection's tiles and leaves | union.rs, difference.rs, intersection.rs | checks | |
| 304 | A union's tiles made and split | union.rs `a_union_s_leaves_are_both_operands_leaves` | checks | by the topology, group 4 |
| 304 | A voxel's source decides, the first on a tie | source.rs, intersection.rs, difference.rs | checks | |
| 304 | A tile larger than a leaf is an error naming it | — | corrected | no input reaches it, every tile added at a leaf's level; documented as a defect's guard, group 2 |
| 304 | Blends: radius, rolling ball, its band, budget, narrowing, sources, no B-rep | blend.rs, band.rs, represent.rs, hermite_blend.rs | checks | |
| 304 | A blend computed in f64; it differs only within r | blend.rs | touches | left to the code's reading, group 4 |
| 304 | No Lipschitz constant for a blend | — | scope | a stated non-property |
| 305 | Shells: thickness, wall, 0.35 voxel at an edge, sources, budget, 16 nested | shell.rs, represent.rs, nested_shells.rs, hermite_shell.rs | checks | |
| 305 | A shell's leaves past the band made tiles | shell.rs | touches | left to the code's reading, group 4 |
| 306 | `offset`, `closing`, `opening`; no hash kept; refusals | offset.rs | checks | no Hermite data, untested |
| 306 | Evaluation redistances nothing | union.rs | checks | |
| 307 | TPMS: sheet distance, its box grown | tpms.rs | checks | |
| 307 | The TPMS box counted before allocating | budget.rs `a_tpms_s_box_is_counted_before_it_is_made` | checks | group 5 |
| 307 | A lattice's beams binned per leaf | — | corrected | taken out, group 1 |
| 308 | A surface's nearest point, then the thickness | thickening.rs, ruled.rs | checks | |
| 309 | Surface nets: vertices, quads outward, closed | mesh.rs | checks | |
| 309 | Only cells whose lowest corner is in a leaf; serial | mesh.rs | scope | structure and performance; group 4 |
| 310 | Slicing to the CLI format on any axis | — | corrected | taken out, group 1 |
| 311 | Binary STL, unit normals; a named mesh by R1; a face's own STL | mesh.rs, named.rs | checks | header unasserted |
| 311 | STL in the settings' unit | mesh.rs `an_stl_is_in_the_settings_unit` | checks | mm, cm and in, group 4 |
| 312 | No making rule or threshold held | — | scope | |
| 312 | `thin_walls`, at most twice the band | thickness.rs | checks | |
| 312 | A seam, and walls up to twice the offset, may be reported | — | scope | a stated caveat |
| 314 | Lipschitz above 1 by interval arithmetic or a declared constant | thickening.rs | corrected | taken out, group 1: the declared constant, stated at the thickening and the scroll |
| 319–330 | Sources: beside the SDF, recorded at each min/max, the same SDF, by instance and turn, placement, `Beyond`, ties | source.rs, difference.rs, intersection.rs, transform.rs | checks | a scaled placement untested |
| 331 | brodo's `Grid` holds one field | — | scope | brodo's, not read |
| 332 | Sources a u32 grid edited alike | source.rs | touches | left to the code's reading, group 4 |
| 333 | A mismatch is `SourcesApart` | source.rs `an_sdf_not_its_sources_is_refused` | checks | a `Sourced` given another SDF, group 2; within evaluation a defect's guard |
| 334 | Sources double the edits | — | scope | performance; group 5 |
| 339–340 | Shown through brodo's PNG or VTK, STL and STEP; no viewer | impeller.rs, mesh.rs, acceptance.rs | scope | brodo's outputs; group 4 |

## ARCHITECTURE.md §5.4 Hermite data

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 345–346 | `with_hermite`, 0 steps refused; none without it; the SDF unchanged | hermite.rs `too_few_steps_are_refused`; blend.rs, shell.rs, named.rs | checks | |
| 345 | 160 steps by default | interface.rs `the_documented_defaults_hold_their_values` | checks | group 3 |
| 346 | On the SDF's topology | hermite.rs | touches | left to the code's reading, group 4 |
| 347–350 | brodo's `Hermite` in the `Sdf`; written by its cache writer; set metadata `hermite`, no `brodo.sdf.version`, else the SDF's | hermite.rs, sphere.rs | checks | |
| 349 | brodo's format version 3 | — | scope | brodo's writer's |
| 350 | Made exactly for every shape and join | hermite.rs, hermite_blend.rs | checks | not every shape |
| 353–361 | The pointwise evaluator: one field shared, bit for bit at voxel centres, sheets and shells kept | point.rs unit tests, tpms.rs | checks | |
| 359 | A sheet's search through cubes of half its reach | — | none | left to the code's reading, group 5 |
| 363–367 | Corners, signs, crossings by bisection, `NotConverged` | hermite.rs, hermite_blend.rs | checks | |
| 364 | A tile's sign, the background outside | hermite.rs | touches | left to the code's reading, group 4 |
| 367 | Taken at the bracket's middle | hermite.rs | touches | left to the code's reading, group 4 |
| 369–370 | The normal: the chosen term's gradient by dual numbers, a unit within 10⁻⁶ | point.rs, hermite.rs, sphere.rs | checks | |
| 370–372 | The face's normal as fallback; at a vertex the edges' sum | hermite.rs | touches | left to the code's reading, group 4 |
| 373 | No candidate: `NoNormal` | — | none | documented, group 2; reached by M3's bracket at 0.5 and six voxels more, held by no test (Q29, 2026-11-27) |
| 373 | A closed curve's normal at its nearest point | hermite.rs, sphere.rs | checks | |
| 377–379 | Thickenings, scrolls and their blends by central differences | hermite.rs, hermite_blend.rs | checks | |
| 378 | Steps of 10⁻³ voxel, else 10⁻² | — | none | left to the code's reading, group 5 |
| 381 | A TPMS sheet's normal | tpms.rs | checks | |
| 384 | A TPMS falls back to its face's normal | — | none | left to the code's reading, group 5 |
| 385–390 | A shell's outer and inner normals | hermite_shell.rs | checks | |
| 392–397 | Groups by path: composite, copy, transform; `MAX_PATH` and `PathTooLong`; kind, node, face | hermite.rs, named.rs | checks | |
| 395 | `MAX_PATH` is 1024 | interface.rs `the_documented_defaults_hold_their_values` | checks | group 3 |
| 397–405 | Faces of cylinders, extrusions, revolutions, curves, thickenings, scrolls, TPMSs | hermite.rs, tpms.rs | checks | partly |
| 398 | A cylinder's tie goes to the side | named.rs `a_cylinder_s_tie_goes_to_its_side` | checks | group 5 |
| 405–410 | A blend's fillet and its normal; elsewhere its hard Boolean; a shell's inner group | hermite_blend.rs, hermite_shell.rs | checks | paths unexercised |
| 412 | The first path depth-first | hermite.rs `groups_are_named_by_their_paths` | checks | |
| 414–415 | One path kept; groups numbered from 1 | hermite.rs | touches | left to the code's reading, group 4 |
| 416 | Only faces crossed get groups | hermite.rs | checks | |
| 417 | The same at any thread count | hermite.rs, tpms.rs | checks | |
| 417 | brodo checks the set | hermite.rs | touches | left to the code's reading, group 4 |
| 418 | brodo's refusal is `HermiteRefused` | — | corrected | no input reaches it; documented as a defect's guard, group 2 |

## ARCHITECTURE.md §6 B-rep and STEP

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 422–423 | Built and written by arris; vertices, edges, faces, pcurves | write.rs `the_step_text_is_an_exchange_structure`, `each_pcurve_lies_where_its_edge_runs` | checks | |
| 424 | Each solid passes arris's fast check, else `Kernel` | write.rs `solids_apart_have_no_b_rep_in_common` | corrected | `Kernel` brought about by arris's Boolean; its fast check on a solid stampo assembled documented as a defect's guard, group 2 |
| 425–432 | Full check in tests; sweeps' planes, cylinders, cones; faces per edge and span; fitted faces; pcurves exact | write.rs, fit.rs, occt.rs | checks | blade, scroll, torus too slow for the full check |
| 430 | No fitted face folds at a corner | write.rs | touches | left to the code's reading, group 4 |
| 433 | A plane's tolerance twice its farthest point | — | none | left to the code's reading, group 5 |
| 434–437 | Names and FILE_NAME inserted, ISO 10303-21 encoding; parts apart unless fused | step.rs unit tests, write.rs | checks | |
| 440–447 | Millimetres; faces named by the SDF's face, as Hermite data and the named mesh, numbered as the SDF numbers; paths by node and placement; a thickening's four names | write.rs, names.rs, acceptance_m4b.rs, occt.rs | checks | DRAWEXE for the read-back |
| 449 | The SDF's nearest point never at t = 0 or 1 | names.rs | touches | left to the code's reading, group 4 |
| 449–453 | Solids are the instances reached, placed; each once; ordered | write.rs | checks | ordering by general part untested |
| 453–459 | At most 1024 instances, 2²⁰ points, 2¹⁶ faces, counted first | write.rs, lib.rs unit test | checks | |
| 461–469 | Replayed elimination; copies turned bit for bit; scaled; mirrored; names carried | interpolate.rs, write.rs, occt.rs, names.rs | checks | |
| 470 | A transform within a difference's operands is `Unsupported` | write.rs `a_transform_cut_from_or_kept_in_is_refused` | checks | group 2 |
| 471 | A name does not say its composite | write.rs `a_composite_is_its_root` | corrected | false, taken out, group 1: the path names it, as the test asserts |
| 472–473 | The same bytes; FILE_NAME the hash at 1970 | write.rs | checks | |
| 474–476 | A thickening's 42 patches, six a corner; a cylinder's three faces | write.rs | checks | |
| 475 | Bicubic patches through at most 17 × 33 points | — | none | left to the code's reading, group 5 |
| 477–482 | Profiles cut at spans; one span one edge; extrusions; revolutions, poles | write.rs | checks | |
| 479 | An extrusion's face order: bottom, sides, top | write.rs `an_extrusion_s_faces_are_bottom_sides_top_in_order` | checks | names and planes in order, group 4 |
| 485–495 | Scrolls: fitted sides, pieces at knots, ends, a full turn's seam, winding, crossing refused, cones at an apex | write.rs | checks | |
| 489 | At least a point every π/64 and five a piece | write.rs | touches | left to the code's reading, group 4 |
| 491 | A scroll's face order | write.rs `a_scroll_s_faces_are_sides_start_end_in_order` | checks | names and corners in order, group 4 |
| 498 | A lone vertex on the axis refused when added | curves.rs `a_turned_profile_meets_the_axis_along_runs_alone` | checks | |
| 499 | Two runs along the axis have no B-rep | write.rs `a_profile_of_two_runs_along_the_axis_has_no_b_rep` | checks | group 2 |
| 501–505 | A scroll near the axis, scaled to nothing, or not closing refused; the Bernstein bound | write.rs, clear.rs | checks | the 52 halvings untested |
| 506–511 | Differences and intersections: one solid, names kept, operands refused by name | write.rs | checks | |
| 514 | Nothing in common refused as `Kernel` | write.rs `solids_apart_have_no_b_rep_in_common` | checks | touching faces untested |
| 515–519 | 200 faces to cut, 52 to intersect, counted first | write.rs | checks | |
| 516 | A difference counted once however copied | write.rs | touches | left to the code's reading, group 4 |
| 521 | Cut faces count toward 2¹⁶ | — | none | a large shape needed; left to the code's reading, group 5 |
| 522 | Any other node `Unsupported` | write.rs, acceptance.rs | checks | |
| 526–531 | `Brep::fused`, 300 faces counted first | write.rs | checks | |
| 529–533 | Lumps apart; one solid as is; faces not counted; a refused fusion | write.rs `one_solid_fused_is_kept_as_it_is` | checks | one solid as is alone, group 5; lumps written apart are arris's writer's; the inputs' faces not counted and a refused fusion left to the code's reading |
| 535 | A union is no difference's operand | write.rs | checks | |
| 538 | Only `stampo-brep` reads or writes STEP | — | scope | |
| 539 | DRAWEXE from the PATH or `with_program`, else `NoProgram` | read.rs | checks | |
| 540 | DRAWEXE in a scratch directory, on a copy | read.rs `the_program_runs_apart_on_a_copy` | checks | without DRAWEXE, group 5 |
| 542–557 | Triangulated by face, names, f32 points by bits, units, degenerate triangles out, limits, result line, STL lengths, closure, `TooFine`, stopped at its seconds, files read within limits | read.rs unit and DRAWEXE tests, acceptance.rs, seeds.rs | checks | |
| 550 | `ReadLimits::DEFAULT` 64 MiB, 2¹⁶ faces, 2²² triangles, 300 s | read.rs `the_documented_limits_hold_their_values` | checks | group 3, without DRAWEXE |
| 558 | `take` public for fuzzing | seeds.rs | scope | visibility, the compiler's; group 4 |
| 559–562 | colino's meshes; no Booleans of read B-reps; `UNTRUSTED_INPUT` | — | scope | |
| 561 | An unreadable file refused naming its entity and instance | — | corrected | reworded to `ReadError`'s variants, group 1 |

## ARCHITECTURE.md §7–8

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 569–572 | Input graph and settings; outputs SDF, Hermite data, STL, measurements, sources, STEP; deterministic; a stable hash | interface.rs, hermite.rs, mesh.rs, thickness.rs, source.rs, write.rs, determinism.rs, impeller.rs | checks | "chosen outputs" is `with_hermite` alone |
| 570 | A GridView file | acceptance.rs | scope | brodo's writer; the round trip measured bit for bit (2026-11-22), nothing of stampo's to break; group 4 |
| 573 | `evaluate` gives a `Sdf`; units; voxel to corner; budget 2²², at most 2³² − 1, counted first, once a path; joins' budget | interface.rs, unit.rs, budget.rs | checks | |
| 573 | The free pair `sdf.version` | interface.rs `the_metadata_carries_the_graphs_hash_and_format` | corrected | reworded to `brodo.sdf.version`, which the test asserts, group 1 |
| 573 | `evaluate_with_sources` counts the budget alike | budget.rs `a_cylinder_with_its_sources_takes_its_216_regions_and_no_fewer` | checks | group 2 |
| 573 | `stampo` re-exports brodo | interface.rs `brodo_is_named_through_stampo` | checks | group 5 |
| 574 | A failure names the node; brodo's refusals name none | laws.rs, budget.rs | checks | |
| 582–587 | \|∇φ\| ≈ 1; φ = 0 on analytic shapes; Booleans, blends, shells by closed forms; determinism; golden images; thin walls; SDF-only refused at compile time | cylinder.rs, sphere.rs, primitives.rs, union.rs, blend.rs, shell.rs, determinism.rs, impeller.rs, thickness.rs, the `compile_fail` doctest | checks | \|∇φ\| on the cylinder alone |

## README.md

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 3 | A pure-Rust engine evaluating graphs into an SDF, a mesh and a B-rep | `cc_reached`; convention.rs, mesh.rs, write.rs | checks | |
| 9 | Apache-2.0 or MIT | `Cargo.toml` | none | the project's own licence unchecked; the rules stage, group 5 |
| 16–19 | Hooks installed, scanning commits, checking messages, gating pushes | the gate's hooks step; selftest | checks | the pre-push hook itself untested |
| 22–27 | The toolchain pin; the tools; personal rules; the forbidden-sources list | the gate's Toolchain and Tools steps; selftest | checks | |
| 32–38 | The gate's command; building and testing | — | scope | commands |

## CHANGELOG.md

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 3 | Each break listed under its version | — | scope | |
| 11–16 | 0.7.0: STEP face names are the SDF's; pieces share; encoded | write.rs, names.rs, acceptance_m4b.rs | checks | |
| 17–18, 21 | `MAX_PATH`; Hermite data, the named mesh, `FaceNames`, `brep` refuse; the SDF made | named.rs, hermite.rs, write.rs | checks | the value 1024 unasserted |
| 19 | `faces_at` refuses `PathTooLong` | named.rs `a_path_past_the_most_bytes_is_refused` | checks | group 2 |
| 25–26 | 0.6.0: `through`, `InterpolationError`, `MAX_POINTS` | curve.rs, law.rs | checks | |
| 26 | 0.6.0 changes no output | impeller.rs | scope | a version's record; group 4 |
| 32–40 | 0.5.0: Blend, Shell, the format 3, nested shells, Hermite groups of fillets and inner surfaces | blend.rs, shell.rs, canonical.rs, nested_shells.rs, hermite_blend.rs, hermite_shell.rs | checks | |
| 33 | An earlier version refuses the new kinds by name | canonical.rs | scope | a version's record; group 4 |
| 45–55 | `JoinsOverBudget`; a long chain refused first; laws above zero; `NotFinite` | budget.rs, laws.rs, layers.rs | checks | read's refusal of a law tested on a cylinder |
| 58–64 | Revolutions on the axis; a path's corner derivative | sphere.rs, path.rs | checks | |
| 68 | A blend of a numeric shape has Hermite data | hermite_blend.rs | checks | |
| 69 | A difference less a thickening or scroll has Hermite data | hermite.rs `a_difference_less_a_thickening_has_hermite_data` | checks | a thickening's, group 5; a scroll's, by the same code, left to the code's reading |
| 70–76 | Central differences; a thickening's B-rep turned right | hermite.rs, write.rs | scope | a version's record; group 4 |
| 81–97 | brodo 1: its types, `brodo.sdf.version` 2, Hermite version 3, `hermite_meta`, readers | convention.rs, interface.rs, hermite.rs, sphere.rs | checks | `HermiteView::crossing` and `HermiteRefused`'s axis untested |
| 103–116 | 0.4.0: Intersection, Transform, LinearPattern; errors; curve points; one run on the axis | intersection.rs, transform.rs, linear.rs, canonical.rs, curves.rs, sphere.rs | checks | |

## TESTING.md

What a script or test it names does now; its rules are the review's later stage.

| Where | Claim | Held by | Strength | Note |
| :--- | :--- | :--- | :--- | :--- |
| 12–14 | Golden pixels compared decoded; determinism serially and in parallel | impeller.rs, determinism.rs | checks | |
| 25 | Test files in `src/`, and `#[ignore]` without "needs" | `checks.sh`, controls.sh | checks | |
| 26 | Every test listed; `--update`; lists and tests compared both ways; a name lost needs an ADR | `tests.py`, `commit_msg_check.py`, selftest | checks | the listing itself has no known-answer case |
| 27 | `break_once.py` refuses, restores, breaks scripts; the commit's break line | `break_once.py`, `commit_msg_check.py`, selftest | checks | a break that does not apply has no case |
| 30 | Fuzz: 900 s, accepted counts, lock files, `fuzz/` checked | `fuzz.py`, `workspace.py`, selftest | checks | the 900 s held by nothing |
| 34 | `png` not reached; the probe run and timed, stopped past 60 s or 4 GB | `checks.sh`, `boundary.py`, selftest | checks | |
| 35 | T11: a test writing a template's STL calls `thin_walls` | the gate's T11 grep | scope | a rule, the rules stage; group 4 |
| 37 | `timed.py` refuses a loaded machine and a build, keeps its log, prints loads; `time` blocked; reports' times | `timed.py`, `claude_guard.py`, `reports.py`, selftest | checks | |
| 47 | `fuzz/Cargo.toml` by hand; `cargo fuzz init`'s fault | — | scope | cargo-fuzz's behaviour, not read |
| 79–98 | The fuzz command, dictionaries, seeds read as accepted, findings | `fuzz.py`, seeds.rs, expr.rs | checks | the command unchecked against the text |
| 84, 94 | Figures of 2026-10-22 and 10-24 | — | scope | history |
| 108–110 | 80 s of CPU, 2 GB; DRAWEXE tests at push and version; 300 s | `tests.py`, selftest | checks | |
| 116–119 | Versions inherited; ROADMAP's last row; tags at the version stage | `workspace.py`, selftest | checks | |
