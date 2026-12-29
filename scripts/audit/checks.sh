# The audit's checks that run a tool, each a function of its inputs (ADR-0003): sourced by
# verify_compliance.sh, which runs them on the project, and by controls.sh, which runs them
# on cases with a known answer, so that a check that cannot find what it looks for fails
# the audit. Each prints what it finds and returns 0 when it finds nothing, 1 when it finds
# something, and 2 when its tool did not run: a tool that fails finds nothing, which must
# not pass.

# Whether each of the directories $@ is there and readable. grep -r with --include skips a
# path not there as not matching, silently and with status 1, "none found" (BSD grep,
# measured 2026-11-09), so each directory is looked at first.
readable() {
    local dir
    for dir in "$@"; do
        [ -d "$dir" ] && [ -r "$dir" ] || { echo "not a readable directory: $dir"; return 1; }
    done
}

# Test files in the directories $@, which are src/ directories (T1).
stray_tests() {
    local found
    found=$(find "$@" \( -name '*_test.rs' -o -name '*_tests.rs' -o -name 'test_*.rs' \
        -o -name 'tests.rs' -o -name 'test.rs' \)) || return 2
    [ -z "$found" ] && return 0
    echo "$found"
    return 1
}

# Tests switched off under the directories $@: an `#[ignore` whose reason does not say what
# the repository lacks (T1).
switched_off() {
    local hits
    readable "$@" || return 2
    hits=$(grep -rn --include='*.rs' '#\[ignore' "$@")
    case $? in 0) ;; 1) return 0 ;; *) return 2 ;; esac
    hits=$(grep -v '#\[ignore = "needs ' <<<"$hits")
    [ -z "$hits" ] && return 0
    echo "$hits"
    return 1
}

# The members $2 of the workspace of the manifest $1 that pull `cc`, a crate compiling C, on
# any of the targets $3 (Rule 12): `cc: <member>(<target>)`, or `unread: ...` for a tree
# cargo did not print, a target misspelt among them.
cc_reached() {
    local manifest=$1 members=$2 targets=$3 member triple tree status=0
    for member in $members; do
        for triple in $targets; do
            if ! tree=$(cargo tree --manifest-path "$manifest" -p "$member" --target "$triple" \
                    --edges normal,build --prefix none 2>/dev/null); then
                echo "unread: $member($triple)"
                status=2
            elif grep -q '^cc v' <<<"$tree"; then
                echo "cc: $member($triple)"
                [ $status -eq 2 ] || status=1
            fi
        done
    done
    return $status
}

# The documentation of the workspace of the manifest $1 that rustdoc warns of, a link that does
# not resolve among it, once as a user sees it and once with the private items (Rule 10):
# without them a comment on a private item is not read. cargo's status does not tell a
# warning denied from its own failure: both are 1.
documented() {
    local manifest=$1 private out status=0
    for private in "" --document-private-items; do
        # $private is one word or none.
        out=$(RUSTDOCFLAGS="-D warnings" cargo doc --manifest-path "$manifest" --workspace \
            --no-deps --quiet $private 2>&1) && continue
        echo "$out" | grep -E "^error|^ *-->" | head -20
        status=1
    done
    return $status
}

# Whether the normal build of the workspace of the manifest $1 reaches the package $2
# (T10).
reaches() {
    local tree
    tree=$(cargo tree --manifest-path "$1" --workspace -e normal -i "$2" 2>&1) || {
        # cargo refuses -i for a package the lock file does not hold, which none reaches.
        grep -q "did not match any packages" <<<"$tree" && return 0
        echo "$tree" | head -5
        return 2
    }
    grep -q "^$2 v" <<<"$tree" || return 0
    echo "$tree" | head -5
    return 1
}

# cargo deny's checks $3... on the workspace of the manifest $2, with the configuration $1
# (Rule 13). cargo deny's status does not tell a finding from its own failure: both are 1.
denied() {
    local config=$1 manifest=$2 out
    shift 2
    out=$(cargo deny --config "$config" --manifest-path "$manifest" check "$@" 2>&1) && return 0
    echo "$out" | grep -E "^error|rejected" | head -20
    return 1
}

# Whether betterleaks loads fewer than 100 rules from the configuration $1, its default
# ones left out by a missing [extend], or none (AUDITING.md §2).
leak_rules() {
    local rules
    rules=$(betterleaks config check -c "$1" 2>&1 | sed -nE 's/^OK: ([0-9]+) rules.*/\1/p')
    [ "${rules:-0}" -ge 100 ] && return 0
    echo "betterleaks loaded ${rules:-no} rules"
    return 1
}

# betterleaks with the configuration $1 over `dir`, `git` or `stdin` ($2) of $3 (Rule 14).
# betterleaks' status does not tell a finding from its own failure: both are 1.
leaks() {
    local config=$1 how=$2
    shift 2
    betterleaks "$how" "$@" --no-banner --redact -c "$config" >/dev/null 2>&1 || return 1
}

# clippy's lints $4... over the libraries and binaries of $2, cargo's arguments split into
# words, filtered by lint_filter.py with its arguments $3, also split (Rules 2, 3; ADR-0002,
# ADR-0034). The lints are warned, not denied, so that a finding in one crate leaves the
# crates above it linted; clippy not finishing is 2. $1 names what a failure names.
warned() {
    local what=$1 scope=$2 filter=$3 flags=() lint json
    shift 3
    for lint in "$@"; do flags+=(-W "$lint"); done
    # $scope and $filter are split into words.
    if ! json=$(cargo clippy $scope --lib --bins --quiet --message-format=json -- \
            "${flags[@]}" 2>/dev/null); then
        echo "  clippy did not finish on $what"
        return 2
    fi
    python3 "$AUDIT_DIR/lint_filter.py" $filter "$@" <<<"$json" || return 1
}
