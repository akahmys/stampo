# ADR-0006: Untrusted input is fuzzed, outside the workspace and the gate

- **Status**: Amended
- **Date**: 2026-10-16

## Context

A crate that reads input the project did not write meets only the hostile inputs its
tests think of. A fuzzer finds the reads past the end, overflows, endless loops and
unbounded allocations that tests do not. `cargo-fuzz` builds on nightly and links
libFuzzer, which is C++, while the gate runs on a pinned stable toolchain and Rule 12
keeps C and C++ out of what the project builds.

## Decision

- Every crate listed in `UNTRUSTED_INPUT` has a fuzz target for each way in which it
  reads untrusted input. A refusal is an answer; a panic, a hang past 60 s or an
  allocation past 2 GiB is a finding.
- `fuzz/` is a crate of its own, outside the workspace and with its own `[workspace]`
  table, as `spikes/` is. Nothing in `crates/` depends on it, so libFuzzer never reaches
  what the project builds, Rule 12 and `deny.toml` have nothing new to judge, and the gate
  keeps its toolchain.
- Before a milestone closes, every target runs 900 s with no finding (TESTING.md T6); a
  finding becomes a test that fails without its fix. There is no hosted CI, so nothing
  runs it nightly.
- The audit checks that the fuzzer exists and reaches each such crate; it does not run it.

## Consequences

Running the fuzzer needs nightly and `cargo install cargo-fuzz`; the gate does not. A
project that grows a runner (an `xtask fuzz` that seeds corpora and counts findings)
records it by amending this record. The corpus and findings are not committed.

## Amendment (2026-10-22)

- `stampo-param` joined `UNTRUSTED_INPUT` when it began reading serialized graphs
  (`stampo_param::read`), with the fuzz target `read_graph`: a graph read must be written,
  read back, and written again to the same bytes.
- `fuzz/`'s licences are checked after all (ADR-0005's amendment): libFuzzer stays out of
  what the project builds, but its licence is judged like any dependency's.
- A target whose input has a grammar keeps a dictionary of its tokens at
  `fuzz/<target>.dict`, committed and passed by `-dict` (TESTING.md §3). From an empty
  corpus, `read_graph` reached no node in 60 s; with the dictionary, coverage rose from 998
  to 1667 and it reached nodes. `fuzz/Cargo.lock` is committed, so that a run is
  reproducible.

## Amendment (2026-10-24)

The first retrospective found that `read_graph`'s first run reached no node, so it had
checked nothing past refusals. A run's report states how many inputs of its corpus are
read as accepted; none is a finding (TESTING.md T6).

## Amendment (2026-10-24, seeds)

`read_graph` accepted none of its corpus in 60 s, even with its dictionary. The human
decided that a target whose accepted inputs are rare keeps seeds, apart from the corpus:
graphs written by `canonical`, committed at `fuzz/seeds/<target>/` and passed after the
corpus, so that libFuzzer writes only into the corpus. A test in `stampo-param` checks
that each seed is read as accepted and is canonical. With six seeds, 21 of 1919 inputs
were accepted in 60 s, and the seeds' directory was left as it was.

## Amendment (2026-10-24, the dictionary keeps step)

The fourth retrospective found `read_graph`'s dictionary still opening a document of
format 1, with no token for curves, after format 2 came. The human decided that a test in
`crates/stampo-param/tests/seeds.rs` checks it: a token opens a document of the current
`FORMAT`, a token starts each kind of node, and the seeds hold every kind; the kinds are
listed beside an exhaustive `match`, which a new kind breaks. The format's token set back
to 1, the law's token removed, and the law's seed replaced by a cylinder's each failed it.

## Amendment (2026-10-31, M2's retrospective: counting what is accepted)

A run's report states how many corpus inputs were accepted, but the repository had nothing
to count them, and M2's fuzz round wrote a counter again. The human decided that it is kept
as `fuzz/accepted`, a crate and workspace of its own, since a target's crate links
libFuzzer's `main`: it reads each file as its target does and prints how many are
accepted. That it reads as its target does, nothing checks; it gave M2's round's counts,
145 of 12 079, 3941 of 6356 and 17 of 4014 (2026-10-31).

## Amendment (2026-11-01, the sixteenth retrospective: the fuzz lock files)

`fuzz/accepted/Cargo.lock` went without arris from W6's first unit to its third: no build
in the gate makes it, and no check found it stale. The human decided (2026-11-01) that
`scripts/audit/workspace.py` runs `cargo metadata --locked --offline` on `fuzz/Cargo.toml`
and `fuzz/accepted/Cargo.toml`, failing on a lock that does not hold what its manifest
resolves to. Both pass on the present tree; with arris taken out of
`fuzz/accepted/Cargo.lock`, the check failed (2026-11-01).

## Amendment (2026-11-18, the fuzz lock files at the workspace's versions)

Before M4's fuzz round both fuzz lock files held brodo 1.0.0 while `Cargo.lock` held 1.4.0,
raised twice since 0.4.0, and `fuzz/accepted/Cargo.lock` held serde_json 1.0.154 and sha2
0.11.1 against 1.0.151 and 0.11.0: `cargo metadata --locked` passes a lock whose versions
its manifest's ranges still take, so the round would have fuzzed a brodo the workspace no
longer builds. The human decided (2026-11-18) that `scripts/audit/workspace.py` fails on a
crate either fuzz lock file holds at other versions than `Cargo.lock` does. Run with the
whole gate on a copy of `afa8688`, it failed naming those three, and passed once the two
locks were raised to the workspace's versions (2026-11-18).
