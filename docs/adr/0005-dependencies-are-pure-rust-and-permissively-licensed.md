# ADR-0005: Dependencies are pure Rust, permissively licensed, and declared once

- **Status**: Amended
- **Date**: 2026-10-16

## Context

A dependency that compiles C brings a second toolchain and its failure modes into every
build. A copyleft dependency sets terms on the project's own licence before the project
has chosen one. Dependencies declared per crate drift apart in version and features.

## Decision

- No dependency compiles C or C++, checked by `cc` in `cargo tree` for each target listed
  in `scripts/audit/project.py`.
- `deny.toml` allows permissive licences only. A copyleft licence (GPL, LGPL, AGPL, MPL,
  EPL and the like) is added only by amending this record.
- Every dependency is declared once in `[workspace.dependencies]`, and a new external
  dependency is approved by the human before it is added.

## Consequences

A native library (MPI, a GPU runtime, a system library) needs an exception, by amending
this record and naming the crate.

## Amendment (2026-10-20)

stampo depends on brodo, a private repository of the owner's that is not on crates.io.

- `deny.toml`'s `allow-git` lists that one repository. Any other git source still fails.
- A git dependency is pinned by a full commit `rev`, checked by `scripts/audit/workspace.py`,
  so a branch moving never changes the build. Moving the pin is a change of its own.
- `.cargo/config.toml` sets `net.git-fetch-with-cli`, so cargo uses the credentials git has.
  It is a rule file: it could change how the build behaves.

A path dependency on a checkout beside the repository was rejected: it writes a directory
outside the project into the manifest (CODING.md Rule 14).

## Amendment (2026-10-22)

The fuzz target for `stampo-param` needs `libfuzzer-sys`, under `(MIT OR Apache-2.0) AND
NCSA`; NCSA, the University of Illinois/NCSA Open Source License, is LLVM's for libFuzzer.
The human decided:

- NCSA, a permissive licence, joined `deny.toml`'s allow-list.
- The audit runs `cargo deny check licenses` on `fuzz/` as well, its own workspace, which
  `cargo deny check` on the workspace never reached; before NCSA joined, it failed there.

## Amendment (2026-10-25, release tags)

brodo asks its users to pin a release tag (its ADR-0040). Measured (2026-10-25): cargo
takes brodo pinned by `tag = "v0.5.0"` and by the full `rev` of the commit that tag names
as two crates, `cargo tree -d` listing both, and a `GridMeta` from one is refused where the
other's is expected (E0308, Rust 1.98.1); so a user pinning the tag could not use stampo's
grids. The human decided that a git dependency whose project asks its users to pin a
release tag, named in `scripts/audit/project.py`'s `TAG_PINNED`, is pinned by `vX.Y.Z`
alone; `Cargo.lock` keeps the full commit the tag resolved to, so the same lock file is
still the same source. `scripts/audit/workspace.py` checks the form and the lock: with
brodo pinned by a tag the lock did not hold, by `main`, or by a branch, it failed.

## Amendment (2026-10-26, lockfiles)

Regenerating the fuzzer's and the spike's lockfiles while renaming the project moved
dependencies the rename did not touch; redone, the old lockfiles had their names replaced
and cargo resolved only what it had to. The human decided that a lockfile is never
regenerated (CODING.md Rule 20). Enforced by nothing.

## Amendment (2026-10-27, no exact versions)

stampino-param's exact pins, `serde_json = "=1.0.151"` and `sha2 = "=0.11.0"`, failed a
user's build beside a library asking `sha2` 0.11.1 or later; they became ranges (ADR-0014,
amended). The human decided that no dependency in `[workspace.dependencies]` is asked by an
exact `=` version, `Cargo.lock` holding the versions (CODING.md Rule 20).
`scripts/audit/workspace.py` checks it, in a version written alone or in a table: with the
two pinned exactly again, as before that change, one of them in a table, it found both and
failed; on the manifest since, none. `fuzz/` and
`spikes/`, which no user builds, are not checked, and keep their exact pins.

## Amendment (2026-10-27, truck)

`stampino-brep` builds B-reps with truck (ADR-0030): truck-modeling 0.6.0, and
truck-stepio 0.3.0 without its default features, its reading and derive macros. Measured
(2026-10-27, cargo-deny 0.20.2): `cargo deny check` fails its advisories on two crates
under truck's base, unmaintained, with no vulnerability: `cgmath` 0.18.0
(RUSTSEC-2026-0196), under truck-base, and `proc-macro-error` 1.0.4 (RUSTSEC-2024-0370),
under truck-derivers through truck-geotrait, which truck-geometry needs whatever
truck-stepio's features. Bans, licences and sources pass; no crate pulls `cc` for either
target. truck-stepio needs chrono, not as an option, and chrono's `clock` reaches
`core-foundation-sys` through `iana-time-zone` on macOS, which links Apple's CoreFoundation,
a system library. The human decided:

- The two advisories are exceptions in `deny.toml`'s `ignore`, each with its reason;
  CODING.md Rule 13 allows an advisory so listed, by an amendment of this record.
  `cargo deny check` checks them: with `proc-macro-error`'s removed, it failed; with both,
  it passed.
- CoreFoundation, through `core-foundation-sys`, is this record's exception for a system
  library. Enforced by **nothing**: no check lists the libraries a build links.

## Amendment (2026-10-31, the design's text)

ARCHITECTURE.md §2 still said that brodo was pinned by `rev` after the release-tag amendment
above; the human asked for it to be corrected. It now says brodo is pinned by its release
tag, `Cargo.lock` holding the commit, as CODING.md Rule 13 and `TAG_PINNED` have it. No
rule or check changed. The fifteenth retrospective found the cause, the fact stated in two
homes, and the human decided (2026-11-01) that ARCHITECTURE.md links Rule 13 instead.

## Amendment (2026-11-01, truck taken out)

With every solid built and written by arris (ADR-0030), truck left the workspace, and with
it the two advisory exceptions of the truck amendment above, `deny.toml`'s `ignore` now
empty, and CoreFoundation's, chrono no longer in the tree. Measured before the human
approved it (2026-11-01, the whole gate on a copy of the tree with the change applied):
`cargo deny check` passes its advisories, bans, licences and sources, every test passes,
1.80 GB held at most, and only Rule 14's check of the hooks fails, the copy having no git;
`stampino-brep`'s normal dependencies fall from 122 to 70. The check fires: truck-modeling
added back once on a copy, `cargo deny check advisories` fails on RUSTSEC-2026-0196 and
RUSTSEC-2024-0370.

## Amendment (2026-11-08, crates.io alone)

brodo 1.0.0 is on crates.io and asks its users to depend on `brodo = "1"` (its
ARCHITECTURE.md §7), and its repository is public; with it raised there, the workspace has
no git dependency, `cargo deny check` warning that `allow-git`'s brodo matched none
(2026-11-08). The human decided (2026-11-08) that every dependency comes from crates.io:
`deny.toml`'s `allow-git` is empty, so `unknown-git = "deny"` refuses any git source;
Rule 13's clause on git pins and release tags, `workspace.py`'s check of them and
`project.py`'s `TAG_PINNED` are gone; `.cargo/config.toml`, which had cargo fetch the
private repository with git's credentials, is removed; and PLANNING.md §1 raises brodo to a
release on crates.io alone. `workspace.py`'s check that a workspace dependency is written
inline stays, for Rule 20's check of exact versions, which reads only inline ones. Spikes
keep the git pins they were measured at; no build of the gate reads them. Measured on a
copy of the tree with the change (2026-11-08): the whole gate passed, 257 tests, at a load
of 1.97 at the start. Shown to fire: brodo v0.7.0 added back from git and used by
`stampino`, `cargo deny check sources` failed (`source-not-allowed`); declared in
`[workspace.dependencies]` and used by no member it entered no lock and passed, being never
built. A dependency written as a `[workspace.dependencies.<name>]` table failed
`workspace.py`.
