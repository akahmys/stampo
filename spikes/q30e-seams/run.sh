# Q30e's measurements, every figure REPORT.md quotes (docs/templates/spike.md item 5); it
# quotes no time. From the repository's root:
#
#     sh spikes/q30e-seams/run.sh >> spikes/q30e-seams/OUTPUT.txt 2>&1
#
# At every point inside a union near its seams, the distance to its boundary by the terms'
# own points, their meeting curves and vertices, against exact references made apart.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q30e-seams/copy.patch")
mkdir -p "$copy/spikes/q30e-seams"
cp -R spikes/q30e-seams/Cargo.toml spikes/q30e-seams/Cargo.lock spikes/q30e-seams/src "$copy/spikes/q30e-seams/"
(cd "$copy/spikes/q30e-seams" && cargo build --quiet --release)
(cd "$copy/spikes/q30e-seams" && ./target/release/q30e-seams)
