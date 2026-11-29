# Q22's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q22-mass/run.sh >> spikes/q22-mass/OUTPUT.txt 2>&1
#
# Volume, area, centroid and inertia by a mesh, voxels' occupancy, occupancy weighted by φ
# and a smoothed delta, against closed forms; then M1's impeller's regions and leaves by
# voxel. HEAD's crates as they are.
set -eu

echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
mkdir -p "$copy/spikes/q22-mass"
cp -R spikes/q22-mass/Cargo.toml spikes/q22-mass/Cargo.lock spikes/q22-mass/src "$copy/spikes/q22-mass/"
(cd "$copy/spikes/q22-mass" && cargo build --quiet --release)
(cd "$copy/spikes/q22-mass" && ./target/release/q22-mass)
for h in 2 1 0.5 0.25 0.125; do
    (cd "$copy/spikes/q22-mass" && ./target/release/q22-mass m1 regions "$h")
done
python3 scripts/audit/timed.py --wait "$copy/spikes/q22-mass/target/release/q22-mass" m1 evaluate 1
python3 scripts/audit/timed.py --wait "$copy/spikes/q22-mass/target/release/q22-mass" m1 evaluate 0.5
python3 scripts/audit/timed.py --wait "$copy/spikes/q22-mass/target/release/q22-mass" m1 evaluate 0.25
python3 scripts/audit/timed.py --wait "$copy/spikes/q22-mass/target/release/q22-mass" m1 evaluate 0.125
# The counts above, written out, grown to M1's voxel at the blade's thinnest 0.6 mm over 8.
(cd "$copy/spikes/q22-mass" && ./target/release/q22-mass grow regions 0.075 2 912 1 5112 0.5 22752 0.25 165176 0.125 1037940)
(cd "$copy/spikes/q22-mass" && ./target/release/q22-mass grow leaves 0.075 1 345 0.5 1701 0.25 7007 0.125 35136)
