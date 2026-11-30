# Q32's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q32-tpms-qef/run.sh >> spikes/q32-tpms-qef/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy_cur=$(mktemp -d "${TMPDIR:-/tmp}/q32-tpms-cur.XXXXXX")
copy_qef=$(mktemp -d "${TMPDIR:-/tmp}/q32-tpms-qef.XXXXXX")
trap 'rm -rf "$copy_cur" "$copy_qef"' EXIT

git archive HEAD | tar -x -C "$copy_cur"
rm -rf "$copy_cur/spikes/q32-tpms-qef"
mkdir -p "$copy_cur/spikes/q32-tpms-qef"
cp -R "$repo/spikes/q32-tpms-qef/." "$copy_cur/spikes/q32-tpms-qef/"

git archive HEAD | tar -x -C "$copy_qef"
(cd "$copy_qef" && git apply "$repo/spikes/q32-tpms-qef/qef.patch")
rm -rf "$copy_qef/spikes/q32-tpms-qef"
mkdir -p "$copy_qef/spikes/q32-tpms-qef"
cp -R "$repo/spikes/q32-tpms-qef/." "$copy_qef/spikes/q32-tpms-qef/"

cargo build --manifest-path "$copy_cur/spikes/q32-tpms-qef/Cargo.toml" --release --offline
cargo build --manifest-path "$copy_qef/spikes/q32-tpms-qef/Cargo.toml" --release --offline
bin_cur="$copy_cur/spikes/q32-tpms-qef/target/release/q32-tpms-qef"
bin_qef="$copy_qef/spikes/q32-tpms-qef/target/release/q32-tpms-qef"

"$bin_cur" run current
"$bin_qef" run qef

echo "## Group 5: timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time gyroid_05
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time gyroid_05
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time schwarzp_05
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time schwarzp_05
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time diamond_05
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time diamond_05
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time gyroid_05_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time gyroid_05_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time schwarzp_05_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time schwarzp_05_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time diamond_05_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time diamond_05_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time gyroid_025
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time gyroid_025
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time schwarzp_025
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time schwarzp_025
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time diamond_025
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time diamond_025
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_cur" time gyroid_025_h
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin_qef" time gyroid_025_h
