# Q37's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q37-step-write-cost/run.sh >> spikes/q37-step-write-cost/OUTPUT.txt 2>&1
#
# One copy of the base commit, unpatched. Each fixture at each size: the B-rep built alone,
# then built and written as STEP, each timed; then its counts, untimed.
set -eu

base=abf5b5c
repo=$(git rev-parse --show-toplevel)
echo "## run.sh $base $(date +%Y-%m-%d)"

work=$(mktemp -d "${TMPDIR:-/tmp}/q37-step-write-cost.XXXXXX")
trap 'rm -rf "$work"' EXIT

git archive "$base" | tar -x -C "$work"
rm -rf "$work/spikes/q37-step-write-cost"
mkdir -p "$work/spikes/q37-step-write-cost"
cp -R "$repo/spikes/q37-step-write-cost/Cargo.toml" "$repo/spikes/q37-step-write-cost/Cargo.lock" \
    "$repo/spikes/q37-step-write-cost/rust-toolchain.toml" "$repo/spikes/q37-step-write-cost/src" \
    "$work/spikes/q37-step-write-cost/"
cargo build --quiet --manifest-path "$work/spikes/q37-step-write-cost/Cargo.toml" --offline
bin="$work/spikes/q37-step-write-cost/target/debug/q37-step-write-cost"
timed="$repo/scripts/audit/timed.py"

{
    for c in "w2 100" "w2 1000" "w1 25" "w1 256" "wc 6" "wc 64" "l2 100" "l2 1000" "lc 1" \
        "sc 24" "sc 240" "blade 1" "m1 1" "volute 1"; do
        set -- $c
        echo "### $1 $2"
        python3 "$timed" --wait "$bin" build "$1" "$2"
        python3 "$timed" --wait "$bin" write "$1" "$2"
        "$bin" count "$1" "$2"
    done
    # Fixtures the model is not fitted on, to show whether it predicts them.
    echo "## held out"
    for c in "w2 300" "w1 100" "wc 20" "l2 300" "sc 60"; do
        set -- $c
        echo "### $1 $2"
        python3 "$timed" --wait "$bin" build "$1" "$2"
        python3 "$timed" --wait "$bin" write "$1" "$2"
        "$bin" count "$1" "$2"
    done
} 2>&1 | tee "$work/runs.txt"

# Every figure REPORT.md quotes beyond the runs: per unit, growth, the model, the limits.
"$bin" fit "$work/runs.txt"

# The heaviest writes the limits admit: copies of one shape, counted once a copy. One copy's
# counts, then 31 and 124 copies of each, and 1024 blades, `MAX_SOLIDS`, as ADR-0030
# measured them; 992 circles swept, `MAX_FACES`, held at about 14 GB by 124's, not run.
echo "## limits"
"$bin" count pb 1
"$bin" count pw 1
for c in "pb 31" "pb 124" "pw 31" "pw 124" "pb 1024"; do
    set -- $c
    echo "### $1 $2"
    python3 "$timed" --wait "$bin" write "$1" "$2"
done
