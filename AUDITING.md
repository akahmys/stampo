# Auditing

> **Phase: audit.** What is checked mechanically, and by what. The rules themselves are in
> [CODING.md](CODING.md) and [TESTING.md](TESTING.md); how each tool works is in its own
> docstring or comments.

One script runs everything, the tests last, and only when every step before them passes: [`scripts/audit/verify_compliance.sh`](scripts/audit/verify_compliance.sh).
It must end `=== AUDIT PASSED ===`. It needs `cargo`, `cargo-deny`, `betterleaks`,
`python3` and `git`, and stops if one is missing; cargo-deny's, betterleaks' and
cargo-fuzz's versions are `project.py`'s. It runs with `RUSTFLAGS` empty (CODING.md
Rule 19). The project's own settings (its name, crates, targets) are in
[`scripts/audit/project.py`](scripts/audit/project.py); what the scripts share is
[`scripts/audit/common.py`](scripts/audit/common.py) (ADR-0034). There is no hosted CI;
this gate, run locally, is the CI.

## 1. The stages and the steps

The gate is three stages (ADR-0039 D3):

| Stage | When | What |
| :--- | :--- | :--- |
| **commit** | each commit: `scripts/hooks/pre-commit` and `commit-msg` | betterleaks over the staged change and file names, `paths.py`; betterleaks over the message, the author and committer, and `commit_msg_check.py`'s checks of the message against the change: an ADR for a rule or the design, the plan's line, a unit's end, what it redid and what was corrected, a test's break, a test removed, commits kept apart, a gate's pass quoted only on the tree it passed on, as its docstring lists |
| **push** | each push: `scripts/hooks/pre-push`, or `./scripts/audit/verify_compliance.sh` | every step below, the history read from `origin/main` on, then the tests; the hook refuses a ref that is not HEAD and a tree with changes not committed, and keeps its output in `out/pre-push.log` (ADR-0021). Run it with no edit in flight |
| **version** | before a version is set: `./scripts/audit/verify_compliance.sh --version` | the push stage with the whole history read, the fuzz round and the input boundary's probe, and the version's checklist ([docs/templates/version.md](docs/templates/version.md)) |

Install the hooks once per clone:

```bash
git config core.hooksPath scripts/hooks
```

The steps, one line each; derive the list rather than trusting this table:

```bash
grep -E '^ *echo "\[' scripts/audit/verify_compliance.sh
```

| Step | Rules |
| :--- | :--- |
| Toolchain: `rust-version`, `rust-toolchain.toml` and the running `rustc` agree | — |
| `scripts/audit/tools.py`: cargo-deny and betterleaks, and at the version stage cargo-fuzz, run the versions `project.py`'s `TOOL_VERSIONS` states, the one home of each, there being no CI to install them | — |
| `scripts/audit/workspace.py`: members, lint inheritance, layer order, dependencies written inline, version, dependency inheritance, no exact `=` version, `rustflags`, the fuzzer's reach, the fuzz lock files current and at `Cargo.lock`'s versions | 4, 11, 13, 19, 20, L1, V1, V3, T6 |
| `cargo clippy --workspace --all-targets -- -D warnings`, with the lints in `Cargo.toml` and the bans in `clippy.toml` | 1, 6, 7, 9, 10, 16, 17, 18, 19 |
| clippy's panic lints over `--lib --bins`, filtered by `scripts/audit/lint_filter.py` | 2 |
| `scripts/audit/source.py`: asserts, recursion, the lints an exception names, and the paths out of a sealed module, in production code | 2, 15, 18, 19, 23 |
| clippy's `indexing_slicing` over each crate in `UNTRUSTED_INPUT`, its findings kept to that crate's files by `scripts/audit/lint_filter.py --under` | 3 |
| `scripts/audit/source.py --errors`: `String` and `anyhow` errors, and `filter_map(Result::ok)` and its forms, each file read with its strings and comments blanked, across lines and nested types | 8, 9 |
| `cargo fmt --all --check` | 10 |
| `cargo tree … -i cc` per member and target | 12 |
| test files in `src/` and `#[ignore]` reasons | T1 |
| a test file that instantiates a template and writes STL calls `thin_walls` | T11 |
| `scripts/audit/documents.py`, and `cargo doc` with warnings denied, without the private items and with them | AGENTS.md writing rules 1, 2, 6, the ADR index and an amended ADR's Status, no `CLAUDE.md`, and every `<DOCUMENT>.md §N` naming a section it has (ADR-0039); Rule 10 |
| `cargo deny check` | 13 |
| `cargo deny check licenses` on `fuzz/`, its own workspace | 13 |
| `cargo tree --workspace -e normal -i png`: the workspace's normal build reaches no `png`, brodo's optional output left out | TESTING.md T10 |
| `scripts/hooks/provenance_guard.py --check`: the local list of forbidden sources exists and names a project, and no text file or commit message names one | S2 |
| `scripts/audit/provenance.py`: every source file has its row in PROVENANCE.md | S3 |
| hooks installed; betterleaks over the tree and the history, personal rules, `scripts/audit/paths.py`, which also finds a script outside `scripts/`, a spike's `run.sh` not executable allowed | 14, L4 |
| `scripts/audit/selftest.py`: every hand-written check, guard and tool of `scripts/` on cases with a known answer | S1, S2, ADR-0021, ADR-0039, T13, TESTING.md §4 |
| `scripts/audit/controls.sh`: each check of `scripts/audit/checks.sh`, the ones that run a tool, on planted cases it must find, must pass, and, where it can, its tool failing | ADR-0003 |
| `scripts/audit/retrospective.py`: ROADMAP.md §1's units since the last retrospective, at most 5; its Done entry, one unit's, chaining none (`Before it,`), at most 20 lines, and not `HEAD`'s where the count of units is raised; an open milestone's checklist, its retrospective, its input boundary and its fuzz round listed | PLANNING.md §1, §7 |
| `scripts/audit/reports.py`: every decimal number in a spike's REPORT.md is printed in its OUTPUT.txt, each time there before a quiet `timed.py` load line; a report quoting a time has `run.sh`, each time printed after the last `## run.sh` line its run printed; but for the spikes `project.py` lists as written before | PLANNING.md §6, T13 |
| `scripts/audit/tests.py`: every test, doctests included, in its package's `test-list.txt` and every line there a test; each test binary run on its own, the doctests as one, none failing, none over 80 s of CPU or 2 GB held, the tests built first, unmeasured; the three of the most CPU printed, with the load before and after; the binaries `project.py` names as needing DRAWEXE run again with `--ignored`, at the push stage when it is on the PATH, at the version stage always, those it names for the version alone under 300 s of CPU; the binaries it names for the version stage alone, needing no tool, left unrun at the push stage, a line naming them, and run at the version stage under 300 s | TESTING.md §4, T2, PLANNING.md §7 |
| `scripts/audit/passed.py`, at the gate's start and, every step passing, its end: the tree judged, the working tree as `git add -A` would stage it, recorded in `out/gate-passed` by its hash if unchanged since the start, the gate failing otherwise; `commit_msg_check.py` refuses a message quoting `=== AUDIT PASSED ===` unless the record is the staged tree's | PLANNING.md §1, ADR-0021 G6 |
| `scripts/audit/redone.py`, at the gate's end when it failed, and by `break_once.py` when a break is not as expected: the failure kept in `out/redone`, a copy's under `out/` in the repository's own; `commit_msg_check.py` refuses a unit's end saying `Redone: none` past one since the last unit's end | PLANNING.md §1, ADR-0040 |
| `scripts/audit/workspace.py --tags`, at the version stage alone: each release before the one being set has its tag on a commit stating it; not at the push stage, since a copy made by `git archive` has no tags | V4 |
| `scripts/audit/fuzz.py`, at the version stage alone: every fuzz target 900 s, none exiting other than 0 or writing an artifact, each corpus with an input accepted | T6 |
| `scripts/audit/boundary.py`, at the version stage alone: each case of `xtask boundary` run through `timed.py`, stopped past 60 s or 4 GB, its time and memory printed, a case failing when it does not run, when it passes its accepted figure (`FIGURES`) twice over by more than 1 s or 0.1 GB, when it is stopped, or when it has no figure (ADR-0043) | T10 |

**A check is itself checked.** A check that runs a tool is a function in
`scripts/audit/checks.sh`, returning 0 when it finds nothing, 1 when it finds something and
2 when its tool did not run, run by the audit on the project and by `controls.sh` on
planted cases (ADR-0003). Every other hand-written check has known-answer cases in
`selftest.py` (ADR-0039 D5). A changed check, and a test, is shown to fire by breaking the
rule once (TESTING.md T3), through `scripts/audit/break_once.py`; an edit of several
places, all or none, goes through `scripts/audit/edit_all.py` (ADR-0022); a rule's change is
measured with the whole gate on a copy by `scripts/audit/copy_gate.py` (AGENTS.md, "Changing
the rules"). Every file in
`scripts/audit/` and `scripts/hooks/` is named here, checked by `documents.py`.

## 2. Secrets, personal data, paths outside the project, and forbidden sources

**betterleaks** reads the staged change at a commit, the message, author and committer at
`commit-msg`, and at the audit the tree, the tracked file names, branches and tags and the
history (§1). [`.betterleaks.toml`](.betterleaks.toml) extends its default rules with two
for paths outside the project; its comments say what each catches. **Personal data** (the
owner's name) is matched by rules kept outside the repository, since a committed rule
naming a person leaks the name: `$PERSONAL_LEAKS`, or `~/.config/betterleaks/personal.toml`.
A relative path leading outside the root, and a PNG's text chunk, which betterleaks does
not read, are found by `scripts/audit/paths.py`.

**The guards**, in Claude Code ([`.claude/settings.json`](.claude/settings.json)) and
Antigravity ([`.agents/hooks.json`](.agents/hooks.json)):
`scripts/hooks/claude_guard.py` before every shell command stops what cannot be undone
after it, naming what it allows, an in-place edit by a pattern, and a write into the
repository by the shell, a redirection, `tee` or an inline Python script (ADR-0039 D2);
`scripts/hooks/provenance_guard.py`
before every read, search, fetch and shell command stops a path or URL naming a forbidden
source (AGENTS.md S1, S2). Their docstrings say what each matches. A command inside quotes
(`sh -c "…"`) or a variable is not seen; the version stage's scan of the whole history is
the backstop for what is written. Nothing backs up the block on reading, which leaves no
trace in the tree. The audit fails while `core.hooksPath` is not `scripts/hooks`.

**Probes are built at run time.** The self-test's probes, written out, would trip
`paths.py`, betterleaks or the scan for listed names; a test that needs such a probe
builds it the same way.

**Everything fails closed.** A missing `betterleaks` or personal rule file stops the commit
and fails the audit, and a missing or empty local list of forbidden sources fails the
audit; nothing is skipped silently.

## 3. Licences and advisories (`cargo-deny`)

[`deny.toml`](deny.toml) is the one place the licence allow-list is written, permissive
licences only (ADR-0005); its comments say what else it refuses. Advisories need the
network to refresh their database.
