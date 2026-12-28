# Architecture decision records

Why a rule or the design is the way it is. The design itself is in
[ARCHITECTURE.md](../../ARCHITECTURE.md); what needs a record is PLANNING.md §2.

## Writing one

- **One topic per record.** A later decision on a topic rewrites the record on it in
  place, its Date line adding the day it was rewritten; git keeps what it said before
  (ADR-0039 D7). A new record is for a new topic, for reversing an old one, or for
  superseding one whose amendments grew past reading, stating its rules as they stand.
- Records amended before 2026-11-20 keep their `## Amendment` sections and the Status
  `Amended`; `scripts/audit/documents.py` fails one marked `Accepted` holding an amendment.
- **Past tense**, under a page. If it needs more, the design belongs in ARCHITECTURE.md.
- A record is not deleted. A reversed or superseded one is marked `Superseded by ADR-NNNN`.

```
# ADR-NNNN: <the decision, as a statement>

- **Status**: Proposed | Accepted | Amended | Superseded by ADR-NNNN
- **Date**: YYYY-MM-DD

## Context
## Decision
## Consequences
```

A record is `Proposed` until the human accepts it.

## Index

| # | Decision |
| :--- | :--- |
| [0001](0001-the-rules-are-split-by-question.md) | The rules and the design are split by the question each document answers |
| [0002](0002-code-rules-held-by-the-compiler-and-clippy.md) | Code rules are held by the compiler and clippy, and Power of 10 is adopted in part |
| [0003](0003-commits-are-scanned-and-the-hooks-guarded.md) | Commits are scanned for secrets, personal data and outside paths, and the hooks are guarded |
| [0004](0004-a-retrospective-and-refactoring-close-every-milestone.md) | A retrospective and refactoring close every milestone |
| [0005](0005-dependencies-are-pure-rust-and-permissively-licensed.md) | Dependencies are pure Rust, permissively licensed, and declared once |
| [0006](0006-untrusted-input-is-fuzzed-outside-the-workspace-and-the-gate.md) | Untrusted input is fuzzed, outside the workspace and the gate |
| [0007](0007-copyleft-sources-are-never-read-and-other-projects-never-named.md) | Copyleft sources are never read, and the owner's other projects are kept in a local list, never named |
| [0008](0008-every-source-file-records-what-it-drew-on.md) | Every source file records what it drew on |
| [0009](0009-the-licence-is-mit-or-apache-2-0.md) | The licence is MIT OR Apache-2.0 |
| [0010](0010-cross-sections-are-checked-against-golden-images.md) | Cross-sections are checked against golden images |
| [0011](0011-stampo-is-a-generic-shape-engine-in-its-own-repository.md) | stampo is a generic shape engine in its own repository |
| [0012](0012-shapes-are-graphs-of-generic-nodes-and-devices-are-templates.md) | Shapes are graphs of generic nodes, and devices are templates |
| [0013](0013-representability-is-a-type.md) | Representability is a type |
| [0014](0014-output-is-bit-identical-and-graphs-hash-canonically.md) | Output is bit-identical, and graphs hash canonically |
| [0015](0015-evaluators-are-generic-over-the-scalar.md) | Evaluators are generic over the scalar |
| [0016](0016-graphs-are-rasterized-into-a-narrow-band-bounded-by-region-centres.md) | Graphs are rasterized into a narrow band bounded by region centres |
| [0017](0017-patterns-turn-their-operands-down-to-the-shapes-rasterized.md) | Patterns turn their operands down to the shapes rasterized |
| [0018](0018-step-is-read-and-written-by-stampo-brep-alone.md) | STEP is read and written by stampo-brep alone |
| [0019](0019-the-unit-of-length.md) | The unit of length |
| [0020](0020-hermite-data-beside-the-sdf.md) | Hermite data beside the SDF |
| [0021](0021-a-unit-ends-in-a-commit-pushed-through-the-gate.md) | A unit ends in a commit, pushed through the gate |
| [0022](0022-tests-are-broken-mechanically-and-checked-independently.md) | Tests are broken mechanically and checked independently |
| [0023](0023-plans-mark-their-claims-and-work-out-their-preconditions.md) | Plans mark their claims and work out their preconditions |
| [0024](0024-the-input-boundary-is-reviewed-before-each-version.md) | The input boundary is reviewed before each version |
| [0025](0025-wall-thickness-is-the-depth-on-the-medial-axis.md) | Wall thickness is the depth on the medial axis |
| [0026](0026-sources-name-shape-instances-in-a-grid-of-their-own.md) | Sources name shape instances, in a grid of their own |
| [0027](0027-expressions-are-arithmetic-and-basic-functions.md) | Expressions are arithmetic and basic functions |
| [0028](0028-a-thickening-declares-how-fast-its-field-changes.md) | A thickening declares how fast its field changes |
| [0029](0029-the-project-is-named-stampo.md) | The project is named stampo |
| [0030](0030-b-reps-are-written-by-arris-and-step-is-read-by-opencascade.md) | B-reps are written by arris, and STEP is read by OpenCASCADE |
| [0031](0031-stampino-shows-nothing.md) | stampino shows nothing |
| [0032](0032-the-band-is-kept-and-redistanced-only-past-it.md) | The band is kept, and redistanced only past it |
| [0033](0033-a-tpms-sheet-is-the-distance-to-its-mid-surface.md) | A TPMS sheet is the distance to its mid-surface, less half its thickness |
| [0034](0034-the-audit-scripts-share-one-module.md) | The audit's scripts share one module |
| [0035](0035-a-smooth-join-is-the-rolling-ball-and-its-b-rep-is-open.md) | A smooth join is the rolling ball, and its B-rep is left open |
| [0036](0036-a-shell-is-hollowed-by-the-distance-to-its-mesh.md) | A shell is hollowed by the distance to its mesh |
| [0037](0037-a-curve-through-points-is-interpolated-at-chord-length.md) | A curve through points is interpolated at chord length, a law at its abscissae |
| [0038](0038-a-mesh-triangle-is-named-by-the-face-deciding-its-edge.md) | A mesh's triangle is named by the face deciding its edge's crossing |
| [0039](0039-guards-stop-what-cannot-be-undone-and-checks-read-what-was-written.md) | Guards stop what cannot be undone, and checks read what was written |
| [0040](0040-retrospectives-are-due-by-count-and-times-are-taken-quiet.md) | Retrospectives are due by count, and times are taken on a quiet machine (supersedes 0004) |
| [0041](0041-tests-are-broken-by-a-tool-and-checked-independently.md) | Tests are broken by a tool and checked independently (supersedes 0022) |
| [0042](0042-plans-and-spikes-measure-before-they-claim.md) | Plans and spikes measure before they claim (supersedes 0023) |
| [0043](0043-the-input-boundary-is-reviewed-and-its-findings-bounded.md) | The input boundary is reviewed before each version, and its findings bounded (supersedes 0024) |
| [0044](0044-a-sample-on-a-tie-is-signed-by-a-fixed-direction.md) | A sample where φ is zero is signed by a fixed direction, and a test leaves P3 unjudged |
| [0045](0045-the-kernel-answers-a-point-s-side-and-its-nearest-boundary-point.md) | φ defines sign and zero set; Euclidean distance comes from the Hermite-QEF surface |
| [0046](0046-geometry-is-held-to-the-model-s-size-and-a-grid-to-its-resolution.md) | Computed geometry is held to the model's size, a grid's values to f32, and a grid's shapes to its resolution |
| [0047](0047-a-solid-s-mass-properties-are-weighted-by-phi-and-state-their-error-by-the-voxel.md) | A solid's mass properties are weighted by φ, and state their error by the voxel |
| [0048](0048-closed-voids-are-interior-air-components-of-the-sdf.md) | Closed voids are 6-connected interior air components of the SDF |
| [0049](0049-dual-contouring-with-qef-and-local-repair.md) | Dual Contouring with a QEF repairs self-intersections locally toward the cell mass point |
| [0050](0050-curves-in-space-are-3d-nurbs-producing-paths.md) | Curves in space are 3D NURBS producing Kind::Path |
| [0051](0051-a-sweep-follows-a-rotation-minimizing-frame.md) | A sweep follows a rotation-minimizing frame |
| [0052](0052-a-loft-blends-its-sections-linearly-in-a-sweep-s-frame.md) | A loft blends its sections linearly, in a sweep's frame |
| [0053](0053-grid-operations-sit-in-a-module-that-knows-no-graph.md) | Grid operations sit in a module of stampino that names nothing outside it, ready to move to brodo |
| [0054](0054-a-chamfer-cuts-at-its-distance-from-the-other-face.md) | A chamfer cuts at its distance from the other face, as a node of its own |
| [0055](0055-a-sensitivity-is-a-dual-number-in-p-carried-beside-the-graph-s-numbers.md) | A sensitivity is a dual number in p carried beside the graph's numbers, one-sided at a tie |
| [0056](0056-a-face-s-slope-is-read-from-hermite-normals-weighted-by-their-quads.md) | A face's slope is read from Hermite normals, each weighted by its quad's area |
| [0057](0057-a-region-s-visibility-is-read-by-rays-from-facets-against-the-dc-mesh.md) | A region's visibility is read by rays from facets against the Dual Contouring mesh |
| [0058](0058-m1-s-parts-are-measured-against-arris-s-b-rep-each-at-its-own-voxel.md) | M1's parts are measured against arris's B-rep, each at its own voxel |
| [0059](0059-a-beam-lattice-s-struts-are-listed-once-a-region-within-its-whole-cube-s-reach.md) | A beam lattice's struts are listed once a region, within its whole cube's reach |
| [0060](0060-booleans-voids-mass-offsets-shells-and-dual-contouring-go-to-pentola.md) | Booleans, voids, mass, offsets, shells and Dual Contouring's mesh go to pentola |
| [0061](0061-the-repository-is-public-takes-no-code-from-outside-and-takes-an-issue-as-a-report.md) | The repository is public, takes no code from outside, and takes an issue as a report |
| [0062](0062-the-public-api-is-what-a-user-needs-and-the-rest-is-internal.md) | The public API is what a user needs, and the rest is internal |
