#!/bin/bash
# The gate (AUDITING.md). Runs every mechanical check on CODING.md and TESTING.md, then the
# tests, and ends `=== AUDIT PASSED ===` or `=== AUDIT FAILED ===`. Each step is one
# `echo "[...]"` line, so the step list in AUDITING.md can be derived from this file.
#
#   verify_compliance.sh             the push stage: the history read from origin/main on
#   verify_compliance.sh --version   the version stage: the whole history (ADR-0039 D3)
set -u
cd "$(dirname "$0")/../.." || exit 1

case "${1:-}" in
    "") STAGE=push ;;
    --version) STAGE=version ;;
    *) echo "usage: verify_compliance.sh [--version]"; exit 2 ;;
esac

# A neutral environment. An empty RUSTFLAGS overrides `rustflags` in any cargo
# configuration, the user's included, which could otherwise switch a lint off (Rule 19).
export RUSTFLAGS=""
unset CARGO_ENCODED_RUSTFLAGS CLIPPY_CONF_DIR RUSTDOCFLAGS

ERROR=0
fail() { echo "  FAIL: $*"; ERROR=1; }
# Each compiler error with its location, without the warnings around it.
errors_only() { awk '/^error/ { e = $0; next } e && /^ *--> / { print e; print; e = "" }' | head -40; }
for tool in cargo cargo-deny betterleaks python3 git; do
    command -v "$tool" >/dev/null 2>&1 || { echo "missing tool: $tool"; exit 1; }
done
# The tree judged, noted now and recorded at a pass if unchanged (ADR-0021 G6).
python3 scripts/audit/passed.py start || { echo "the tree judged was not noted"; exit 1; }
# The project's own settings (scripts/audit/project.py).
setting() { python3 scripts/audit/project.py "$1"; }
TOOLS=$(setting TOOLS)
APPLICATIONS="$(setting APPLICATIONS) $TOOLS"
UNTRUSTED_INPUT=$(setting UNTRUSTED_INPUT)
TARGETS=$(setting TARGETS)
SRC_DIRS=$( (find crates -maxdepth 2 -type d -name src
    for tool in $TOOLS; do [ -d "$tool/src" ] && echo "$tool/src"; done) | sort | tr '\n' ' ')
# The checks that run a tool, run on cases with a known answer by controls.sh (ADR-0003).
AUDIT_DIR=scripts/audit
# shellcheck source=checks.sh
. "$AUDIT_DIR/checks.sh"
# A check's status: 0 passes, 1 fails on what it found, 2 fails as its tool did not run.
judged() {
    case $1 in
        0) echo "  PASS" ;;
        1) fail "$2" ;;
        *) fail "$3" ;;
    esac
}
MEMBERS=$(cargo metadata --no-deps --format-version 1 \
    | python3 -c "import sys,json;print(' '.join(p['name'] for p in json.load(sys.stdin)['packages']))")

echo "=== audit ==="

echo "[Toolchain] rust-version, the pin and the running compiler agree..."
pin=$(sed -nE 's/^channel = "([0-9.]+)"/\1/p' rust-toolchain.toml)
stated=$(sed -nE 's/^rust-version = "([0-9.]+)"/\1/p' Cargo.toml)
running=$(rustc --version | awk '{print $2}')
if [ "${pin%.*}" != "$stated" ]; then fail "rust-version $stated, pin $pin"
elif [ "$running" != "$pin" ]; then fail "rustc $running runs, $pin is pinned"
else echo "  PASS ($pin)"; fi

echo "[Tools] cargo-deny and betterleaks, and at a version cargo-fuzz, run the versions project.py states..."
if [ "$STAGE" = version ]; then python3 scripts/audit/tools.py --version || ERROR=1
else python3 scripts/audit/tools.py || ERROR=1; fi

echo "[Rules 4, 11, 13, 19, 20, L1, V1, V3, T6] Workspace members, lint inheritance, layer order, git pins, version, fuzzer..."
python3 scripts/audit/workspace.py || ERROR=1

echo "[Rules 1, 6, 7, 9, 10, 16, 17, 18, 19] cargo clippy --workspace --all-targets -D warnings..."
clippy_out=$(cargo clippy --workspace --all-targets --quiet -- -D warnings 2>&1)
clippy_status=$?
# clippy.toml paths that resolve to nothing are warnings `-D warnings` does not promote.
if grep -q "does not refer to a" <<<"$clippy_out"; then
    grep -A2 "does not refer to a" <<<"$clippy_out"; fail "clippy.toml names a path that does not exist"
elif [ $clippy_status -ne 0 ]; then
    errors_only <<<"$clippy_out"; fail "clippy"
else echo "  PASS"; fi

# Rules 2 and 3 apply to production code only, so they run apart from the clippy step above.
# The workspace lints fire here too; lint_filter.py keeps each step to its own lints.
# Both warn rather than deny their lints and fail if clippy does not finish: a finding
# that stops the build of one crate would otherwise leave the crates above it unlinted,
# and the step would pass having checked them not at all (ADR-0002).
echo "[Rule 2] No panic in production code..."
warned "the workspace" "--workspace" "" clippy::unwrap_used clippy::expect_used \
    clippy::panic clippy::unreachable clippy::todo clippy::unimplemented || ERROR=1

echo "[Rules 2, 15, 18, 19, 23] No assert!, no recursion without a stated bound, prints only where expected, exceptions only for listed lints, no path out of a sealed module..."
python3 scripts/audit/source.py || ERROR=1

echo "[Rule 3] No indexing or slicing in the crates that read untrusted input..."
checked=""
for crate in $UNTRUSTED_INPUT; do
    if ! grep -qw "$crate" <<<"$MEMBERS"; then fail "$crate (project.py) is not a member"; continue; fi
    warned "$crate" "-p $crate" "--under crates/$crate/" clippy::indexing_slicing || ERROR=1
    checked+=" $crate"
done
[ -n "$checked" ] || echo "  PASS (no crate is listed in project.py)"

echo "[Rules 8, 9] No String or anyhow errors in library crates, no errors filtered away..."
python3 scripts/audit/source.py --errors || ERROR=1

echo "[Rule 10] cargo fmt --all --check..."
if cargo fmt --all --check >/dev/null 2>&1; then echo "  PASS"
else cargo fmt --all --check 2>&1 | grep '^Diff in' | sort -u; fail "run 'cargo fmt --all'"; fi

# Rule 12: a crate that compiles C pulls `cc`.
echo "[Rule 12] No dependency compiles C ($TARGETS)..."
cc_reached Cargo.toml "$MEMBERS" "$TARGETS"
judged $? "a member pulls cc (cargo tree -p <crate> --target <triple> -i cc)" \
    "cargo tree did not run for a member and target"

echo "[T1] Tests: no test file in src/, and #[ignore] only as needing what the repository lacks..."
ERROR_BEFORE=$ERROR; ERROR=0
stray_tests $SRC_DIRS
case $? in 0) ;; 1) fail "test files in src/" ;; *) fail "find did not read $SRC_DIRS" ;; esac
switched_off $SRC_DIRS crates/*/tests
case $? in 0) ;; 1) fail "a test is switched off" ;; *) fail "grep did not read the tests" ;; esac
[ $ERROR -eq 0 ] && echo "  PASS"
[ $ERROR_BEFORE -eq 0 ] || ERROR=1

echo "[T11] A test that writes a template's part as STL checks its walls..."
unchecked=""
for f in crates/*/tests/*.rs; do
    if grep -q 'instantiate(' "$f" && grep -q 'write_stl(' "$f" && ! grep -q 'thin_walls(' "$f"; then
        unchecked="$unchecked $f"
    fi
done
if [ -n "$unchecked" ]; then
    fail "these write a template's part as STL and never call thin_walls:$unchecked (TESTING.md T11)"
else echo "  PASS"; fi

echo "[Docs] Language, tense, links, ADR index, rustdoc..."
python3 scripts/audit/documents.py || ERROR=1
if ! out=$(RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --quiet 2>&1); then
    echo "$out" | head -20; fail "cargo doc"
fi

echo "[Rule 13] cargo deny check (licences, advisories, bans, sources)..."
denied deny.toml Cargo.toml
judged $? "cargo deny" "cargo deny"

echo "[Rule 13] cargo deny check licenses, on fuzz/, outside the workspace (ADR-0006)..."
if [ ! -f fuzz/Cargo.toml ]; then echo "  PASS (no fuzz/)"
else denied deny.toml fuzz/Cargo.toml licenses; judged $? "cargo deny on fuzz/" "cargo deny on fuzz/"; fi

echo "[S2] The local list of forbidden sources exists, and the repository names none of them..."
python3 scripts/hooks/provenance_guard.py --check || ERROR=1

echo "[S3] Every source file has its row in PROVENANCE.md..."
python3 scripts/audit/provenance.py || ERROR=1

echo "[Rule 14, L4] Secrets, personal data, paths outside the project and scripts outside scripts/..."
ERROR_BEFORE=$ERROR; ERROR=0
[ "$(git config core.hooksPath)" = "scripts/hooks" ] \
    || fail "the commit hooks are not installed: git config core.hooksPath scripts/hooks"
# betterleaks reads no configuration it is not given (1.10.0: "automatic config loading
# disabled"): both name .betterleaks.toml, as the hooks do (ADR-0003).
leak_rules .betterleaks.toml || fail "too few betterleaks rules; is [extend] missing?"
leaks .betterleaks.toml dir . \
    || fail "betterleaks: run 'betterleaks dir . --no-banner --redact -c .betterleaks.toml'"
out=$(python3 scripts/audit/paths.py) || { echo "$out"; ERROR=1; }
PERSONAL="${PERSONAL_LEAKS:-$HOME/.config/betterleaks/personal.toml}"
if [ ! -f "$PERSONAL" ]; then
    fail "no personal rules at \$PERSONAL_LEAKS or the default (AUDITING.md §2)"
else
    leaks "$PERSONAL" dir . || fail "personal data in the working tree"
    # Names, which no content scan reads: tracked files, branches and tags.
    # git failing gives no names, which must not pass (ADR-0003).
    names=$(git ls-files) && refs=$(git for-each-ref --format='%(refname)') \
        || fail "git did not list the tracked files and refs, so no name was checked"
    names+=$'\n'"${refs:-}"
    for config in .betterleaks.toml "$PERSONAL"; do
        leaks "$config" stdin <<<"$names" \
            || fail "a file, branch or tag name: run 'git ls-files' through betterleaks -c $config"
    done
    if git rev-parse --verify -q HEAD >/dev/null; then
        # The history too: a commit made with --no-verify skipped the hooks. At a push,
        # the commits not yet on origin/main, those pushed having passed it; at a version,
        # or with no origin/main, the whole history (ADR-0039 D3).
        range=()
        if [ "$STAGE" = push ] && git rev-parse --verify -q origin/main >/dev/null; then
            range=(origin/main..HEAD)
        fi
        echo "  the history read: ${range[*]:-all of it}"
        leaks .betterleaks.toml git . ${range[@]+--log-opts="${range[*]}"} \
            || fail "a secret or a path outside the project in the history"
        leaks "$PERSONAL" git . ${range[@]+--log-opts="${range[*]}"} \
            || fail "personal data in the history"
        if ! authored=$(git log --format='%an%n%ae%n%cn%n%ce%n%B' ${range[@]+"${range[@]}"}); then
            fail "git log did not run, so no commit message was checked"
        else
            leaks "$PERSONAL" stdin <<<"$authored" || fail "personal data in a commit message or author"
        fi
    fi
fi
[ $ERROR -eq 0 ] && echo "  PASS"
[ $ERROR_BEFORE -eq 0 ] || ERROR=1

echo "[S1, S2] The provenance guard, on cases with a known answer..."
python3 scripts/audit/selftest.py || ERROR=1

echo "[ADR-0003] The audit's checks that run a tool, on cases with a known answer..."
bash scripts/audit/controls.sh || ERROR=1

echo "[T10] brodo's optional output stays out of the normal build (no png reached)..."
reaches Cargo.toml png
judged $? "the workspace's normal build reaches png (TESTING.md T10, ADR-0024)" \
    "cargo tree did not run on the workspace"

echo "[PLANNING §7] A retrospective is not overdue..."
python3 scripts/audit/retrospective.py || ERROR=1

echo "[PLANNING §6, T13] A spike's report quotes only figures its output prints, its times timed..."
python3 scripts/audit/reports.py || ERROR=1

# The slow steps run only once every step above passes: the gate fails either way, and is run
# whole again on the tree mended (ADR-0021 G7).
if [ $ERROR -ne 0 ]; then
    echo "[Gate] The tests, and what follows them, not run: a step above failed"
    STAGE=stopped
else
    echo "[Gate] The tests, each binary at most 80 s of CPU and 2 GB held, those needing DRAWEXE too..."
    if [ "$STAGE" = version ]; then
        python3 scripts/audit/tests.py --version || ERROR=1
    else
        python3 scripts/audit/tests.py || ERROR=1
    fi
fi

if [ "$STAGE" = version ]; then
    echo "[V4] Each release before the one being set has its tag, on a commit stating it..."
    python3 scripts/audit/workspace.py --tags || ERROR=1
    echo "[T6] The fuzz round, every target 900 s with no finding..."
    python3 scripts/audit/fuzz.py || ERROR=1
    echo "[T10] The input boundary's probe, each case timed, none failing to run..."
    python3 scripts/audit/boundary.py || ERROR=1
fi

if [ $ERROR -eq 0 ]; then
    echo "[G6] The tree judged is recorded, unchanged since the start..."
    python3 scripts/audit/passed.py end || ERROR=1
fi

if [ $ERROR -ne 0 ]; then
    # Kept for the unit's end to say (PLANNING.md §1, ADR-0040).
    python3 scripts/audit/redone.py "the gate failed" || echo "  the failure was not kept"
    echo "=== AUDIT FAILED ==="; exit 1
fi
echo "=== AUDIT PASSED ==="
