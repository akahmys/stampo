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
| **T2** | A tolerance is never loosened, and a test never deleted or disabled, without an ADR (PLANNING.md §2) | nothing; review the diff of every test and tolerance |
| **T3** | A new test is shown to fail against the defect it guards: break the code, watch it fail, restore. The break is larger than any tolerance the test applies, or it cannot fail. A test that compares two results is broken on one side only: a break both sides share cannot fail (ADR-0022), held by **nothing**. A test comparing a quantity with a bound says in a comment how far from the bound the nearest result a break could give lies (a cube less the cylinder against their intersection), so that a fixture whose wrong answer lands within it is seen (ADR-0022), held by **nothing**. Breaks run through `scripts/audit/break_once.py`, from a spec naming each break, the tests it must fail, and the text each failure shows where the check it guards fails: a test failing at an earlier step, an `unwrap` or another check, shows not its own (ADR-0022). A check that is not a Rust test (the self-test, an audit script) is broken through it too, its spec naming the text its whole output shows (ADR-0022). A condition the code gains beyond its plan (a guard, a test for taking a result) is shown so too, by a break a test fails; one that no case built to make it decide does decide is left out. A break no test can fail because it changes no output (a clamp a later clamp repeats) is named in the ADR with why, and not run (ADR-0022), held by **nothing**. A test added for a defect is shown to fail on the code before the fix, by a break whose `new` restores the code the fix replaced (ADR-0022), held by **nothing** | `break_once.py`, as AUDITING.md §1 describes; that T3 is done, **nothing** |
| **T4** | A tolerance is a named constant defined once (per tier, or per test data set), never a literal at the comparison, so that T2's review reads one line | nothing |
| **T5** | A performance comparison takes the fastest of many runs of each variant, the variants run in turn, each run from evicted caches, each comparison in a fresh process; it is run twice and states how far the runs agree | nothing |
| **T6** | Every crate that reads untrusted input (`UNTRUSTED_INPUT`) has a fuzz target in `fuzz/` for each way in which it reads it (ADR-0006). Before a milestone closes, every target runs 900 s with no finding (§3); a finding becomes a test that fails without its fix (T3), then is fixed. A run's report states how many inputs of its corpus were read as accepted, counted by `fuzz/accepted` (`cargo run --release --manifest-path fuzz/accepted/Cargo.toml -- <target> fuzz/corpus/<target>`); none is a finding, since the target then checks nothing past its refusals (ADR-0006). The fuzz lock files hold each crate they share with `Cargo.lock` at its versions there, so that the fuzzer runs what the workspace builds (ADR-0006) | `scripts/audit/workspace.py`: `fuzz/` exists, stays outside the workspace, and depends on each such crate, and `fuzz/`'s and `fuzz/accepted/`'s lock files are current and at `Cargo.lock`'s versions; the run, its exit, its artifacts and its corpus's accepted count, `scripts/audit/fuzz.py` in the gate's version stage (ADR-0039); a target per way in, **nothing** |
| **T7** | A golden image is added or replaced only with the human's approval. The agent first reads the new image and the old one (the Read tool shows an image) and says what changed; a failing golden test is never fixed by replacing its image alone | nothing; review the diff of `tests/golden/` |
| **T8** | An integration test's reference is worked out by a method independent of the code under test (another formula, another construction), so that an error shared by both cannot pass (ADR-0022) | nothing; review |
| **T9** | Code that builds a test's input (a fixture: a profile, a shape, a graph) asserts numerically the properties it is meant to have (monotone, within a range, a count) before its output is compared or an image is read (ADR-0022) | nothing; review |
| **T10** | Before a version is set (V2), and when a way of reading untrusted input is added, the input boundary is reviewed: for each way untrusted input enters, and each public function taking what a reader returns (a graph read, evaluated, written as a B-rep or STL), what it reaches by default that nothing needs, what costly work runs before its limits, and which settings weaken a check together. Each finding is shown by a test or a fuzz input that fails before its fix (T3) (ADR-0024) | the milestone's checklist in ROADMAP.md; that brodo's optional output stays out of stampino's build, the audit (`png` not reached); the probe, `xtask boundary`'s cases each run and timed by `scripts/audit/boundary.py` in the gate's version stage, a case failing only when it does not run (ADR-0039); the review itself, **nothing** |
| **T11** | A test that writes a part built from a `Template` as STL checks, for each part that declares a minimum wall thickness (a casing, a shell), that `thin_walls` at that thickness reports nothing; a part that declares none, being thin at its edges by design (a blade), says so in the test (ADR-0025) | the audit: a file in `crates/*/tests/` that calls `instantiate(` and `write_stl(` calls `thin_walls(`; that each such part is checked, **nothing**; review |
| **T12** | Each file format stampino writes for another program (the SDF for brodo's readers, binary STL) has a test reading stampino's output by the format's published specification alone, its comment naming the document, the section and the version, or the date it was read (ADR-0016) | nothing; review |
| **T13** | A time quoted in a document, a plan or a report is measured by `scripts/audit/timed.py`, on a quiet machine, its load averaged over 1 minute under 2.5 and over 5 minutes under 4.0 at the start, and quoted with the loads it prints at the start and the end (ADR-0004). A time set against another, a change against what it replaces, is measured in the same session, the two run one after the other on that quiet machine, never against a figure from another run or one taken under a profiler (ADR-0004) | `timed.py` refuses to run a command on a machine that is not quiet, or with `--wait` waits for one, and fails a `cargo` command whose output shows it compiling, so that a time holds no build (ADR-0004); `scripts/hooks/claude_guard.py` blocks a command run by `time` or `/usr/bin/time` in Claude Code; that a quoted time was taken by it, and that two times set against each other ran one after the other, **nothing** |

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
`crates/stampino-param/tests/seeds.rs` checks that it opens a document of the current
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

| Check | Requirement |
| :--- | :--- |
The gate is three stages (ADR-0039 D3):

| Stage | When | What |
| :--- | :--- | :--- |
| **commit** | each commit, the hooks | the staged change and the message (AUDITING.md §2) |
| **push** | each push, the pre-push hook; `./scripts/audit/verify_compliance.sh` | every check, the history read from `origin/main` on, then the tests; it ends `=== AUDIT PASSED ===`. Run it with no edit in flight |
| **version** | before a version is set; `./scripts/audit/verify_compliance.sh --version` | the push stage with the whole history read, the fuzz round (`fuzz.py`, T6), the input boundary's probe (`boundary.py`, T10), and the version's checklist ([docs/templates/version.md](docs/templates/version.md)) |

| Check | Requirement |
| :--- | :--- |
| ROADMAP.md §1 | updated (PLANNING.md §1) |
| no test binary over 80 s of CPU in the dev profile | `scripts/audit/tests.py` runs each binary on its own, the doctests as one, and fails past it. CPU time, user and system, counts every thread, so the limit holds for the machine the gate runs on, of ten cores; a loaded machine stretches the wall time, not the CPU time (ADR-0039). stampino's crates are built there at opt-level 1, with overflow checks and debug assertions, its dependencies at 2 (`Cargo.toml`, ADR-0004) |
| no test process holding over 2 GB, a GB being 10⁹ bytes | `tests.py` builds the tests first, unmeasured, reads each run's largest resident memory, and fails past it (ADR-0004) |
| the push | the pre-push hook refuses a ref that is not HEAD and a tree with changes not committed, runs the gate, and refuses the push unless it passes (ADR-0021) |

There is no hosted CI; this gate, run locally, is the CI.

## 5. Versions

| Rule | Requirement | Enforced by |
| :--- | :--- | :--- |
| **V1** | The version is `0.MINOR.PATCH`, written once, in the workspace `Cargo.toml`; every crate takes `version.workspace = true` | `scripts/audit/workspace.py` |
| **V2** | Closing a milestone (ROADMAP.md §2) raises MINOR: M0 gives 0.1.0, M1 0.2.0. A change that only fixes the last version raises PATCH | nothing |
| **V3** | ROADMAP.md §5 lists each version with its date and the milestones it closed, and its last row is the version `Cargo.toml` states (0.0.0 while it is empty) | `scripts/audit/workspace.py` |
| **V4** | The commit that sets a version passes the gate (§4) and carries the local tag `v` + the version | nothing |
| **V5** | 1.0 is the human's decision, recorded in an ADR | nothing |
