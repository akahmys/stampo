# Q29a's measurements, every figure REPORT.md quotes, on one copy of HEAD. It quotes no
# time. From the repository's root:
#
#     sh spikes/q29a-tie-bed/run.sh >> spikes/q29a-tie-bed/OUTPUT.txt 2>&1
set -eu

echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
mkdir -p "$copy/spikes/q29a-tie-bed"
cp -R spikes/q29a-tie-bed/Cargo.toml spikes/q29a-tie-bed/Cargo.lock spikes/q29a-tie-bed/src "$copy/spikes/q29a-tie-bed/"
(cd "$copy/spikes/q29a-tie-bed" && cargo build --quiet --release)

echo "## every fixture at each voxel and placement, then the B-reps, then totals"
(cd "$copy/spikes/q29a-tie-bed" && ./target/release/q29a-tie-bed)

rm -rf "$copy"
