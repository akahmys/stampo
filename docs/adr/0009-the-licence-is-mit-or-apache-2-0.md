# ADR-0009: The licence is MIT OR Apache-2.0

- **Status**: Accepted
- **Date**: 2026-10-20

## Context

The design proposed a permissive licence, MIT OR Apache-2.0, the same as brodo's. The
project template the harness came from leaves the choice to the first milestone.

## Decision

- `license = "MIT OR Apache-2.0"` in `[workspace.package]`, inherited by every crate, with
  `LICENSE-MIT` and `LICENSE-APACHE` at the root.
- The copyright holder is written as the owner's account name, as in brodo, since the
  owner's personal name may appear in no file (CODING.md Rule 14).

## Consequences

No milestone carries an item for the licence.
