# ADR-0029: The project is named stampino

- **Status**: Amended
- **Date**: 2026-10-26

## Context

The owner decided to rename the project from stampo to stampino: to a Japanese speaker,
"stampo" sounds unpleasant. A stampino is a small mould or cutter, which keeps the
cooking names and the image of a mould shaping its material; forma and formina were not
taken, being close to OpenFOAM in spelling and sound. The owner checked (2026-10-26) that
crates.io holds none of stampino, stampino-param and stampino-brep, and that the GitHub
projects of that name are in other fields.

Read before the change (`git grep -i stampo`, 2026-10-26), the name is in three kinds of
place: names (the crates, their directories, the Rust paths, the documents); two keys of
the free pairs every SDF carries, `stampo.format` and `stampo.graph_hash`; and the
audit's `NAME`, from which the local list of forbidden sources is found (AGENTS.md S2,
`$STAMPO_FORBIDDEN_SOURCES` or `~/.config/stampo/forbidden-sources`). The canonical
serialization holds no project name, so a graph's hash, the golden images and every
determinism test should not change.

## Decision

The crates are `stampino` and `stampino-param`, and `stampino-brep` when it is made; the
Rust paths `stampino::` and `stampino_param::`; the directories `crates/stampino` and
`crates/stampino-param`. Every present-tense document, the audit's settings, the fuzzer,
the spike and PROVENANCE.md's paths follow.

Open, for the owner to choose:

**a. The records.** a1. ADRs before this one keep their text, their file names and their
index rows, as records; "stampo" in them names this project, as this record says. a2.
Their titles and file names are renamed too.

**b. The SDF's keys.** b1. `stampino.format` and `stampino.graph_hash`, so that an SDF
names the project that wrote it; an SDF written before reads with the old keys, and no
reader outside the repository is known to read them (unverified beyond this repository).
b2. The old keys are kept.

**c. The list of forbidden sources.** `NAME` becomes `stampino`, so the list is found at
`$STAMPINO_FORBIDDEN_SOURCES` or `~/.config/stampino/forbidden-sources`. The guard runs
before every shell command and the audit fails without the list, so it must be there
before `NAME` changes. c1. The agent copies the owner's list there first, unread, leaving
the old file for the owner to remove. c2. The owner moves it first.

**d. The version.** d1. It stays 0.2.0, which was never published under either name; the
next milestone raises MINOR as TESTING.md V2 has it. d2. A PATCH, 0.2.1.

**Chosen** by the owner (2026-10-26): a1, the records kept as written; b1, the keys
`stampino.format` and `stampino.graph_hash`; c1, the list copied by the agent; d1, the
version kept at 0.2.0.

## Consequences

Once accepted, one unit renames everything in one commit, after this record's own, and
the gate, the tests and a short fuzz run pass on it. The repository on GitHub, its remote
URL and the local folder are renamed by the owner afterwards.

Measured once made (2026-10-26): the graph hashes, the golden images' bytes and the SDFs
M1's acceptance writes are unchanged, those files holding none of the free pairs; the
keys are in the `GridMeta` an evaluation returns.

## Amendment (2026-10-26, the folder moved)

After the local folder was renamed, a test reading its seeds through
`env!("CARGO_MANIFEST_DIR")` failed: its binary, not rebuilt, held the old folder's path.
`cargo clean -p` of both crates rebuilt them, and the gate passed.
