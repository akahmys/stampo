# Q43b's measurements, every figure REPORT.md quotes, its times among them
# (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q43b-thickness-medial/run.sh >> spikes/q43b-thickness-medial/OUTPUT.txt 2>&1
#
# Q43's fixtures and M1's parts, each candidate from one depth grid, each fixture a run of
# its own so that its CPU is its own. Its base is 8bf3f4d, which copy.patch (Q43's patch
# and Q43b's stages) was written against; the dev profile, the tests' own.
set -eu

root=$(pwd)
base=8bf3f4d
echo "## run.sh $(git rev-parse --short "$base") $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive "$base" | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q43b-thickness-medial/copy.patch")
mkdir -p "$copy/spikes/q43b-thickness-medial"
cp -R spikes/q43b-thickness-medial/Cargo.toml spikes/q43b-thickness-medial/Cargo.lock spikes/q43b-thickness-medial/src "$copy/spikes/q43b-thickness-medial/"
(cd "$copy/spikes/q43b-thickness-medial" && cargo build --quiet)
bin="$copy/spikes/q43b-thickness-medial/target/debug/q43b-thickness-medial"

python3 scripts/audit/timed.py --wait "$bin" slab0 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" slab22 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" slab45 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" slaboblique 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" tube 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" junction 2,1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" volute 1,0.5,0.25
python3 scripts/audit/timed.py --wait "$bin" radial_impeller 1,0.5
