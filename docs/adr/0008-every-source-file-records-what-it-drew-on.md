# ADR-0008: Every source file records what it drew on

- **Status**: Accepted
- **Date**: 2026-10-20

## Context

stampo is to be published under a permissive licence, and its field is full of copyleft
kernels. S1 stops a read before it happens but leaves no record of what was read. The design
asked for the references of each module to be kept in `PROVENANCE.md`; brodo keeps one per
file.

## Decision

- AGENTS.md S3: every `.rs` file under `crates/*/src/` and `xtask/src/` has a row in
  PROVENANCE.md naming what it drew on (a paper, documentation, permissively licensed code
  with its version and file, or `none`) and what for, written with the file.
- A module is a file in Rust, so "per module" became per file.
- `scripts/audit/provenance.py` fails a file with no row, a row with no file, and a blank cell.

## Consequences

Whether a row is true, nothing checks; review does. The rows are also where a later reader
finds which paper a method came from.
