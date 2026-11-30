# Q31's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q31-blend-distance/run.sh >> spikes/q31-blend-distance/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q31-blend-distance.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
rm -rf "$copy/spikes/q31-blend-distance"
mkdir -p "$copy/spikes/q31-blend-distance"
cp -R "$repo/spikes/q31-blend-distance/." "$copy/spikes/q31-blend-distance/"

cargo build --manifest-path "$copy/spikes/q31-blend-distance/Cargo.toml" --release --offline
bin="$copy/spikes/q31-blend-distance/target/release/q31-blend-distance"

"$bin"

echo "## timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time seam current
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time seam always_qef
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time seam structural
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time housing current
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time housing always_qef
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time housing structural
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m3 eval
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m3 eval_hermite
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m3 redistance
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 eval
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 eval_hermite
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 redistance
