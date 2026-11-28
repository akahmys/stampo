# Q30's measurements, every figure REPORT.md quotes, run one after the other (TESTING.md
# T13, docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q30-distance/run.sh >> spikes/q30-distance/OUTPUT.txt 2>&1
#
# Q30 names the mode: 0 HEAD, φ as evaluated; 1 the distance to the zero set's mesh, signed
# by φ, within the band as past it, on every path that takes φ for a distance (an offset,
# an opening and a closing, a shell, thin walls); 2 φ where it lies within 0.646 voxels of
# that distance, the distance elsewhere. Each path's counts are its own, so that each mode
# is measured on each path apart (spike.md item 1).
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q30-distance/copy.patch")
mkdir -p "$copy/spikes/q30-distance"
cp -R spikes/q30-distance/Cargo.toml spikes/q30-distance/Cargo.lock spikes/q30-distance/src "$copy/spikes/q30-distance/"
(cd "$copy/spikes/q30-distance" && cargo build --quiet --release)

echo "## Nearest against parry3d-f64 on each fixture's mesh"
(cd "$copy/spikes/q30-distance" && ./target/release/q30-distance parry)

echo "## the bed under each mode"
(cd "$copy/spikes/q30-distance" && Q30=0 ./target/release/q30-distance)
(cd "$copy/spikes/q30-distance" && Q30=1 ./target/release/q30-distance)
(cd "$copy/spikes/q30-distance" && Q30=2 ./target/release/q30-distance)

echo "## M1's impeller at 1, evaluated, offset inwards by 0.5 and opened by 0.5, each mode three times"
for round in 1 2 3; do
  for mode in 0 1 2; do
    echo "## mode $mode round $round"
    python3 scripts/audit/timed.py --wait env Q30=$mode "$copy/spikes/q30-distance/target/release/m1" 1
  done
done
