#!/bin/bash
# The gate (AUDITING.md). Runs every mechanical check on CODING.md and TESTING.md, then the
# tests, and ends `=== AUDIT PASSED ===` or `=== AUDIT FAILED ===`. Each step is one
# `echo "[...]"` line, so the step list in AUDITING.md can be derived from this file.
set -u
cd "$(dirname "$0")/../.." || exit 1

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
# The project's own settings (scripts/audit/project.py).
setting() { python3 scripts/audit/project.py "$1"; }
TOOLS=$(setting TOOLS)
APPLICATIONS="$(setting APPLICATIONS) $TOOLS"
UNTRUSTED_INPUT=$(setting UNTRUSTED_INPUT)
TARGETS=$(setting TARGETS)
SRC_DIRS=$( (find crates -maxdepth 2 -type d -name src
    for tool in $TOOLS; do [ -d "$tool/src" ] && echo "$tool/src"; done) | sort | tr '\n' ' ')
# clippy on production code, the lints given warned, failing on any lint_filter.py reports
# (ADR-0002, ADR-0034). $1: what a failure to finish names; $2: the crates, as cargo's
# arguments; $3: lint_filter.py's own arguments, or none; the rest: the lints.
warned() {
    local what=$1 scope=$2 filter=$3 flags=() lint json
    shift 3
    for lint in "$@"; do flags+=(-W "$lint"); done
    # $scope and $filter are split into words.
    if json=$(cargo clippy $scope --lib --bins --quiet --message-format=json -- "${flags[@]}" \
            2>/dev/null); then
        python3 scripts/audit/lint_filter.py $filter "$@" <<<"$json" || ERROR=1
    else fail "clippy did not finish on $what"; fi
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
    clippy::panic clippy::unreachable clippy::todo clippy::unimplemented

echo "[Rules 2, 15, 19] No assert!, no recursion without a stated bound, exceptions only for listed lints..."
python3 scripts/audit/source.py || ERROR=1

echo "[Rule 3] No indexing or slicing in the crates that read untrusted input..."
checked=""
for crate in $UNTRUSTED_INPUT; do
    if ! grep -qw "$crate" <<<"$MEMBERS"; then fail "$crate (project.py) is not a member"; continue; fi
    warned "$crate" "-p $crate" "--under crates/$crate/" clippy::indexing_slicing
    checked+=" $crate"
done
[ -n "$checked" ] || echo "  PASS (no crate is listed in project.py)"

echo "[Rule 8] No String or anyhow errors in library crates..."
hits=""
for dir in $SRC_DIRS; do
    crate=$(basename "$(dirname "$dir")")
    grep -qw "$crate" <<<"$APPLICATIONS" && continue
    hits+=$(grep -rnE '\bResult<[^;{]*, *String *>|anyhow' "$dir" --include='*.rs' || true)
done
if [ -n "$hits" ]; then echo "$hits"; fail "untyped errors"; else echo "  PASS"; fi

echo "[Rule 9] No errors filtered away..."
# grep's status 1 is "none found"; any other but 0 is grep failing, which finds nothing and
# must not pass (ADR-0002).
hits=$(grep -rnE 'filter_map\(Result::ok\)|flat_map\(Result::ok\)|filter_map\(\|[a-z_]+\| *[a-z_]+\.ok\(\)\)' \
    $SRC_DIRS --include='*.rs')
case $? in
    0) echo "$hits"; fail "errors filtered away" ;;
    1) echo "  PASS" ;;
    *) fail "grep did not read the sources: $SRC_DIRS" ;;
esac

echo "[Rule 10] cargo fmt --all --check..."
if cargo fmt --all --check >/dev/null 2>&1; then echo "  PASS"
else cargo fmt --all --check 2>&1 | grep '^Diff in' | sort -u; fail "run 'cargo fmt --all'"; fi

# Rule 12: a crate that compiles C pulls `cc`.
echo "[Rule 12] No dependency compiles C ($TARGETS)..."
# A tree cargo did not print, a target misspelt among them, finds no cc and must not pass
# (ADR-0002).
c_builders="" unread=""
for member in $MEMBERS; do
    for triple in $TARGETS; do
        if ! tree=$(cargo tree -p "$member" --target "$triple" --edges normal,build \
                --prefix none 2>/dev/null); then
            unread+=" $member($triple)"
        elif grep -q '^cc v' <<<"$tree"; then
            c_builders+=" $member($triple)"
        fi
    done
done
[ -z "$unread" ] || fail "cargo tree did not run for:$unread"
if [ -n "$c_builders" ]; then
    fail "these pull cc:$c_builders (cargo tree -p <crate> --target <triple> -i cc)"
elif [ -z "$unread" ]; then echo "  PASS"; fi

echo "[T1] Tests: no test file in src/, and #[ignore] only as needing what the repository lacks..."
stray=$(find $SRC_DIRS \( -name '*_test.rs' -o -name '*_tests.rs' -o -name 'test_*.rs' \
    -o -name 'tests.rs' -o -name 'test.rs' \) 2>/dev/null)
ignores=$(grep -rn --include='*.rs' '#\[ignore' $SRC_DIRS crates/*/tests 2>/dev/null | grep -v '#\[ignore = "needs ' || true)
[ -z "$stray" ] || { echo "$stray"; fail "test files in src/"; }
[ -z "$ignores" ] || { echo "$ignores"; fail "a test is switched off"; }
[ -n "$stray$ignores" ] || echo "  PASS"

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
if out=$(cargo deny check 2>&1); then echo "  PASS"
else echo "$out" | grep -E "^error" | head -20; fail "cargo deny"; fi

echo "[Rule 13] cargo deny check licenses, on fuzz/, outside the workspace (ADR-0006)..."
if [ ! -f fuzz/Cargo.toml ]; then echo "  PASS (no fuzz/)"
elif out=$(cargo deny --manifest-path fuzz/Cargo.toml check licenses 2>&1); then echo "  PASS"
else echo "$out" | grep -E "^error|rejected" | head -20; fail "cargo deny on fuzz/"; fi

echo "[S2] The local list of forbidden sources exists, and the repository names none of them..."
python3 scripts/hooks/provenance_guard.py --check || ERROR=1

echo "[S3] Every source file has its row in PROVENANCE.md..."
python3 scripts/audit/provenance.py || ERROR=1

echo "[Rule 14] Secrets, personal data and paths outside the project..."
ERROR_BEFORE=$ERROR; ERROR=0
[ "$(git config core.hooksPath)" = "scripts/hooks" ] \
    || fail "the commit hooks are not installed: git config core.hooksPath scripts/hooks"
# betterleaks reads no configuration it is not given (1.10.0: "automatic config loading
# disabled"): both name .betterleaks.toml, as the hooks do (ADR-0003).
rules=$(betterleaks config check -c .betterleaks.toml 2>&1 | sed -nE 's/^OK: ([0-9]+) rules.*/\1/p')
[ "${rules:-0}" -ge 100 ] || fail "betterleaks loaded ${rules:-no} rules; is [extend] missing?"
betterleaks dir . --no-banner --redact -c .betterleaks.toml >/dev/null 2>&1 \
    || fail "betterleaks: run 'betterleaks dir . --no-banner --redact -c .betterleaks.toml'"
out=$(python3 scripts/audit/paths.py) || { echo "$out"; ERROR=1; }
PERSONAL="${PERSONAL_LEAKS:-$HOME/.config/betterleaks/personal.toml}"
if [ ! -f "$PERSONAL" ]; then
    fail "no personal rules at \$PERSONAL_LEAKS or the default (AUDITING.md §2)"
else
    betterleaks dir . --no-banner --redact -c "$PERSONAL" >/dev/null 2>&1 \
        || fail "personal data in the working tree"
    # Names, which no content scan reads: tracked files, branches and tags.
    names=$( (git ls-files; git for-each-ref --format='%(refname)') 2>/dev/null)
    for config in .betterleaks.toml "$PERSONAL"; do
        betterleaks stdin --no-banner --redact -c "$config" <<<"$names" >/dev/null 2>&1 \
            || fail "a file, branch or tag name: run 'git ls-files' through betterleaks -c $config"
    done
    if git rev-parse --verify -q HEAD >/dev/null; then
        # The history too: a commit made with --no-verify skipped the hooks.
        betterleaks git . --no-banner --redact -c .betterleaks.toml >/dev/null 2>&1 \
            || fail "a secret or a path outside the project in the history"
        betterleaks git . --no-banner --redact -c "$PERSONAL" >/dev/null 2>&1 \
            || fail "personal data in the history"
        git log --format='%an%n%ae%n%cn%n%ce%n%B' \
            | betterleaks stdin --no-banner --redact -c "$PERSONAL" >/dev/null 2>&1 \
            || fail "personal data in a commit message or author"
    fi
fi
[ $ERROR -eq 0 ] && echo "  PASS"
[ $ERROR_BEFORE -eq 0 ] || ERROR=1

echo "[S1, S2] The provenance guard, on cases with a known answer..."
python3 scripts/audit/selftest.py || ERROR=1

echo "[T10] brodo's optional output stays out of the normal build (no png reached)..."
if cargo tree --workspace -e normal -i png 2>&1 | grep -q "^png v"; then
    fail "the workspace's normal build reaches png (TESTING.md T10, ADR-0024)"
else echo "  PASS"; fi

echo "[PLANNING §7] A retrospective is not overdue..."
python3 scripts/audit/retrospective.py || ERROR=1

echo "[PLANNING §6] A spike's report quotes only figures its output prints..."
python3 scripts/audit/reports.py || ERROR=1

echo "[Gate] cargo test --workspace, at most 2 GB held..."
# /usr/bin/time -l writes its report to its own standard error, the tests' output kept apart.
held_log=$(mktemp)
# Built first, unmeasured, so that the memory read below is the tests', not rustc's: a
# clean build alone held 1.73 GB (2026-11-04, ADR-0004).
cargo test --workspace --no-run --quiet >/dev/null 2>&1
if out=$(/usr/bin/time -l sh -c 'cargo test --workspace --quiet 2>&1' 2>"$held_log"); then
    echo "  PASS ($(grep -oE 'test result: ok\. [0-9]+ passed' <<<"$out" \
        | awk '{s += $4} END {print s + 0}') tests)"
    # TESTING.md §4: a test binary slower than this, in debug, calls for refactoring.
    slow=$(grep -oE 'finished in [0-9.]+s' <<<"$out" | awk '$3 + 0 > 10 {print $3}')
    if [ -n "$slow" ]; then
        echo "  test binaries over 10 s: $(echo $slow)"; fail "a test binary over 10 s (TESTING.md §4)"
    fi
    # TESTING.md §4: the largest resident memory a test process held, in GB of 10^9 bytes.
    held=$(awk '/maximum resident set size/ {printf "%.2f", $1 / 1e9}' "$held_log")
    if [ -z "$held" ]; then fail "the tests' memory was not read (TESTING.md §4)"
    elif awk -v h="$held" 'BEGIN {exit !(h > 2)}'; then
        fail "the tests held $held GB, past 2 GB (TESTING.md §4)"
    else echo "  held $held GB at most"; fi
else echo "$out" | grep -E "^test .* FAILED|^error|panicked" | head -20; fail "cargo test"; fi
rm -f "$held_log"

if [ $ERROR -ne 0 ]; then echo "=== AUDIT FAILED ==="; exit 1; fi
echo "=== AUDIT PASSED ==="
