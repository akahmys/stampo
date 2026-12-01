# Q34's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q34-loft/run.sh >> spikes/q34-loft/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q34-loft.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
rm -rf "$copy/spikes/q34-loft"
mkdir -p "$copy/spikes/q34-loft"
cp -R "$repo/spikes/q34-loft/Cargo.toml" "$repo/spikes/q34-loft/Cargo.lock" \
    "$repo/spikes/q34-loft/rust-toolchain.toml" "$repo/spikes/q34-loft/src" \
    "$copy/spikes/q34-loft/"

cargo build --manifest-path "$copy/spikes/q34-loft/Cargo.toml" --release --offline
bin="$copy/spikes/q34-loft/target/release/q34-loft"

"$bin" morph
"$bin" field
"$bin" brep

echo "## Timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time_field
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time_brep
