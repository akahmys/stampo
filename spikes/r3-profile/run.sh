# Q47's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/r3-profile/run.sh >> spikes/r3-profile/OUTPUT.txt 2>&1
#
# Its base, the commit its patch was written against, is cda42d3: the copy is of it, so that
# a later change to the code it patches leaves it running as measured.
set -eu

repo=$(git rev-parse --show-toplevel)
base=cda42d3
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/r3-profile.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git -C "$repo" archive "$base" | tar -x -C "$copy"
mkdir -p "$copy/spikes/r3-profile"
cp -R "$repo/spikes/r3-profile/Cargo.toml" "$repo/spikes/r3-profile/Cargo.lock" \
    "$repo/spikes/r3-profile/rust-toolchain.toml" "$repo/spikes/r3-profile/src" \
    "$copy/spikes/r3-profile/"
(cd "$copy" && git init -q && git apply "$repo/spikes/r3-profile/stampo.patch")

cargo build -q --manifest-path "$copy/spikes/r3-profile/Cargo.toml" --release --offline 2>/dev/null
bin="$copy/spikes/r3-profile/target/release/r3-profile"
golden="$copy/crates/stampo/tests/golden"

echo "## bits"
"$bin" bits extruded
"$bin" bits turned
"$bin" bits scroll
"$bin" bits swept
"$bin" bits loft
"$bin" bits cut
"$bin" bits hollowed
"$bin" bits pattern
"$bin" parts "$golden/m1_radial_impeller.json:2.0" "$golden/m1_radial_impeller.json:1.0" \
    "$golden/m1_volute.json:2.0" "$golden/m3_bracket.json:1.0" "$golden/m4_housing.json:2.0"
"$bin" lattice

echo "## accuracy"
"$bin" exact
"$bin" points
"$bin" corners
"$bin" pole
"$bin" knots

echo "## axis"
R3_AXIS=1 "$bin" axis

echo "## times"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" crossing
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" cost point
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" cost curve
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" cost solid 4
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" cost solid 64
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" cost solid 1024
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" cost solid 99990

# The input boundary's probe (`scripts/audit/boundary.py`), its 41 cases each run to its end,
# as today (R3=0) and by B, C, D and D by type (section.rs).
cd "$copy"
cargo build -q --offline -p xtask 2>/dev/null

echo "## the probe, today"
R3=0 python3 scripts/audit/boundary.py || true
echo "## the probe, B"
R3=1 python3 scripts/audit/boundary.py || true
echo "## the probe, C"
R3=2 python3 scripts/audit/boundary.py || true
echo "## the probe, D"
R3=5 python3 scripts/audit/boundary.py || true
echo "## the probe, D by type"
R3=6 python3 scripts/audit/boundary.py || true
