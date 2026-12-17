# Q42's measurements, every figure REPORT.md quotes, its times among them
# (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q42-m1-thickness-design/run.sh >> spikes/q42-m1-thickness-design/OUTPUT.txt 2>&1
#
# M1's casing and impeller: the design's thickness by closed form and by the zero set, and
# the thickness field against it by the voxel, each voxel a run of its own so that its CPU
# is its own. Its base is 429be47, the field Q43b's D′ made (ADR-0025); the first run's,
# ef3e5f9, the field before it. The dev profile, the tests' own.
set -eu

base=429be47
echo "## run.sh $(git rev-parse --short "$base") $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive "$base" | tar -x -C "$copy"
mkdir -p "$copy/spikes/q42-m1-thickness-design"
cp -R spikes/q42-m1-thickness-design/Cargo.toml spikes/q42-m1-thickness-design/Cargo.lock spikes/q42-m1-thickness-design/src "$copy/spikes/q42-m1-thickness-design/"
(cd "$copy/spikes/q42-m1-thickness-design" && cargo build --quiet)
bin="$copy/spikes/q42-m1-thickness-design/target/debug/q42-m1-thickness-design"

for h in 1 0.5 0.25; do
    python3 scripts/audit/timed.py --wait "$bin" volute "$h"
done
for h in 1 0.5; do
    python3 scripts/audit/timed.py --wait "$bin" radial_impeller "$h"
done
