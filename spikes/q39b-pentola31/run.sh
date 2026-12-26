# Q39's second measurement, on pentola 3.1.0 as released: every figure REPORT.md quotes, its
# times and memory by `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the
# repository's root:
#
#     sh spikes/q39b-pentola31/run.sh >> spikes/q39b-pentola31/OUTPUT.txt 2>&1
#
# A copy of the base commit, the one the patch was written against, with `stampo.patch`,
# which switches its nearest points, Dual Contouring, offsets and shells to pentola's by
# `stampo::q39b::set` or the variable Q39B: 0 stampo's, 2 pentola's Dual Contouring alone,
# 7 all of pentola's.
set -eu

base=d4619e5
repo=$(git rev-parse --show-toplevel)
spike=$repo/spikes/q39b-pentola31
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q39b-pentola31.XXXXXX")
trap 'rm -rf "$copy"' EXIT
git archive "$base" | tar -x -C "$copy"
(cd "$copy" && patch -s -p1 < "$spike/stampo.patch")
mkdir -p "$copy/spikes/q39b-pentola31"
cp -R "$spike/Cargo.toml" "$spike/Cargo.lock" "$spike/rust-toolchain.toml" "$spike/src" \
    "$copy/spikes/q39b-pentola31/"
grep -A1 -E '^name = "(brodo|colino|pentola)"' "$spike/Cargo.lock"

(cd "$copy" && cargo build --quiet --release -p xtask)
xtask=$copy/target/release/xtask
cd "$copy/spikes/q39b-pentola31"
cargo build --quiet --release
q39b=$PWD/target/release/q39b-pentola31
golden=$copy/crates/stampo/tests/golden
parts="m1_radial_impeller:1 m1_volute:1 m3_bracket:0.5 m4_housing:0.5"

echo "## Offsets and shells against closed forms"
"$q39b" closed 1
"$q39b" closed 0.5
"$q39b" small

echo "## Offsets and shells of parts, and the search's other users"
for part in $parts; do
    "$q39b" part "$golden/${part%:*}.json" "${part#*:}"
done
"$q39b" users

echo "## The search against every triangle in turn, and a point at its cap"
"$q39b" brute "$golden/m4_housing.json" 0.5 23
"$q39b" brute "$golden/m1_radial_impeller.json" 1 7
"$q39b" brute "$golden/m3_bracket.json" 0.5 41
"$q39b" ties "$golden/m4_housing.json" 0.5
echo "pentola's search as it is, a point at its cap found:"
AT_CAP=1 "$q39b" ties "$golden/m4_housing.json" 0.5

echo "## The ways of pentola's API"
"$q39b" ways

echo "## A normal refused, and pentola's Solid's in its place"
"$q39b" normal
"$q39b" flipped

echo "## Dual Contouring and the area"
for part in $parts; do
    "$q39b" contour "$golden/${part%:*}.json" "${part#*:}"
done
echo "each facet set against the next one's triangles, which must differ:"
SHIFT=1 "$q39b" contour "$golden/m1_radial_impeller.json" 1

timed="python3 $repo/scripts/audit/timed.py --wait --"
echo "## The boundary's largest row hollowed, by the switch, then pentola's by stages"
for switch in 0 2 7; do
    $timed env "Q39B=$switch" "$xtask" boundary s3 10000
done
for stage in operand mesh search shell; do
    $timed "$q39b" row 10000 "$stage"
done

echo "## Whole routes through the graph"
for route in "out 60" "shell 60" "opening 60" "closing 60" "out 200" "quarter 200" "shell 200"; do
    for mode in stampo contour pentola; do
        # shellcheck disable=SC2086 # the operation and its size
        $timed "$q39b" route $route "$mode"
    done
done

echo "## Dual Contouring alone"
for part in m1_radial_impeller:1 m4_housing:0.5; do
    for what in area repaired; do
        for mode in stampo pentola; do
            $timed "$q39b" mesh "$what" "$mode" "$golden/${part%:*}.json" "${part#*:}" 10
        done
    done
done
echo "## run.sh done"
