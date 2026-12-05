# Q38b's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q38b-search/run.sh >> spikes/q38b-search/OUTPUT.txt 2>&1
#
# A copy of the base commit, the one the patches were written against, with Q38's
# `sensitivity.patch` applied and then `search.patch`: the dual carried through a scroll's
# angles and centre z, a loft's sections' fractions, and a field found numerically moved by
# p, each search's foot carrying the implicit function's tangent.
set -eu

base=23c2f6b
repo=$(git rev-parse --show-toplevel)
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q38b-search.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive "$base" | tar -x -C "$copy"
rm -rf "$copy/spikes/q38b-search"
mkdir -p "$copy/spikes/q38b-search"
cp -R "$repo/spikes/q38b-search/Cargo.toml" "$repo/spikes/q38b-search/Cargo.lock" \
    "$repo/spikes/q38b-search/rust-toolchain.toml" "$repo/spikes/q38b-search/src" \
    "$copy/spikes/q38b-search/"
(cd "$copy" && patch -p2 < "$repo/spikes/q38-sensitivity/sensitivity.patch")
(cd "$copy" && patch -p1 < "$repo/spikes/q38b-search/search.patch")

echo "## The patch: files, lines added, lines removed"
grep -c '^+++ ' "$repo/spikes/q38b-search/search.patch"
grep -c '^+[^+]' "$repo/spikes/q38b-search/search.patch"
grep -c '^-[^-]' "$repo/spikes/q38b-search/search.patch"

echo "## The patched crates' unit tests"
cargo test --quiet --manifest-path "$copy/Cargo.toml" -p stampino -p stampino-param --lib --offline

cargo build --quiet --manifest-path "$copy/spikes/q38b-search/Cargo.toml" --offline
bin="$copy/spikes/q38b-search/target/debug/q38b-search"

"$bin" fixtures

echo "## The times: the field, and with its derivative, the foot as found and polished"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 100000 plain
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 100000 sens
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 100000 polished
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 1000000 plain
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 1000000 sens
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time 1000000 polished
