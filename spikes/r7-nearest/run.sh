# Q50's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/r7-nearest/run.sh >> spikes/r7-nearest/OUTPUT.txt 2>&1
#
# Its base, the commit its patch was written against, is 61a900e: the copy is of it, so that
# a later change to the code it patches leaves it running as measured.
set -eu

repo=$(git rev-parse --show-toplevel)
base=61a900e
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/r7-nearest.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git -C "$repo" archive "$base" | tar -x -C "$copy"
spike="$copy/spikes/r7-nearest"
mkdir -p "$spike"
cp -R "$repo/spikes/r7-nearest/Cargo.toml" "$repo/spikes/r7-nearest/Cargo.lock" \
    "$repo/spikes/r7-nearest/rust-toolchain.toml" "$repo/spikes/r7-nearest/src" "$spike/"
(cd "$copy" && git init -q && git apply "$repo/spikes/r7-nearest/stampo.patch")

cargo build -q --manifest-path "$spike/Cargo.toml" --release --offline 2>/dev/null
bin="$spike/target/release/r7-nearest"
golden="$copy/crates/stampo/tests/golden"
export bin copy

echo "## circles, the distance known: the reference halved 48 times and 80, and the modes"
"$bin" circles > "$copy/circles.txt"
"$bin" reference 48 < "$copy/circles.txt"
"$bin" reference 80 < "$copy/circles.txt" | tail -1

echo "## every degree and spread of weights, against the exact distance"
for d in 1 2 3 5 12 25; do for w in 1 10 100 1000; do echo "$d $w"; done; done \
    | xargs -P 8 -L 1 sh -c '"$bin" dump $0 $1 3 3 1 > "$copy/d$0-$1.txt" 2> "$copy/e$0-$1.txt"'
cat "$copy"/e*-*.txt | sort -V
for d in 1 2 3 5 12 25; do for w in 1 10 100 1000; do cat "$copy/d$d-$w.txt"; done; done \
    > "$copy/all.txt"
"$bin" reference 48 < "$copy/all.txt"
echo "the same, the reference halved 64 times"
"$bin" reference 64 < "$copy/all.txt" | tail -1

echo "## plain cubics, many more"
for s in 11 12 13 14 15 16 17 18; do echo "$s"; done \
    | xargs -P 8 -L 1 sh -c '"$bin" dump 3 1 12 4 ${0}000 > "$copy/c$0.txt" 2> /dev/null'
cat "$copy"/c1?.txt | "$bin" reference 48

echo "## B with a part taken out: 1 whole, 3 no flat stop, 7 no rounding, 8 neither, 4 no box"
for m in 1 3 7 8 4; do
    echo "R7_ONLY=$m"
    for a in "circles" "dump 3 1000 1 2 5" "dump 12 10 1 2 5" "dump 25 1 1 2 5" \
        "dump 25 1000 1 2 5"; do
        # shellcheck disable=SC2086 # The words of one command.
        R7_ONLY=$m "$bin" $a
    done > "$copy/only.txt"
    "$bin" reference 48 B < "$copy/only.txt" | tail -1
done

echo "## closed profiles extruded, 20 of a kind: their voxels against the exact distance"
for a in "3 1" "3 100" "12 1" "25 1" "25 10"; do
    # shellcheck disable=SC2086 # Two words.
    "$bin" grid $a
done | "$bin" reference 48

echo "## whole solids, by each search"
"$bin" solids extrude:ring,3,1,1 extrude:circle extrude:ring,12,1,3 extrude:ring,25,10,2
"$bin" solids revolve:ring,3,1,1 revolve:ring,25,10,2 pole:open,3,1,4 pole:open,12,10,5
"$bin" solids scroll:ring,3,1,1 scroll:circle scroll:ring,25,10,2
"$bin" solids sweep:ring,3,1,1 sweep:circle sweep:ring,25,10,2
"$bin" solids loft:ring,3,1,1 loft:circle loft:ring,25,10,2
"$bin" solids blade:3d blade:map "$golden/m1_radial_impeller.json" "$golden/m1_volute.json" \
    "$golden/m3_bracket.json" "$golden/m4_housing.json"

echo "## the searches along a path on a map and a ruled surface"
"$bin" along blade:3d blade:map sweep:ring,3,1,1 loft:circle "$golden/m1_radial_impeller.json"
for on in 3d map; do for d in 3,1 3,100 12,1 12,10 25,1 25,10; do echo "$on,$d"; done; done \
    | xargs -P 6 -L 1 sh -c '"$bin" along blade:$0,1 blade:$0,2 > "$copy/along-$0.txt" 2>&1 || true'
cat "$copy"/along-*.txt | sort -V

echo "## lengths scaled by powers of two: the SDF and its Hermite data, today"
"$bin" scale sdf block ring scroll sweep loft blade blade3 gyroid offset-loft shell-scroll \
    opening-ring blend-loft
echo "## the same, a foot judged on its face by the point's distance from the origin and the gradient's length"
R7_UNIT=0 "$bin" scale sdf gyroid offset-loft shell-scroll opening-ring blend-loft
echo "## the same, the B-reps"
"$bin" scale brep block ring scroll sweep loft blade

echo "## times"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" search
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times 3 0.25 extrude:ring,3,1,1 \
    extrude:circle extrude:ring,25,10,2 pole:open,3,1,4 scroll:ring,3,1,1 scroll:circle \
    sweep:ring,3,1,1 sweep:circle loft:ring,3,1,1 loft:circle loft:ring,25,10,2 blade:3d blade:map
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times 3 1.0 \
    "$golden/m1_radial_impeller.json" "$golden/m1_volute.json" "$golden/m3_bracket.json" \
    "$golden/m4_housing.json"

cd "$copy"
echo "## the existing tests, by B"
R7=1 cargo test -q --offline --workspace --no-fail-fast 2>&1 \
    | grep -E 'FAILED|panicked|^test result' | sort | uniq -c || true

# The input boundary's probe (`scripts/audit/boundary.py`), its cases each run to its end.
cargo build -q --offline -p xtask 2>/dev/null
echo "## the probe, today"
python3 scripts/audit/boundary.py || true
echo "## the probe, B"
R7=1 python3 scripts/audit/boundary.py || true
