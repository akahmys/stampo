# Auditing

> **Phase: audit.** What is checked mechanically, and by what. The rules themselves are in
> [CODING.md](CODING.md) and [TESTING.md](TESTING.md).

One script runs everything, the tests last: [`scripts/audit/verify_compliance.sh`](scripts/audit/verify_compliance.sh).
It must end `=== AUDIT PASSED ===`. It needs `cargo`, `cargo-deny`, `betterleaks`,
`python3` and `git`, and stops if one is missing. It runs with `RUSTFLAGS` empty, which
overrides `rustflags` in any cargo configuration, so no configuration outside the
repository can switch a lint off.

Not in it: running the fuzzer, which builds on nightly; TESTING.md T6 says when it runs.

The project's own settings (its name, application crates, crates that read untrusted input,
targets) are in [`scripts/audit/project.py`](scripts/audit/project.py), read by the script
and by `workspace.py` and `source.py`. What the scripts share, the tree's root and the walk
over its text files, is [`scripts/audit/common.py`](scripts/audit/common.py) (ADR-0034).

## 1. The steps

Derive the list rather than trusting this table:

```bash
grep -E '^echo "\[' scripts/audit/verify_compliance.sh
```

| Step | Rules |
| :--- | :--- |
| Toolchain: `rust-version`, `rust-toolchain.toml` and the running `rustc` agree | — |
| `scripts/audit/workspace.py`: members, lint inheritance, layer order, dependencies written inline, version, dependency inheritance, no exact `=` version, `rustflags`, the fuzzer's reach, the fuzz lock files current and at `Cargo.lock`'s versions | 4, 11, 13, 19, 20, L1, V1, V3, T6 |
| `cargo clippy --workspace --all-targets -- -D warnings`, with the lints in `Cargo.toml` and the bans in `clippy.toml` | 1, 6, 7, 9, 10, 16, 17, 18, 19 |
| clippy's panic lints over `--lib --bins`, filtered by `scripts/audit/lint_filter.py` | 2 |
| `scripts/audit/source.py`: asserts, recursion and the lints an exception names, in production code | 2, 15, 18, 19 |
| clippy's `indexing_slicing` over each crate in `UNTRUSTED_INPUT`, its findings kept to that crate's files by `scripts/audit/lint_filter.py --under` | 3 |
| grep for `String` and `anyhow` errors | 8 |
| grep for `filter_map(Result::ok)` and its forms | 9 |
| `cargo fmt --all --check` | 10 |
| `cargo tree … -i cc` per member and target | 12 |
| test files in `src/` and `#[ignore]` reasons | T1 |
| a test file that instantiates a template and writes STL calls `thin_walls` | T11 |
| `scripts/audit/documents.py`, and `cargo doc` with warnings denied | AGENTS.md writing rules 1, 2, 6, the ADR index and an amended ADR's Status, no `CLAUDE.md`, and every `<DOCUMENT>.md §N` naming a section it has (ADR-0039); Rule 10 |
| `cargo deny check` | 13 |
| `cargo deny check licenses` on `fuzz/`, its own workspace | 13 |
| `cargo tree --workspace -e normal -i png`: the workspace's normal build reaches no `png`, brodo's optional output left out | TESTING.md T10 |
| `scripts/hooks/provenance_guard.py --check`: the local list of forbidden sources exists and names a project, and no text file or commit message names one | S2 |
| `scripts/audit/provenance.py`: every source file has its row in PROVENANCE.md | S3 |
| hooks installed; betterleaks over the tree and the history, personal rules, `scripts/audit/paths.py` | 14 |
| `scripts/audit/selftest.py`: the provenance guard fed cases it must block and cases it must pass, and the rule its message names; the scan for listed names; `claude_guard.py`'s cases; `edit_all.py`'s and `break_once.py`'s, in a scratch tree; `timed.py`'s, its loads given; `retrospective.py`'s, its texts given; `tests.py`'s judgement and summary, its runs given; `fuzz.py`'s and `boundary.py`'s judgement, their runs given; `source.py`'s, `workspace.py`'s, `documents.py`'s, `paths.py`'s, `provenance.py`'s and `reports.py`'s, on planted trees | S1, S2, ADR-0021, ADR-0039, T13, TESTING.md §4 |
| `scripts/audit/controls.sh`: each check of `scripts/audit/checks.sh`, the ones that run a tool (grep, find, `cargo tree`, `cargo deny`, clippy, betterleaks), run on planted cases it must find, must pass, and, where it can, its tool failing, which must not pass | ADR-0003 |
| `scripts/audit/retrospective.py`: ROADMAP.md §1's lines and units since the last retrospective, at most 5 each; its Done entry, one unit's, chaining none (`Before it,`) and at most 20 lines | PLANNING.md §1, §7 |
| `scripts/audit/reports.py`: every decimal number in a spike's REPORT.md is printed in its OUTPUT.txt, but for the spikes `project.py` lists as written before | PLANNING.md §6 |
| `scripts/audit/fuzz.py`, at the version stage alone: every fuzz target 900 s, none exiting other than 0 or writing an artifact, each corpus with an input accepted | T6 |
| `scripts/audit/boundary.py`, at the version stage alone: each case of `xtask boundary` run through `timed.py`, stopped past 60 s or 4 GB, its time and memory printed, a case failing when it does not run | T10 |
| `scripts/audit/tests.py`: each test binary run on its own, the doctests as one, none failing, none over 80 s of CPU or 2 GB held, the tests built first, unmeasured; the three of the most CPU printed, with the load before and after | TESTING.md §4, PLANNING.md §7 |

**Two traps the script guards against.** A path in `clippy.toml` that resolves to nothing
is a warning `-D warnings` does not promote, so the ban silently does nothing; the script
fails on it. A crate without `[lints] workspace = true` escapes every lint, `forbid`
included; `workspace.py` fails on it.

**A check that runs a tool is run on cases with a known answer.** It is a function in
`scripts/audit/checks.sh`, returning 0 when it finds nothing, 1 when it finds something and
2 when its tool did not run; the audit runs it on the project, and `scripts/audit/controls.sh`
on planted cases, so that a check that loses its configuration or takes its tool's failure
for a pass fails the audit (ADR-0003).

**A step that finds nothing must be shown to find something.** After changing a check,
break the rule once and watch the step fail (TESTING.md T3). A test's breaks run through
`scripts/audit/break_once.py` (ADR-0022), which:

- refuses a break that does not apply, a quiet command, and a spec naming no text for a
  test;
- restores each file and compares its SHA-256;
- reports an expected test that passed, failed without its text, or is never named in the
  output, an assertion's `right:` line, the value it expected, left out of the text looked
  for, and a `compile_fail` doctest's report read under its name less ` - compile fail`;
- fails an output that names no test;
- for a check that is not a Rust test, its spec's `expect` `{"<output>": text}` alone and a
  command not `cargo test`, reports a command exiting 0, or failing without its text;
- fails a run holding more resident memory than its spec allows, 2 GB by default, a
  `cargo test` built first, unmeasured, or, for a break its spec says only the memory
  catches, one holding no more.

## 2. Secrets, personal data, paths outside the project, and forbidden sources

[`betterleaks`](.betterleaks.toml) runs in three places:

| Where | Reads |
| :--- | :--- |
| `scripts/hooks/pre-commit` | the staged change and the staged file names; also runs `paths.py` |
| `scripts/hooks/commit-msg` | the commit message, and with the personal rules the author and committer; `commit_msg_check.py` also requires English, an ADR for a rule change (AGENTS.md) or a change to ARCHITECTURE.md (PLANNING.md §2), a `Plan:` line for a change to `crates/`, `spikes/` or ROADMAP.md (PLANNING.md §1), a change to the count of units with a rewritten Done entry (PLANNING.md §7), and a rewritten Done entry or a `Unit: continues` line for a change to `crates/`, `spikes/`, ROADMAP.md or Cargo.lock, not a rule's (PLANNING.md §1) |
| the audit | the working tree, the tracked file names, branches and tags, and the commits not on `origin/main`, or the whole history with `--version` or no `origin/main` (TESTING.md §4); with the personal rules also those commits' messages and authors |

**Getting round the hooks.** The audit fails while `core.hooksPath` is not `scripts/hooks`.
In Claude Code, [`.claude/settings.json`](.claude/settings.json) runs
`scripts/hooks/claude_guard.py` before every shell command. It stops only what cannot be
undone after it, and names what it allows (ADR-0039):

- a push only as `git push origin main` or `git push origin v<version>`;
- no option of a commit, merge, rebase, cherry-pick, am or revert beginning `--no-v` or a
  short one holding `n`;
- `core.hooksPath` only installed as `scripts/hooks` or read;
- no write under `.cargo/git/checkouts` or `.cargo/registry`, cargo's copies of other
  projects, a redirection to `/dev/null` not counted (ADR-0003);
- no command run by `time` or `/usr/bin/time`, which goes through `scripts/audit/timed.py`
  (TESTING.md T13).

How a file is edited is not guarded: what was written is read in the diff. A command
inside quotes (`sh -c "…"`) or a variable is not seen by the guard; the version stage's
scan of the whole history is the backstop. `scripts/hooks/pre-push` refuses a ref that is not HEAD, runs the gate, and
keeps its whole output in `out/pre-push.log` (ADR-0021).

**Forbidden sources.** The same file runs `scripts/hooks/provenance_guard.py` before every
read, search and fetch, and every shell command. It blocks a path or URL naming a source
AGENTS.md S2 forbids, a project in the owner's local list, kept outside the repository so
that it names no other project of the owner's; or one of the copyleft projects of this
project's field in the guard's `COPYLEFT` list (S1). It matches names only, so
no directory on any machine is written into the repository; paths inside the repository
pass. In a shell command it matches the local list only, since the shell also runs the
listed tools, but in a URL, which the command fetches. Its message names the rule that applies, S2 for the local list and S1 for
the rest. Nothing backs up the block on reading: what was read leaves no trace in the tree.
What is written is checked: with `--check` it also fails when a text file or a commit
message names a listed project, without printing the name.

**The guard is itself checked.** `scripts/audit/selftest.py` feeds it cases with a known
answer, using a made-up name in a temporary local list, so a pattern that has stopped
matching fails the audit instead of passing every call. Its probes are built at run time,
since written out they would trip `paths.py`, betterleaks or the scan for listed names; a
test that needs such a probe builds it the same way.

Install the hooks once per clone:

```bash
git config core.hooksPath scripts/hooks
```

**Everything fails closed.** A missing `betterleaks` or a missing personal rule file stops
the commit and fails the audit, and a missing or empty local list of forbidden sources
fails the audit; nothing is skipped silently.

**`.betterleaks.toml` extends the default rules** (`[extend] useDefault = true`); without
that line the file's own rules are the only ones. The audit fails when fewer than 100
rules load. It adds two rules: `path-outside-project`, for absolute paths into a home or
temporary directory, and `home-path-outside-project`, for `~/<dir>` other than a tool's
configuration directory (`~/.config`, `~/.cargo`, `~/.rustup`). betterleaks reads no
configuration it is not given, so the hooks and the audit each name the file with `-c`
(ADR-0003). A relative path that leads
outside the root is found by `scripts/audit/paths.py`, which resolves each relative path
against the file holding it. betterleaks does not read binary files, so `paths.py` also
fails a PNG that carries a text chunk, where an encoder can write a path or a name.

**Personal data** (the owner's name) is matched by rules kept outside the repository,
because a committed rule naming a person leaks the name. The file is `$PERSONAL_LEAKS`,
or by default `~/.config/betterleaks/personal.toml`.

## 3. Licences and advisories (`cargo-deny`)

[`deny.toml`](deny.toml) is the one place the licence allow-list is written: permissive
licences only (ADR-0005). `cargo deny check` also fails on a known advisory, any registry but
crates.io, any git source, and a wildcard version. Advisories need the network to refresh
their database.

An *unmatched license allowance* warning means no dependency uses that licence. It is
expected while the dependency tree is small.
