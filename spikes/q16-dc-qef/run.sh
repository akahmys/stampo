# Q16's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q16-dc-qef/run.sh >> spikes/q16-dc-qef/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q16-dc-qef.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
(cd "$copy" && git apply "$repo/spikes/q16-dc-qef/qef_expose.patch")
rm -rf "$copy/spikes/q16-dc-qef"
mkdir -p "$copy/spikes/q16-dc-qef"
cp -R "$repo/spikes/q16-dc-qef/." "$copy/spikes/q16-dc-qef/"

cargo build --manifest-path "$copy/spikes/q16-dc-qef/Cargo.toml" --release --offline
bin="$copy/spikes/q16-dc-qef/target/release/q16-dc-qef"

"$bin" "$copy" run

echo "## Group 4b: full pipeline timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_impeller surface_nets
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_impeller qef_clamped
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_impeller qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_volute surface_nets
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_volute qef_clamped
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_volute qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m3_bracket surface_nets
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m3_bracket qef_clamped
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m3_bracket qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m4_housing surface_nets
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m4_housing qef_clamped
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m4_housing qef_relaxed
