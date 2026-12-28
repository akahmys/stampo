# ADR-0062: The public API is what a user needs, and the rest is internal

- **Status**: Accepted
- **Date**: 2026-12-28

## Context

Rust has no visibility between a crate's own and everyone's, so whatever `stampo-brep` took of
`stampo`, and `stampo` of `stampo-param`, was public: the table of placements, a sweep's
stations, the vector helpers, de Boor's rows, a node's role. A user could not tell these from
what was meant for them, and each change of one was a break to record. `cargo doc` listed 77
items of `stampo` and 91 of `stampo-param`. The rework's unit R9 asked what a user needs
(docs/review/rework.md).

## Decision

The owner accepted these on 2026-12-28.

- An item is public where a user building, evaluating, measuring or writing a shape needs it.
  The evaluators of curves, laws, maps, paths and ruled surfaces are such: a template's author
  asks where a curve runs.
- What only a crate above, or a test, takes is in the crate's module `internal`, marked
  `#[doc(hidden)]`; a method of a public type that is so is hidden in place. It may change in
  any version, with no line in CHANGELOG.md. An item in doubt is internal, since making it
  public later breaks nobody.
- The public evaluators work in `f64` and ask for no search settings. No code outside the
  tests asked for another scalar, and the search along a path is to be replaced (Q51).
  Evaluation inside stays generic (ADR-0015).
- `brodo` and `arris` are given again by the crates whose results hold their types, so that a
  user names the same version.

Rejected: a crate of their own for the evaluators, between `stampo-param` and `stampo`, which
would have been as public to a user as before; and hiding each item where it stood, whose
path would not have said at a call that it is internal.

## Consequences

- `cargo doc` lists 47 items of `stampo` and 74 of `stampo-param`.
- That an item newly public is one a user needs is held by nothing but review until the
  public API is compared between versions, before 1.0 (ROADMAP.md §4).
- A user can still name `internal`: it is hidden, not closed.
