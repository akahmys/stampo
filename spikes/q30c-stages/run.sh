# Q30c's measurements, every figure REPORT.md quotes, run one after the other (TESTING.md
# T13, docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q30c-stages/run.sh >> spikes/q30c-stages/OUTPUT.txt 2>&1
#
# The stages by which φ is shown to be the distance at every leaf voxel's centre within the
# band (`stampino::q30c`), then M1's and M3's evaluation timed alone and with the stages.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q30c-stages/copy.patch")
mkdir -p "$copy/spikes/q30c-stages"
cp -R spikes/q30c-stages/Cargo.toml spikes/q30c-stages/Cargo.lock spikes/q30c-stages/src "$copy/spikes/q30c-stages/"
(cd "$copy/spikes/q30c-stages" && cargo build --quiet --release)

echo "## the stages"
(cd "$copy/spikes/q30c-stages" && ./target/release/q30c-stages)

echo "## evaluation alone and with the stages, each three times"
for round in 1 2 3; do
  for which in m1 m3; do
    for what in evaluate stages; do
      echo "## $which $what round $round"
      python3 scripts/audit/timed.py --wait "$copy/spikes/q30c-stages/target/release/q30c-stages" time $which $what
    done
  done
done
