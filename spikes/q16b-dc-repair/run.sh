# Q16b's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q16b-dc-repair/run.sh >> spikes/q16b-dc-repair/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q16b-dc-repair.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
(cd "$copy" && git apply "$repo/spikes/q16b-dc-repair/qef_expose.patch")
rm -rf "$copy/spikes/q16b-dc-repair"
mkdir -p "$copy/spikes/q16b-dc-repair"
cp -R "$repo/spikes/q16b-dc-repair/." "$copy/spikes/q16b-dc-repair/"

cargo build --manifest-path "$copy/spikes/q16b-dc-repair/Cargo.toml" --release --offline
bin="$copy/spikes/q16b-dc-repair/target/release/q16b-dc-repair"

"$bin" "$copy" run

echo "## Group 4: full pipeline timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_impeller qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_impeller local_relax_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_impeller diag_local_relax
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_volute qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_volute local_relax_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m1_volute diag_local_relax
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m3_bracket qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m3_bracket local_relax_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m3_bracket diag_local_relax
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m4_housing qef_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m4_housing local_relax_relaxed
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" "$copy" time m4_housing diag_local_relax
