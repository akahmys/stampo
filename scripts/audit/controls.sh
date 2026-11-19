#!/bin/bash
# The audit's checks that run a tool (checks.sh), each run on cases with a known answer
# (ADR-0003): what it must find, what it must pass, and where it can, its tool failing,
# which must not pass. A check run without its configuration, or taking its tool's failure
# for a pass, then fails here. The cases are planted in a temporary directory; the leak
# probes are built at run time, since written out they would fail the audit's own scan.
set -u
cd "$(dirname "$0")/../.." || exit 1
ROOT=$PWD
AUDIT_DIR=$ROOT/scripts/audit
# shellcheck source=checks.sh
. "$AUDIT_DIR/checks.sh"

PLANT=$(mktemp -d) || exit 1
trap 'rm -rf "$PLANT"' EXIT
FAILED=0 COUNT=0

# Runs the check $3... and fails unless its status is $1; $2 names the case.
expect() {
    local want=$1 label=$2 got
    shift 2
    "$@" >/dev/null 2>&1
    got=$?
    COUNT=$((COUNT + 1))
    [ "$got" -eq "$want" ] && return 0
    echo "  FAIL: $label: status $got, not $want"
    FAILED=1
}

# A file holding $2, at $1 under the plant.
plant() {
    mkdir -p "$PLANT/$(dirname "$1")"
    printf '%s\n' "$2" >"$PLANT/$1"
}

# A crate $1 of the licence $2, its source $3, depending on the crates $4... by path.
plant_crate() {
    local name=$1 licence=$2 source=$3 dep deps=""
    shift 3
    for dep in "$@"; do deps+="$dep = { path = \"../$dep\" }"$'\n'; done
    plant "$name/Cargo.toml" "[package]
name = \"$name\"
version = \"1.0.0\"
edition = \"2021\"
license = \"$licence\"

[dependencies]
$deps
[workspace]"
    plant "$name/src/lib.rs" "$source"
}

# Rule 8, Rule 9: grep over Rust sources.
plant clean/lib.rs 'pub fn f() -> Result<(), Error> { Ok(()) }'
plant untyped/lib.rs 'pub fn f() -> Result<(), String> { Ok(()) }'
plant filtered/lib.rs 'pub fn f() { let _ = it.filter_map(Result::ok).count(); }'
plant unreadable/lib.rs 'pub fn f() {}'
chmod 000 "$PLANT/unreadable/lib.rs"
for pattern in UNTYPED FILTERED; do
    expect 0 "$pattern on clean code" grep_rust "${!pattern}" "$PLANT/clean"
    expect 2 "$pattern on a directory not there" grep_rust "${!pattern}" "$PLANT/none"
    expect 2 "$pattern on a file grep cannot read" grep_rust "${!pattern}" "$PLANT/unreadable"
done
expect 1 "an untyped error" grep_rust "$UNTYPED" "$PLANT/untyped"
expect 1 "an error filtered away" grep_rust "$FILTERED" "$PLANT/filtered"

# T1: test files in src/, and tests switched off.
plant stray/src/tests.rs ''
plant ignored/a.rs '#[ignore] fn t() {}'
plant needs/a.rs '#[ignore = "needs a tool"] fn t() {}'
expect 1 "a test file in src/" stray_tests "$PLANT/stray/src"
expect 0 "no test file in src/" stray_tests "$PLANT/clean"
expect 2 "src/ not there" stray_tests "$PLANT/none"
expect 1 "a test switched off" switched_off "$PLANT/ignored"
expect 0 "a test ignored as needing a tool" switched_off "$PLANT/needs"
expect 2 "tests not there" switched_off "$PLANT/none"

# Rules 2, 3, 12, 13 and T10: a crate that panics, indexes, is under a licence deny.toml
# does not allow, and pulls a `cc` and a `png`, path crates of those names; and a clean one.
plant_crate cc MIT ''
plant_crate png MIT ''
plant_crate dirty GPL-3.0-only 'pub fn f(v: &[u32]) -> u32 { v[0] + Some(1).unwrap() }' cc png
plant_crate tidy MIT 'pub fn f(v: &[u32]) -> Option<&u32> { v.first() }'
plant_crate broken MIT 'pub fn f() -> u32 {'
dirty=$PLANT/dirty/Cargo.toml tidy=$PLANT/tidy/Cargo.toml
target=x86_64-unknown-linux-gnu
expect 1 "a member pulling cc" cc_reached "$dirty" dirty "$target"
expect 0 "a member pulling no cc" cc_reached "$tidy" tidy "$target"
expect 2 "a target misspelt" cc_reached "$tidy" tidy "$target-misspelt"
expect 1 "png reached" reaches "$dirty" png
expect 0 "png not in the lock file" reaches "$tidy" png
expect 2 "a manifest not there" reaches "$PLANT/none/Cargo.toml" png
expect 1 "a licence not allowed" denied "$ROOT/deny.toml" "$dirty" licenses
expect 0 "an allowed licence" denied "$ROOT/deny.toml" "$tidy" licenses
expect 1 "a manifest not there" denied "$ROOT/deny.toml" "$PLANT/none/Cargo.toml" licenses
expect 1 "a panic" warned dirty "--manifest-path $dirty" "" clippy::unwrap_used
expect 1 "an index" warned dirty "--manifest-path $dirty" "--under src/" clippy::indexing_slicing
expect 0 "no panic, no index" warned tidy "--manifest-path $tidy" "" clippy::unwrap_used \
    clippy::indexing_slicing
expect 2 "a crate that does not build" warned broken "--manifest-path $PLANT/broken/Cargo.toml" \
    "" clippy::unwrap_used

# Rule 14: betterleaks with the project's configuration, which holds the rule for a path
# outside the project; without it the default rules alone pass the probe.
config=$ROOT/.betterleaks.toml
probe="/Us""ers/someone/notes.txt"
plant leaky/a.txt "see $probe"
plant tidy-text/a.txt 'nothing to see'
plant one-rule.toml '[[rules]]
id = "one"
regex = '"'''one-rule-only'''"
expect 0 "the project's rules" leak_rules "$config"
expect 1 "a configuration without [extend]" leak_rules "$PLANT/one-rule.toml"
expect 1 "a path outside the project" leaks "$config" dir "$PLANT/leaky"
expect 0 "a tree with no leak" leaks "$config" dir "$PLANT/tidy-text"
expect 1 "a path outside the project, as a name" leaks "$config" stdin <<<"$probe"
for repo in leaky tidy-text; do
    git -C "$PLANT/$repo" init -q && git -C "$PLANT/$repo" add -A \
        && git -C "$PLANT/$repo" -c user.name=control -c user.email=control@example.com \
            commit -q -m control || { echo "  FAIL: git did not commit the $repo case"; FAILED=1; }
done
expect 1 "a path outside the project in the history" leaks "$config" git "$PLANT/leaky"
expect 0 "a history with no leak" leaks "$config" git "$PLANT/tidy-text"
# The push stage reads a range of the history (ADR-0039 D3): a leak in the range is found,
# one before it is not, so that a range that reads nothing does not pass.
plant tidy-text/b.txt "see $probe"
plant leaky/b.txt 'nothing to see'
for repo in leaky tidy-text; do
    git -C "$PLANT/$repo" add -A && git -C "$PLANT/$repo" -c user.name=control \
        -c user.email=control@example.com commit -q -m second \
        || { echo "  FAIL: git did not commit the $repo case's second commit"; FAILED=1; }
done
expect 1 "a leak in the range read" leaks "$config" git "$PLANT/tidy-text" --log-opts=HEAD~1..HEAD
expect 0 "a leak before the range read" leaks "$config" git "$PLANT/leaky" --log-opts=HEAD~1..HEAD

if [ $FAILED -ne 0 ]; then exit 1; fi
echo "  PASS ($COUNT cases)"
