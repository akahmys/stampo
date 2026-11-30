# Q33's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q33-sweep-frame/run.sh >> spikes/q33-sweep-frame/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q33-sweep-frame.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
rm -rf "$copy/spikes/q33-sweep-frame"
mkdir -p "$copy/spikes/q33-sweep-frame"
cp -R "$repo/spikes/q33-sweep-frame/." "$copy/spikes/q33-sweep-frame/"

cargo build --manifest-path "$copy/spikes/q33-sweep-frame/Cargo.toml" --release --offline
bin="$copy/spikes/q33-sweep-frame/target/release/q33-sweep-frame"

"$bin" frames
"$bin" sdf
"$bin" brep

echo "## Timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time_sdf
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time_brep
