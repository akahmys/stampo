# Q30d's measurements, every figure REPORT.md quotes (docs/templates/spike.md item 5); it
# quotes no time. From the repository's root:
#
#     sh spikes/q30d-processing/run.sh >> spikes/q30d-processing/OUTPUT.txt 2>&1
#
# What φ leaves unshown inside and outside the boundary, in each consumer's range, and a
# thickening dilated by its thickness against the plate's mesh.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q30d-processing/copy.patch")
mkdir -p "$copy/spikes/q30d-processing"
cp -R spikes/q30d-processing/Cargo.toml spikes/q30d-processing/Cargo.lock spikes/q30d-processing/src "$copy/spikes/q30d-processing/"
(cd "$copy/spikes/q30d-processing" && cargo build --quiet --release)
(cd "$copy/spikes/q30d-processing" && ./target/release/q30d-processing)
