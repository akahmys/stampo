# Q44's measurements, every figure REPORT.md quotes, its times among them
# (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q44-m1-slope-visibility/run.sh >> spikes/q44-m1-slope-visibility/OUTPUT.txt 2>&1
#
# Q14's spool, the reference set against Q14's closed form; then M1's casing, judged, and
# its impeller, reported, at h 1, each on the lattice and off it. Its base is ce285f0, the
# product unpatched; the product in the dev profile, the tests' own.
set -eu

base=ce285f0
echo "## run.sh $(git rev-parse --short "$base") $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive "$base" | tar -x -C "$copy"
mkdir -p "$copy/spikes/q44-m1-slope-visibility"
cp -R spikes/q44-m1-slope-visibility/Cargo.toml spikes/q44-m1-slope-visibility/Cargo.lock spikes/q44-m1-slope-visibility/src "$copy/spikes/q44-m1-slope-visibility/"
(cd "$copy/spikes/q44-m1-slope-visibility" && cargo build --quiet)

python3 scripts/audit/timed.py --wait "$copy/spikes/q44-m1-slope-visibility/target/debug/q44-m1-slope-visibility" spool
python3 scripts/audit/timed.py --wait "$copy/spikes/q44-m1-slope-visibility/target/debug/q44-m1-slope-visibility" volute 1
python3 scripts/audit/timed.py --wait "$copy/spikes/q44-m1-slope-visibility/target/debug/q44-m1-slope-visibility" radial_impeller 1
