# Q30f's measurements, every figure REPORT.md quotes (docs/templates/spike.md item 5).
# From the repository's root:
#
#     sh spikes/q30f-qef-distance/run.sh > spikes/q30f-qef-distance/OUTPUT.txt 2>&1
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q30f-qef-distance/copy.patch")
mkdir -p "$copy/spikes/q30f-qef-distance"
cp -R spikes/q30f-qef-distance/Cargo.toml spikes/q30f-qef-distance/Cargo.lock spikes/q30f-qef-distance/src "$copy/spikes/q30f-qef-distance/"
(cd "$copy/spikes/q30f-qef-distance" && cargo build --quiet --release)

echo "## Accuracy, sign mismatches, convergence and universality"
(cd "$copy/spikes/q30f-qef-distance" && ./target/release/q30f-qef-distance)
