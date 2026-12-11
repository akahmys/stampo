# ADR-0029: The project is named stampo

- **Status**: Amended
- **Date**: 2026-10-26, rewritten 2026-12-11

## Context

The project was named stampo, and the owner renamed it stampino (2026-10-26): to a
Japanese speaker, "stampo" sounded unpleasant. A stampino is a small mould or cutter,
keeping the cooking names and the image of a mould shaping its material. The owner
reconsidered (2026-12-11): the sound is not unpleasant enough to keep the longer name, and
the project went back to stampo. The owner had checked (2026-10-26) that crates.io held
none of the stampino names; the agent checked (2026-12-11, crates.io's API answering 404)
that it holds none of stampo, stampo-param and stampo-brep. No version was published
under either name (`publish = false`).

Read before the change (`git grep -i stampino`, 2026-12-11), the name was in 502 files
and 2775 places, of the same three kinds as in the first rename: names (the crates,
their directories, the Rust paths, the documents, the spikes and their patches); the two
keys of the free pairs every SDF carries, which stampo writes and never reads; and the
audit's `NAME`, from which the local list of forbidden sources is found (AGENTS.md S2).
The canonical serialization holds no project name, so a graph's hash, the golden images
and a grid's bits should not change.

## Decision

The crates are `stampo`, `stampo-param` and `stampo-brep`, under `crates/` by the same
names; the Rust paths `stampo::`, `stampo_param::` and `stampo_brep::`. Every tracked
text file outside `docs/adr/` follows, the fuzzer, the spikes and PROVENANCE.md's paths
among them, by a script replacing the name in its three cases.

The owner chose (2026-12-11), as for the first rename:

- **The records** keep their text and file names: an ADR before this one says stampo,
  one after it stampino, each naming this project. This record alone is rewritten, its
  file name following its title.
- **The SDF's keys** are `stampo.format` and `stampo.graph_hash`, a break written in
  CHANGELOG.md under 0.9.0.
- **The list of forbidden sources** is found at `$STAMPO_FORBIDDEN_SOURCES` or
  `~/.config/stampo/forbidden-sources`; the agent copied the owner's list there before
  `NAME` changed, unread, leaving the old file for the owner to remove.
- **The version** is not raised for the rename: 0.9.0 is the first under stampo.

## Consequences

One unit renamed everything in one commit, the gate, the tests and a short fuzz run
passing on it. The commit changed rule files and code together, which the `commit-msg`
hook refuses (PLANNING.md §1), and could not be split: the audit's scripts name the
crates, so either half alone fails the gate. The owner chose (2026-12-11) to make that
one commit, the hook skipped, after the gate passed on the tree, rather than teach the
hook a rename for a change this rare. The repository on GitHub, its remote URL and the local folder are renamed
by the owner afterwards; a binary not rebuilt then holds the old folder's path (below).

## Amendment (2026-10-26, the folder moved)

After the local folder was renamed, a test reading its seeds through
`env!("CARGO_MANIFEST_DIR")` failed: its binary, not rebuilt, held the old folder's path.
`cargo clean -p` of both crates rebuilt them, and the gate passed.
