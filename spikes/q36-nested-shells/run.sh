# Q36's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q36-nested-shells/run.sh >> spikes/q36-nested-shells/OUTPUT.txt 2>&1
#
# Three copies of the base commit, the one the patches were written against: as it is,
# with candidate A's patch (a shell's solid's φ from its grid), with candidate B's (a
# narrower search outside the solid).
set -eu

base=83b8d9b
repo=$(git rev-parse --show-toplevel)
echo "## run.sh $base $(date +%Y-%m-%d)"

work=$(mktemp -d "${TMPDIR:-/tmp}/q36-nested-shells.XXXXXX")
trap 'rm -rf "$work"' EXIT

for mode in base a b; do
    mkdir -p "$work/$mode"
    git archive "$base" | tar -x -C "$work/$mode"
    rm -rf "$work/$mode/spikes/q36-nested-shells"
    mkdir -p "$work/$mode/spikes/q36-nested-shells"
    cp -R "$repo/spikes/q36-nested-shells/Cargo.toml" "$repo/spikes/q36-nested-shells/Cargo.lock" \
        "$repo/spikes/q36-nested-shells/rust-toolchain.toml" "$repo/spikes/q36-nested-shells/src" \
        "$work/$mode/spikes/q36-nested-shells/"
done
(cd "$work/a" && patch -p1 < "$repo/spikes/q36-nested-shells/a.patch")
(cd "$work/b" && patch -p1 < "$repo/spikes/q36-nested-shells/b.patch")

cargo build --quiet --manifest-path "$work/base/spikes/q36-nested-shells/Cargo.toml" --offline
cargo build --quiet --manifest-path "$work/a/spikes/q36-nested-shells/Cargo.toml" --offline --features counts
cargo build --quiet --manifest-path "$work/b/spikes/q36-nested-shells/Cargo.toml" --offline
head="$work/base/spikes/q36-nested-shells/target/debug/q36-nested-shells"
a="$work/a/spikes/q36-nested-shells/target/debug/q36-nested-shells"
b="$work/b/spikes/q36-nested-shells/target/debug/q36-nested-shells"

echo "## The bits: each fixture at the base twice, then with A and with B"
"$head" dump nested "$work/base-nested"
"$head" dump nested "$work/again-nested"
"$a" dump nested "$work/a-nested"
"$b" dump nested "$work/b-nested"
"$head" compare "$work/base-nested" "$work/again-nested"
"$head" compare "$work/base-nested" "$work/a-nested"
"$head" compare "$work/base-nested" "$work/b-nested"
"$head" dump seam "$work/base-seam"
"$head" dump seam "$work/again-seam"
"$a" dump seam "$work/a-seam"
"$b" dump seam "$work/b-seam"
"$head" compare "$work/base-seam" "$work/again-seam"
"$head" compare "$work/base-seam" "$work/a-seam"
"$head" compare "$work/base-seam" "$work/b-seam"
"$head" dump blade "$work/base-blade"
"$head" dump blade "$work/again-blade"
"$a" dump blade "$work/a-blade"
"$b" dump blade "$work/b-blade"
"$head" compare "$work/base-blade" "$work/again-blade"
"$head" compare "$work/base-blade" "$work/a-blade"
"$head" compare "$work/base-blade" "$work/b-blade"
"$head" dump thin "$work/base-thin"
"$head" dump thin "$work/again-thin"
"$a" dump thin "$work/a-thin"
"$b" dump thin "$work/b-thin"
"$head" compare "$work/base-thin" "$work/again-thin"
"$head" compare "$work/base-thin" "$work/a-thin"
"$head" compare "$work/base-thin" "$work/b-thin"
"$head" dump sheet "$work/base-sheet"
"$head" dump sheet "$work/again-sheet"
"$a" dump sheet "$work/a-sheet"
"$b" dump sheet "$work/b-sheet"
"$head" compare "$work/base-sheet" "$work/again-sheet"
"$head" compare "$work/base-sheet" "$work/a-sheet"
"$head" compare "$work/base-sheet" "$work/b-sheet"

echo "## The times: a box of 100 hollowed 1 to 16 times, at the base, with A, with B"
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 4
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 8
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 16
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 4
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 8
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 16
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 4
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 8
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 16
echo "## The times with Hermite data, 1 and 8 levels"
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 1 h
python3 "$repo/scripts/audit/timed.py" --wait -- "$head" time 8 h
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 1 h
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" time 8 h
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 1 h
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" time 8 h
