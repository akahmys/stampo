# Q43's measurements, every figure REPORT.md quotes, its times among them
# (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q43-thickness-cover/run.sh >> spikes/q43-thickness-cover/OUTPUT.txt 2>&1
#
# The fixtures and M1's parts, each candidate from one depth grid, each fixture a run of
# its own so that its CPU is its own. Its base is 8bf3f4d, which copy.patch was written
# against; the dev profile, the tests' own.
set -eu

root=$(pwd)
base=8bf3f4d
echo "## run.sh $(git rev-parse --short "$base") $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive "$base" | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q43-thickness-cover/copy.patch")
mkdir -p "$copy/spikes/q43-thickness-cover"
cp -R spikes/q43-thickness-cover/Cargo.toml spikes/q43-thickness-cover/Cargo.lock spikes/q43-thickness-cover/src "$copy/spikes/q43-thickness-cover/"
(cd "$copy/spikes/q43-thickness-cover" && cargo build --quiet)
bin="$copy/spikes/q43-thickness-cover/target/debug/q43-thickness-cover"

python3 scripts/audit/timed.py --wait "$bin" slab0 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" slab22 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" slab45 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" slaboblique 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" tube 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" junction 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" volute 1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" radial_impeller 1,0.5
