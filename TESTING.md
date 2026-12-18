# Testing

> **Phase: verification.** What must pass before a change lands. The mechanical checks are
> in [AUDITING.md](AUDITING.md).

## 1. Tiers

| Tier | What | Where | Tolerance |
| :--- | :--- | :--- | :--- |
| **Unit** | One function or type, on input small enough to work out by hand | `#[cfg(test)] mod tests` at the end of the file | exact, or stated in the test |
| **Integration** | A crate's public API, or several crates together, on realistic input | `crates/*/tests/` | stated per test (T4) |
| **Golden** | A cross-section image of a representative shape, against the image accepted for it (ADR-0010) | test in `crates/*/tests/`, image in `crates/*/tests/golden/<name>.png` | exact, by decoded pixels; the PNG bytes are not compared |

Determinism (the same graph and settings give the same bytes, ARCHITECTURE.md §7) is
tested at the Integration tier, by running the same evaluation twice, serially and in
parallel, and comparing the outputs by bits.

A further tier against a reference implementation or reference data is added here, with
its tolerance and where the reference comes from, by ADR.

## 2. Rules

| Rule | Requirement | Enforced by |
| :--- | :--- | :--- |
| **T1** | No standalone test file in `src/`. A test is `#[ignore]`d only as `#[ignore = "needs …"]`, naming something the repository does not hold | the audit |
| **T2** | A tolerance is never loosened, and a test never deleted or disabled, without an ADR (PLANNING.md §2). Every test, doctests included, is in its package's `test-list.txt`, rewritten by `python3 scripts/audit/tests.py --update` when a test is added, renamed or removed | `tests.py`: the lists and the tests alike, either way; `commit_msg_check.py`: a commit whose lists lose a test's name, a test deleted, renamed, swapped or left out by `cfg`, names and stages an ADR (ADR-0041); a tolerance loosened, a test `#[ignore]`d otherwise than T1 allows, the human's review of the diff |
| **T3** | A new test is shown to fail against the defect it guards: break the code, watch it fail, restore. The break is larger than any tolerance the test applies, or it cannot fail. A test that compares two results is broken on one side only: a break both sides share cannot fail. A test comparing a quantity with a bound says in a comment how far from the bound the nearest result a break could give lies (a cube less the cylinder against their intersection), so that a fixture whose wrong answer lands within it is seen. Breaks run through `scripts/audit/break_once.py`, whose docstring gives its spec; a check that is not a Rust test (the self-test, an audit script) is broken through it too. A condition the code gains beyond its plan (a guard, a test for taking a result) is shown so too, by a break a test fails; one that no case built to make it decide does decide is left out. A break no test can fail because it changes no output (a clamp a later clamp repeats) is named in the ADR with why, and not run. A test added for a defect is shown to fail on the code before the fix, by a break whose `new` restores the code the fix replaced (ADR-0022) | `break_once.py` refuses a break that does not apply or names no failure, fails one whose expected test fails on the code unbroken, and restores the code; `commit_msg_check.py`: a commit adding a test holds `break_once.py`'s last line, `Breaks: none` not passing (ADR-0039 D6); that the line came from a run, **nothing**; the rest, the human's review |
| **T4** | A tolerance is a named constant defined once (per tier, or per test data set), never a literal at the comparison, so that T2's review reads one line | the human's review |
| **T5** | A performance comparison takes the fastest of many runs of each variant, the variants run in turn, each run from evicted caches, each comparison in a fresh process; it is run twice and states how far the runs agree | the human's review |
| **T6** | Every crate that reads untrusted input (`UNTRUSTED_INPUT`) has a fuzz target in `fuzz/` for each way in which it reads it (ADR-0006). Before a milestone closes, every target runs 900 s with no finding (§3); a finding becomes a test that fails without its fix (T3), then is fixed. A run's report states how many inputs of its corpus were read as accepted, counted by `fuzz/accepted`; none is a finding, since the target then checks nothing past its refusals (ADR-0006). The fuzz lock files hold each crate they share with `Cargo.lock` at its versions there, so that the fuzzer runs what the workspace builds (ADR-0006) | `scripts/audit/workspace.py`: `fuzz/`, its dependencies and its lock files; `scripts/audit/fuzz.py`, at the version stage: the round, its findings and each corpus's accepted count; a target per way in, the human's review |
| **T7** | A golden image is added or replaced only with the human's approval. The agent first reads the new image and the old one (the Read tool shows an image) and says what changed; a failing golden test is never fixed by replacing its image alone | the human's approval, on the diff of `tests/golden/` |
| **T8** | An integration test's reference is worked out by a method independent of the code under test (another formula, another construction), so that an error shared by both cannot pass (ADR-0022) | the human's review |
| **T9** | Code that builds a test's input (a fixture: a profile, a shape, a graph) asserts numerically the properties it is meant to have (monotone, within a range, a count) before its output is compared or an image is read (ADR-0022) | the human's review |
| **T10** | Before a version is set (V2), and when a way of reading untrusted input is added, the input boundary is reviewed: for each way untrusted input enters, and each public function taking what a reader returns (a graph read, evaluated, written as a B-rep or STL), what it reaches by default that nothing needs, what costly work runs before its limits, and which settings weaken a check together. Each finding is shown by a test or a fuzz input that fails before its fix (T3); a finding whose fix is not known is recorded as an open question, answered by a spike (ADR-0024, ADR-0043) | a line of the version's checklist ([docs/templates/version.md](docs/templates/version.md) item 2); the audit: brodo's optional output out of stampo's build (`png` not reached); `scripts/audit/boundary.py`, at the version stage: the probe's cases run and timed, each held to twice its accepted time and memory (ADR-0043); that a finding without a known fix is an open question, **nothing** but review |
| **T11** | A test that writes a part built from a `Template` as STL checks, for each part that declares a minimum wall thickness (a casing, a shell), that `thin_walls` at that thickness reports nothing; a part that declares none, being thin at its edges by design (a blade), says so in the test (ADR-0025) | the audit: a file in `crates/*/tests/` that calls `instantiate(` and `write_stl(` calls `thin_walls(`; that each such part is checked, the human's review |
| **T12** | Each file format stampo writes for another program (the SDF for brodo's readers, binary STL) has a test reading stampo's output by the format's published specification alone, its comment naming the document, the section and the version, or the date it was read (ADR-0016) | the human's review |
| **T13** | A time quoted in a document, a plan or a report is measured by `scripts/audit/timed.py`, on a quiet machine, its load averaged over 1 minute under 2.5 and over 5 minutes under 4.0 at the start, and quoted with the loads it prints at the start and the end, by the run its load line names (ADR-0004, ADR-0040). A time set against another, a change against what it replaces, is measured in the same session, the two run one after the other on that quiet machine, never against a figure from another run or one taken under a profiler (ADR-0004) | `timed.py` refuses a machine that is not quiet and a time holding a build, names the command on its load line, each path by its last name, and keeps its whole output in `out/timed.log`; `scripts/hooks/claude_guard.py` blocks `time` and `/usr/bin/time` in Claude Code and Antigravity; `scripts/audit/reports.py`: a time a spike's report quotes is printed before a quiet `timed.py` load line, and after the last `## run.sh` line its `run.sh` printed, which runs every command it times one after the other (ADR-0039 D6); a time quoted elsewhere, that `run.sh` ran what the report says, and that two times set against each other in a plan or a document ran one after the other, **nothing** |

## 3. Running

```bash
cargo test --workspace                       # the tests alone, while working
cargo test --workspace -- --include-ignored  # also what needs local files
```

The fuzzer (T6) needs a nightly toolchain and `cargo install cargo-fuzz`. Its manifest,
`fuzz/Cargo.toml`, is written by hand rather than by `cargo fuzz init`, which at a virtual
workspace's root points the dependency at the root and leaves out `[workspace]`:

```toml
[package]
name = "fuzz"
version = "0.0.0"
edition = "2024"
publish = false

[package.metadata]
cargo-fuzz = true

[dependencies]
libfuzzer-sys = "<the current version, looked up>"
<crate> = { path = "<crates/<crate>, relative to fuzz/>" }

# Its own workspace, so cargo does not look for it in the one above.
[workspace]
members = ["."]

[[bin]]
name = "<target>"
path = "fuzz_targets/<target>.rs"
test = false
doc = false
bench = false
```

Each target, from the root:

```bash
cargo +nightly fuzz run --fuzz-dir fuzz -a -O <target> fuzz/corpus/<target> fuzz/seeds/<target> -- -dict=fuzz/<target>.dict -max_total_time=900 -timeout=60 -rss_limit_mb=2048
```

A target whose input has a grammar keeps a dictionary of its tokens at
`fuzz/<target>.dict`, passed by `-dict`, and committed; a target without one leaves
`-dict` out. Without its dictionary `read_graph` reached no node in 60 s (2026-10-22).
`read_graph`'s dictionary keeps step with the format: a test in
`crates/stampo-param/tests/seeds.rs` checks that it opens a document of the current
`FORMAT` and names every kind of node, and that the seeds hold every kind (ADR-0006); a
new kind breaks the test's `match` until it is listed. Other dictionaries, such as
`parse_expression`'s, **nothing**.

A target whose accepted inputs are rare also keeps seeds at `fuzz/seeds/<target>/`,
committed, and passed after the corpus, so that libFuzzer starts from them and writes only
into the corpus; a test checks that each seed is still read as accepted (ADR-0006).
`read_graph`'s six seeds raised its coverage from 1642 to 2087 and its accepted inputs from
none to 21 in 60 s (2026-10-24).

`-a` keeps debug assertions on, so an overflow is a finding rather than a wrapped value. A
finding is a non-zero exit and an input written under `fuzz/artifacts/<target>/`.

## 4. Before a change lands

The gate's push stage passes before a change lands, and its version stage before a version
is set; the stages are in AUDITING.md §1 (ADR-0039 D3).

| Check | Requirement |
| :--- | :--- |
| ROADMAP.md §1 | updated (PLANNING.md §1) |
| no test binary over 80 s of CPU, user and system, in the dev profile (`Cargo.toml`) | `scripts/audit/tests.py`, whose docstring says why CPU time (ADR-0039, ADR-0004) |
| no test process holding over 2 GB, a GB being 10⁹ bytes | `tests.py` (ADR-0004) |
| the tests ignored for needing DRAWEXE pass: at the push stage where it is on the PATH, at the version stage always, M2's acceptance at the version stage alone, under 300 s of CPU | `tests.py`, the binaries named in `scripts/audit/project.py` (ADR-0040) |
| the binaries `project.py` names for the version stage alone, needing nothing the repository lacks but past 80 s of CPU, pass at the version stage under 300 s; the push stage names them unrun | `tests.py`, `VERSION_TESTS` in `scripts/audit/project.py` (ADR-0040) |

## 5. Versions

| Rule | Requirement | Enforced by |
| :--- | :--- | :--- |
| **V1** | The version is `0.MINOR.PATCH`, written once, in the workspace `Cargo.toml`; every crate takes `version.workspace = true` | `scripts/audit/workspace.py` |
| **V2** | Closing a milestone (ROADMAP.md §2) raises MINOR: M0 gives 0.1.0, M1 0.2.0. A change that only fixes the last version raises PATCH | a line of the version's checklist ([docs/templates/version.md](docs/templates/version.md) item 7) |
| **V3** | ROADMAP.md §5 lists each version with its date and the milestones it closed, and its last row is the version `Cargo.toml` states (0.0.0 while it is empty) | `scripts/audit/workspace.py` |
| **V4** | The commit that sets a version passes the gate's version stage (AUDITING.md §1) and carries the local tag `v` + the version | `scripts/audit/workspace.py --tags`, at the version stage: each earlier release's tag on a commit stating its version (ADR-0039 D6); that the commit passed the version stage, **nothing** |
| **V5** | 1.0 is the human's decision, recorded in an ADR | the human's decision |
