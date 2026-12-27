# Q49's and Q48's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/r6-normals/run.sh >> spikes/r6-normals/OUTPUT.txt 2>&1
#
# Its base, the commit its patch was written against, is 6d246f8: the copy is of it, so that
# a later change to the code it patches leaves it running as measured.
set -eu

repo=$(git rev-parse --show-toplevel)
base=6d246f8
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/r6-normals.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git -C "$repo" archive "$base" | tar -x -C "$copy"
mkdir -p "$copy/spikes/r6-normals"
cp -R "$repo/spikes/r6-normals/Cargo.toml" "$repo/spikes/r6-normals/Cargo.lock" \
    "$repo/spikes/r6-normals/rust-toolchain.toml" "$repo/spikes/r6-normals/src" \
    "$copy/spikes/r6-normals/"
(cd "$copy" && git init -q && git apply "$repo/spikes/r6-normals/stampo.patch")

cargo build -q --manifest-path "$copy/spikes/r6-normals/Cargo.toml" --release --offline 2>/dev/null
bin="$copy/spikes/r6-normals/target/release/r6-normals"
golden="$copy/crates/stampo/tests/golden"

echo "## shapes, alone and combined"
"$bin" measure A,B,C 0.5 block rod scroll sweep loft blade-constant blade-linear blade-bent \
    blade-cone blade3-constant blade3-bent block-on rod-on scroll-on sweep-on loft-on \
    blade-linear-on blade3-bent-on
"$bin" measure A,B,C 0.5 cut:block cut:scroll cut:sweep cut:loft cut:blade-linear cut:blade3-bent \
    cutby:block cutby:scroll cutby:sweep cutby:loft cutby:blade-linear cutby:blade3-bent
"$bin" measure A,B,C 0.5 blend:block blend:scroll blend:sweep blend:loft blend:blade-linear \
    blend:blade3-bent chamfer:block chamfer:scroll chamfer:sweep chamfer:loft
"$bin" measure A,B,C 0.5 shell:block shell:scroll shell:sweep shell:loft shell:blade-linear \
    offset:block offset:scroll offset:sweep offset:loft offset:blade3-bent \
    inset:block inset:scroll inset:sweep inset:loft
"$bin" measure A,B,C 0.5 cutoffset:block cutoffset:scroll cutoffset:loft shelloffset:block \
    shelloffset:scroll shelloffset:loft cutshell:block cutshell:scroll cutshell:sweep \
    cutshell:loft blendcut:block blendcut:scroll blendcut:sweep blendcut:loft
"$bin" measure A,B,C 0.5 placed:scroll placed:loft placed:blade3-bent mirrored:scroll \
    mirrored:loft mirrored:blade3-bent row:scroll row:loft row:blade3-bent tilted:block \
    tilted:scroll tilted:loft tilted:blade3-bent
"$bin" measure A,B 0.5 opening:block opening:scroll opening:loft closing:block closing:scroll \
    closing:loft
"$bin" measure A,B 0.3 scroll loft blade3-bent shell:block shell:loft offset:loft blend:scroll

echo "## sheets"
"$bin" measure A,B,C,B-r 0.5 gyroid=4/0.2 gyroid=4/0.6 gyroid=4/0.95 gyroid=10.37/0.2 \
    gyroid=10.37/0.6 gyroid=10.37/0.95 gyroid=20/0.2 gyroid=20/0.6 gyroid=20/0.95
"$bin" measure A,B,C,B-r 0.5 schwarz=4/0.2 schwarz=4/0.6 schwarz=4/0.95 schwarz=10.37/0.2 \
    schwarz=10.37/0.6 schwarz=10.37/0.95 schwarz=20/0.2 schwarz=20/0.6 schwarz=20/0.95
"$bin" measure A,B,C,B-r 0.5 diamond=4/0.2 diamond=4/0.6 diamond=4/0.95 diamond=10.37/0.2 \
    diamond=10.37/0.6 diamond=10.37/0.95 diamond=20/0.2 diamond=20/0.6 diamond=20/0.95
"$bin" measure A,B,C,B-r 0.5 cutby:gyroid=10.37/0.2 cutby:gyroid=4/0.95 cutby:diamond=7.3/0.9 \
    cut:schwarz=10.37/0.2

echo "## each part removed alone, and the breaks"
"$bin" measure A,B,B-e,B-m,B-f,B-o,B-r,B-n,B-g 0.5 block scroll sweep loft blade-linear \
    blade3-bent cutby:block cutby:loft shell:block shell:scroll offset:scroll offset:loft \
    blend:scroll blend:loft inset:sweep cutshell:block shelloffset:block
"$bin" measure A,A-1,A-2,B,B-1,B-2,B-3 0.5 blade-constant blade-linear blade-bent blade-cone \
    blade3-bent shell:block shell:scroll

echo "## shapes no constant was chosen on"
"$bin" measure A,B,C 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8

echo "## the constants by a factor (R6_TUNE): rounding on a face, the foot's sine, the turns, their angle, the moves"
echo "R6_TUNE=1: the shapes they were chosen on, then the others"
R6_TUNE=1 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=10: the shapes they were chosen on, then the others"
R6_TUNE=10 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=10 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=0.1: the shapes they were chosen on, then the others"
R6_TUNE=0.1 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=0.1 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,10: the shapes they were chosen on, then the others"
R6_TUNE=1,10 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,10 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,0.1: the shapes they were chosen on, then the others"
R6_TUNE=1,0.1 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,0.1 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,1,10: the shapes they were chosen on, then the others"
R6_TUNE=1,1,10 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,1,10 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,1,0.1: the shapes they were chosen on, then the others"
R6_TUNE=1,1,0.1 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,1,0.1 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,1,1,10: the shapes they were chosen on, then the others"
R6_TUNE=1,1,1,10 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,1,1,10 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,1,1,0.1: the shapes they were chosen on, then the others"
R6_TUNE=1,1,1,0.1 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,1,1,0.1 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,1,1,1,3: the shapes they were chosen on, then the others"
R6_TUNE=1,1,1,1,3 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,1,1,1,3 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL
echo "R6_TUNE=1,1,1,1,0.33: the shapes they were chosen on, then the others"
R6_TUNE=1,1,1,1,0.33 "$bin" measure B 0.5 shell:block shell:scroll offset:scroll offset:sweep \
    offset:loft inset:loft blend:scroll gyroid=4/0.95 diamond=4/0.95 schwarz=10.37/0.6 | grep TOTAL
R6_TUNE=1,1,1,1,0.33 "$bin" measure B 0.4 offset:blade-bent shell:blade-cone \
    inset:blade3-constant offset:rod shelloffset:sweep shell:gyroid=13/0.4 gyroid=7.7/0.99 \
    diamond=6.1/0.9 schwarz=13/0.97 cutby:schwarz=5.3/0.8 | grep TOTAL

echo "## parts"
"$bin" parts B,B-s,C 1.0 "$golden/m1_radial_impeller.json"
"$bin" parts A,B,B-s,C 2.0 "$golden/m1_volute.json" "$golden/m4_housing.json"
"$bin" parts A,B,B-s,C 1.0 "$golden/m3_bracket.json" "$golden/m4_housing.json"
"$bin" parts A,B,C 0.5 "$golden/m4_housing.json"

echo "## whole-number profiles: the 200 of spikes/r3-profile, 200 others, 200 at another voxel"
"$bin" lattice A,B,B-n,B-r,C 7 0.5
"$bin" lattice A,B,B-n,B-r,C 11 0.5
"$bin" lattice A,B 23 1.0

echo "## times"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B,B-g,B-f,C 0.5 5 block scroll \
    sweep loft blade-linear blade3-bent
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B,B-g,B-f,C 0.5 5 shell:block \
    shell:scroll shell:loft offset:block offset:scroll offset:sweep offset:loft inset:loft \
    blend:block blend:scroll
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B,B-g,B-f,C 0.5 5 gyroid=4/0.95 \
    gyroid=10.37/0.6 diamond=7.3/0.9 schwarz=20/0.2
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B,C 1.0 3 \
    "$golden/m1_radial_impeller.json" "$golden/m1_volute.json" "$golden/m3_bracket.json" \
    "$golden/m4_housing.json"

cd "$copy"
echo "## times, no search stopped for going to and fro"
R6_TUNE=1,1,10 python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B 0.5 5 shell:scroll \
    offset:scroll offset:sweep offset:loft

echo "## times, the feet as today, which the rule falls back to"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B-o 0.5 5 blade-linear blade3-bent \
    shell:block shell:scroll shell:loft offset:block offset:scroll offset:sweep offset:loft \
    inset:loft blend:scroll gyroid=4/0.95
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" times A,A,B-o 1.0 3 \
    "$golden/m1_radial_impeller.json" "$golden/m4_housing.json"

cd "$copy"
echo "## the B-rep's sign: the cosine of a side's normal to the field's, at its middle"
R6_SAY=1 cargo test -q --offline -p stampo-brep -- --nocapture 2>/dev/null | grep FLIP | sort | uniq -c

echo "## the existing tests, by B"
R6=$("$bin" mode B) cargo test -q --offline --workspace --no-fail-fast 2>&1 \
    | grep -E 'FAILED|panicked|^\[|^test result' | sort | uniq -c || true

# The input boundary's probe (`scripts/audit/boundary.py`), its cases each run to its end.
cargo build -q --offline -p xtask 2>/dev/null
echo "## the probe, today"
python3 scripts/audit/boundary.py || true
echo "## the probe, B"
R6=$("$bin" mode B) python3 scripts/audit/boundary.py || true
