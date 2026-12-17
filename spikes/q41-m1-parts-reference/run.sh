# Q41's measurements, every figure REPORT.md quotes, its times among them
# (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q41-m1-parts-reference/run.sh >> spikes/q41-m1-parts-reference/OUTPUT.txt 2>&1
#
# M1's casing and impeller: the reference by arris over the B-rep, its error by d and by a
# second setting of the fitted faces, twice their points, and the SDF's figures against it
# by the voxel. Its base is f702bc2, the commit the patch below was written against; the
# dev profile, the tests' own.
set -eu

base=f702bc2
echo "## run.sh $(git rev-parse --short "$base") $(date +%Y-%m-%d)"

as_is=$(mktemp -d)
git archive "$base" | tar -x -C "$as_is"
mkdir -p "$as_is/spikes/q41-m1-parts-reference"
cp -R spikes/q41-m1-parts-reference/Cargo.toml spikes/q41-m1-parts-reference/Cargo.lock spikes/q41-m1-parts-reference/src "$as_is/spikes/q41-m1-parts-reference/"
(cd "$as_is/spikes/q41-m1-parts-reference" && cargo build --quiet)

finer=$(mktemp -d)
git archive "$base" | tar -x -C "$finer"
mkdir -p "$finer/spikes/q41-m1-parts-reference"
cp -R spikes/q41-m1-parts-reference/Cargo.toml spikes/q41-m1-parts-reference/Cargo.lock spikes/q41-m1-parts-reference/src "$finer/spikes/q41-m1-parts-reference/"
# The second setting: a blade's sides through 57 × 65 points for 29 × 33, a scroll's
# through 33 across a span for 17 and a step of π/128 along its turn for π/64.
sed -i '' 's/^const ACROSS: usize = 29;$/const ACROSS: usize = 57;/; s/^const ALONG: usize = 33;$/const ALONG: usize = 65;/' "$finer/crates/stampo-brep/src/blade.rs"
sed -i '' 's/^pub(crate) const ACROSS: usize = 17;$/pub(crate) const ACROSS: usize = 33;/; s|^const STEP: f64 = PI / 64.0;$|const STEP: f64 = PI / 128.0;|' "$finer/crates/stampo-brep/src/scroll.rs"
grep -n '^const ACROSS\|^const ALONG' "$finer/crates/stampo-brep/src/blade.rs"
grep -n '^pub(crate) const ACROSS\|^const STEP' "$finer/crates/stampo-brep/src/scroll.rs"
(cd "$finer/spikes/q41-m1-parts-reference" && cargo build --quiet)

python3 scripts/audit/timed.py --wait "$as_is/spikes/q41-m1-parts-reference/target/debug/q41-m1-parts-reference" "as is" volute 2.45,2,1.25,1
python3 scripts/audit/timed.py --wait "$finer/spikes/q41-m1-parts-reference/target/debug/q41-m1-parts-reference" "twice the points" volute 1 --no-sdf
python3 scripts/audit/timed.py --wait "$as_is/spikes/q41-m1-parts-reference/target/debug/q41-m1-parts-reference" "as is" radial_impeller 1.6,1,0.8,0.5
python3 scripts/audit/timed.py --wait "$finer/spikes/q41-m1-parts-reference/target/debug/q41-m1-parts-reference" "twice the points" radial_impeller 1 --no-sdf
