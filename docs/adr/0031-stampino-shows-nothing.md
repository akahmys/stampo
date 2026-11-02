# ADR-0031: stampino shows nothing

- **Status**: Accepted
- **Date**: 2026-11-02

## Context

ARCHITECTURE.md had shapes viewed in brodo's `piatto`, and `show(&grid)` writing a
`GridView` file for `piatto` to show, listed under M3 and later. brodo does not build
`piatto` until a user asks for a viewer, or for drawing to embed, or grids too large for VTK
and `.vdb` must be looked at (its ROADMAP.md B-021 and ADR-0018, read at its commit
`8ce0e40`, tag v0.8.1, 2026-11-02; verified). No `show()` was written. Shapes have been
checked by slice PNGs, STL and STEP, and no need of a viewer is recorded.

A grid stampino evaluates is brodo's `Grid`, and stampino re-exports brodo. A user turns
on brodo's own outputs by naming the same brodo with a feature: stampino's tests do so for
`slice-png` as a dev-dependency, and call `brodo::slice` directly
(`crates/stampino/tests/impeller.rs`).

Two ways were put to the owner in the seventeenth retrospective:

- **(a)** `show()` writes files outside tools open: a slice as PNG, brodo's VTK, `.vdb`.
  Measured on a copy of the tree (2026-11-02, `git archive HEAD`): brodo pinned at v0.8.1
  with its feature `vdb` in stampino's normal dependencies adds one crate, `lz4_flex`
  0.14.0 (features `std` and `alloc`); `cargo deny check` passes, and the gate's 228 tests
  pass, the golden images among them. Beyond that, `show()`, its tests and this record.
  It would be a second way to what a user already calls in brodo (PLANNING.md §2, 4), and
  would bring into stampino's normal build an output stampino itself does not need
  (TESTING.md T10).
- **(b)** `show()` leaves M3 and later.

## Decision

**(b)**, chosen by the owner (2026-11-02). stampino shows nothing and writes no file for a
viewer. A grid is looked at through brodo's outputs, which the user calls with brodo's
features; a part through its STL or STEP. ARCHITECTURE.md §1, §2 and §5.3 say so, and
`show()` leaves ROADMAP.md §2.

## Consequences

brodo's pin stays at v0.7.0; the measurement above is what raising it to v0.8.1 cost at
this commit. If brodo builds `piatto` on a user's request, or a user asks stampino to show
a shape, a viewer is planned anew, this record amended.
