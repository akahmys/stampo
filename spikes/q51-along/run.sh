# Q51's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q51-along/run.sh >> spikes/q51-along/OUTPUT.txt 2>&1
#
# Its base, the commit its patch was written against, is ed5e919: the copy is of it, so that
# a later change to the code it patches leaves it running as measured.
set -eu

repo=$(git rev-parse --show-toplevel)
base=ed5e919
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q51-along.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git -C "$repo" archive "$base" | tar -x -C "$copy"
spike="$copy/spikes/q51-along"
mkdir -p "$spike"
cp -R "$repo/spikes/q51-along/Cargo.toml" "$repo/spikes/q51-along/Cargo.lock" \
    "$repo/spikes/q51-along/rust-toolchain.toml" "$repo/spikes/q51-along/src" "$spike/"
(cd "$copy" && git init -q && git apply "$repo/spikes/q51-along/stampo.patch")

cargo build -q --manifest-path "$spike/Cargo.toml" --release --offline 2>/dev/null
bin="$spike/target/release/q51-along"
golden="$copy/crates/stampo/tests/golden"

echo "## cones, the distance known: the reference and the searches"
"$bin" known
echo "## the bounds against the paths"
"$bin" bounds 2
echo "## every kind, degree and spread of weights, against the reference"
"$bin" every 3 2
echo "## the points B halves the most pieces for"
"$bin" heaviest 3 2
echo "## B with a part taken out, given up past 100 000 pieces"
"$bin" parts 1 2
echo "## points past a blade's ends"
"$bin" ends
echo "## the map's inverse about a meridian that all but stands still, and B on it"
"$bin" smooth

echo "## whole solids, against 1024 samples a span"
"$bin" solids blade:plain,3d,1,1 blade:plain,map,1,1 sweep:plain,map,1,1 loft:plain,map,1,1 \
    blade:alike,3,10,1 blade:apart,3,10,1 blade:twisted,3,100,1 blade:closed,5,10,1 \
    blade:touching,3,10,1 blade:curved,3,10,1 blade:cornered,3,10,1 blade:past,3,10,1 \
    blade:hub,3,10,1 blade:alike,12,1,1 blade:alike,25,10,2 blade:straight,25,1,2 \
    blade:straight,25,10,2 blade:cornered,25,10,2 sweep:curved,3,10,1 sweep:cornered,8,10,1 \
    sweep:straight,25,10,1 loft:curved,25,10,1
echo "## the voxels and the normals B and the 1024 samples have unlike"
"$bin" apart blade:closed,5,10,1 blade:past,3,10,1 blade:cornered,3,10,1 blade:cornered,25,10,2 \
    sweep:cornered,8,10,1
echo "## M1's impeller, against 512 samples a span"
"$bin" solids "$golden/m1_radial_impeller.json"
echo "## B-reps by A and by B"
"$bin" breps blade:plain,3d,1,1 blade:plain,map,1,1 "$golden/m1_radial_impeller.json"

echo "## times"
timed="python3 $repo/scripts/audit/timed.py --wait --"
$timed "$bin" time coarse 5 blade:plain,3d,1,1
$timed "$bin" time coarse 5 blade:plain,map,1,1
$timed "$bin" time coarse 5 sweep:plain,map,1,1
$timed "$bin" time coarse 5 loft:plain,map,1,1
$timed "$bin" time coarse 5 blade:cornered,3,10,1
$timed "$bin" time coarse 3 blade:hub,3,10,1
$timed "$bin" time coarse 3 blade:straight,25,10,2
$timed "$bin" time coarse 3 blade:past,3,10,1
$timed "$bin" time coarse 3 "$golden/m1_radial_impeller.json"
$timed "$bin" time coarse 3 "$golden/m1_volute.json"
$timed "$bin" time coarse 3 "$golden/m3_bracket.json"
$timed "$bin" time coarse 3 "$golden/m4_housing.json"
$timed "$bin" many A 300 2000
$timed "$bin" many B 300 2000
$timed "$bin" many A 3000 2000
$timed "$bin" many B 3000 2000

cd "$copy"
echo "## the existing tests, by B"
Q51=1 cargo test -q --offline --workspace --no-fail-fast 2>&1 \
    | grep -E 'FAILED|panicked|^test result' | sed 's/; finished in.*//' | sort | uniq -c || true
