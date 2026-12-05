# Q38's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q38-sensitivity/run.sh >> spikes/q38-sensitivity/OUTPUT.txt 2>&1
#
# A copy of the base commit, the one the patch was written against, with
# `sensitivity.patch` applied: a dual number in p carried through the graph's numbers, the
# shapes' constants, the placements and the joins' lengths.
set -eu

base=d4f64ce
repo=$(git rev-parse --show-toplevel)
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q38-sensitivity.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive "$base" | tar -x -C "$copy"
rm -rf "$copy/spikes/q38-sensitivity"
mkdir -p "$copy/spikes/q38-sensitivity"
cp -R "$repo/spikes/q38-sensitivity/Cargo.toml" "$repo/spikes/q38-sensitivity/Cargo.lock" \
    "$repo/spikes/q38-sensitivity/rust-toolchain.toml" "$repo/spikes/q38-sensitivity/src" \
    "$copy/spikes/q38-sensitivity/"
(cd "$copy" && patch -p2 < "$repo/spikes/q38-sensitivity/sensitivity.patch")

echo "## The patch: files, lines added, lines removed"
grep -c '^+++ ' "$repo/spikes/q38-sensitivity/sensitivity.patch"
grep -c '^+[^+]' "$repo/spikes/q38-sensitivity/sensitivity.patch"
grep -c '^-[^-]' "$repo/spikes/q38-sensitivity/sensitivity.patch"

echo "## The patched crates' unit tests"
cargo test --quiet --manifest-path "$copy/Cargo.toml" -p stampino -p stampino-param --lib --offline

cargo build --quiet --manifest-path "$copy/spikes/q38-sensitivity/Cargo.toml" --offline
bin="$copy/spikes/q38-sensitivity/target/debug/q38-sensitivity"

"$bin" fixtures

echo "## The times: the field, and the field with its derivative, at 10^6 and 10^7 points"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 1000000 plain
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 1000000 sens
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 10000000 plain
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 10000000 sens
