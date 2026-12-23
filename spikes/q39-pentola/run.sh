# Q39's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q39-pentola/run.sh >> spikes/q39-pentola/OUTPUT.txt 2>&1
#
# Two copies of the base commit, the one the patch was written against: `base` as it is, on
# brodo 1.4.0, and `stampo` with `stampo.patch`, which ports it to brodo 3.0.0 and switches
# its grid operations to pentola's by `stampo::q39::set` or the variable Q39; beside it brodo
# v3.0.0 with `brodo.patch`, which opens pentola's search, bounds it by a cap, and carries
# Dual Contouring's groups. brodo's repository is `../brodo`, or $BRODO.
set -eu

base=0a46f6c
repo=$(git rev-parse --show-toplevel)
brodo=${BRODO:-$repo/../brodo}
spike=$repo/spikes/q39-pentola
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q39-pentola.XXXXXX")
trap 'rm -rf "$copy"' EXIT
mkdir "$copy/base" "$copy/stampo" "$copy/brodo"
git archive "$base" | tar -x -C "$copy/base"
git archive "$base" | tar -x -C "$copy/stampo"
git -C "$brodo" archive v3.0.0 | tar -x -C "$copy/brodo"
echo "brodo v3.0.0 is $(git -C "$brodo" rev-parse --short 'v3.0.0^{}')"
(cd "$copy/stampo" && patch -s -p1 < "$spike/stampo.patch")
(cd "$copy/brodo" && patch -s -p1 < "$spike/brodo.patch")
mkdir -p "$copy/stampo/spikes/q39-pentola"
cp -R "$spike/Cargo.toml" "$spike/Cargo.lock" "$spike/rust-toolchain.toml" "$spike/src" \
    "$copy/stampo/spikes/q39-pentola/"

for part in stampo brodo; do
    echo "## $part.patch: files, lines added, lines removed"
    grep -c '^+++ ' "$spike/$part.patch"
    grep -c '^+[^+]' "$spike/$part.patch"
    grep -c '^-[^-]' "$spike/$part.patch"
done

echo "## The patched colino's and pentola's unit tests"
(cd "$copy/brodo" && cargo test --quiet -p colino -p pentola --lib 2>&1 | grep '^test result')

# stampo's whole suite under a switch: how many pass, and which fail and why. One after the
# other: two at once write the same files in the tests' scratch directory.
suite() {
    (cd "$copy/stampo" && Q39=$1 cargo test --workspace --no-fail-fast > "$copy/suite-$1.txt" 2>&1) || true
}
told() {
    echo "## stampo's suite, $2 (Q39=$1)"
    awk '/^test result:/ {p += $4; f += $6; i += $8}
        END {print p " passed, " f " failed, " i " ignored"}' "$copy/suite-$1.txt"
    grep -E '^test .*FAILED$' "$copy/suite-$1.txt" | sort
    echo "of the failures, for no sources kept: $(grep -c -E '^Error: SourcesApart|: no sources$' "$copy/suite-$1.txt")"
}
(cd "$copy/stampo" && cargo test --quiet --workspace --no-run)
suite 0
suite 3
suite 44
suite 28
told 0 "its own operations on brodo 3.0.0"
told 3 "Booleans and voids by pentola"
told 44 "offsets, shells and every nearest point by pentola, the mesh unrepaired"
told 28 "the same, the mesh repaired as pentola 3.0.0 makes it"
rm -rf "$copy/stampo/target/debug" "$copy/brodo/target"

cd "$copy/stampo/spikes/q39-pentola"
cargo build --quiet --release
q39=$PWD/target/release/q39-pentola
golden=$copy/stampo/crates/stampo/tests/golden

echo "## stampo's own code on brodo 1.4.0 against the same on 3.0.0, bit for bit"
(cd "$copy/base" && cargo build --quiet --release -p xtask)
(cd "$copy/stampo" && cargo build --quiet --release -p xtask)
old=$copy/base/target/release/xtask
new=$copy/stampo/target/release/xtask
for made in "b1 2 1" "b2 4 1" "s1 9 1" "s3 6 0.25" "c1 2 1" "c2 4 1" "w1 20 0.25" "l1 8 0.25" "g4 20 1"; do
    # shellcheck disable=SC2086 # the case, its size and its voxel
    set -- $made
    "$old" bits graph "$1" "$2" "$copy/$1.json" > "$copy/graph.txt"
    "$old" bits write "$copy/$1.json" "$3" "$copy/old.txt" > "$copy/written.txt"
    "$new" bits write "$copy/$1.json" "$3" "$copy/new.txt" > "$copy/written.txt"
    echo "$1 $2 at $3: $("$new" bits compare "$copy/old.txt" "$copy/new.txt")"
done
for made in "m1_radial_impeller 1" "m1_volute 1" "m3_bracket 0.5" "m4_housing 0.5"; do
    # shellcheck disable=SC2086 # the part and its voxel
    set -- $made
    "$old" bits write "$golden/$1.json" "$2" h "$copy/old.txt" > "$copy/written.txt"
    "$new" bits write "$golden/$1.json" "$2" h "$copy/new.txt" > "$copy/written.txt"
    echo "$1 at $2, Hermite data too: $("$new" bits compare "$copy/old.txt" "$copy/new.txt")"
done

echo "## Booleans, blends, chamfers and voids"
"$q39" bits
"$q39" parts "$golden/m1_radial_impeller.json" 1 "$golden/m1_volute.json" 1 \
    "$golden/m3_bracket.json" 0.5 "$golden/m4_housing.json" 0.5 "$golden/m6_filled.json" 0.5

echo "## Mass properties"
"$q39" mass
"$q39" m1mass "$golden/m1_radial_impeller.json" 1
"$q39" m1mass "$golden/m1_radial_impeller.json" 0.5

echo "## Offsets, shells, openings and closings"
"$q39" offset
"$q39" opening
"$q39" sign

echo "## Dual Contouring's groups"
"$q39" groups "$golden/m3_bracket.json" 0.5
"$q39" groups "$golden/m1_radial_impeller.json" 1
"$q39" groups "$golden/m4_housing.json" 0.5

timed="python3 $repo/scripts/audit/timed.py --wait --"
echo "## The growth inwards by a quarter of a box, from 20 voxels to 200"
$timed "$q39" grown 20 grown
$timed "$q39" grown 200 grown
$timed "$q39" grown 20 stampo
$timed "$q39" grown 200 stampo
$timed "$q39" grown 20 pentola
$timed "$q39" grown 200 pentola

echo "## The times of each operation"
$timed "$q39" time union stampo 60
$timed "$q39" time union csg 60
$timed "$q39" time union held 60
$timed "$q39" time difference stampo 60
$timed "$q39" time difference csg 60
$timed "$q39" time difference held 60
$timed "$q39" time intersection stampo 60
$timed "$q39" time intersection csg 60
$timed "$q39" time intersection held 60
$timed "$q39" time union-round stampo 60
$timed "$q39" time union-round csg 60
$timed "$q39" time union-round held 60
$timed "$q39" time voids stampo 20
$timed "$q39" time voids csg 20
$timed "$q39" time voids held 20
$timed "$q39" time offset-out stampo 3
$timed "$q39" time offset-out pentola 3
$timed "$q39" time offset-in stampo 3
$timed "$q39" time offset-in pentola 3
$timed "$q39" time shell stampo 3
$timed "$q39" time shell pentola 3
$timed "$q39" time mass stampo 10
$timed "$q39" time mass held 10
$timed "$q39" time mass copied 10
$timed "$q39" time mass unrepaired 10
$timed "$q39" time mass repaired 10
