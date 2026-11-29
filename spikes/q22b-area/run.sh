# Q22b's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q22b-area/run.sh >> spikes/q22b-area/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q22b-area.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
rm -rf "$copy/spikes/q22b-area"
mkdir -p "$copy/spikes/q22b-area"
cp -R "$repo/spikes/q22b-area/." "$copy/spikes/q22b-area/"

# Expose stampino::qef::dc_mesh in the temporary copy so the spike measures the exact product
# implementation without modifying HEAD's crates.
python3 - "$copy" <<'PY'
import pathlib, sys
root = pathlib.Path(sys.argv[1])
lib = root / "crates/stampino/src/lib.rs"
lib.write_text(lib.read_text().replace("pub use qef::redistance;", "pub use qef::{dc_mesh, redistance};", 1))
qef = root / "crates/stampino/src/qef.rs"
qef.write_text(qef.read_text().replace("pub(crate) fn dc_mesh(", "pub fn dc_mesh(", 1))
PY

cargo build --manifest-path "$copy/spikes/q22b-area/Cargo.toml" --release --offline
bin="$copy/spikes/q22b-area/target/release/q22b-area"

"$bin"

echo "## timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss eval
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss deriv_two_half
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss qef_mesh
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss arris_brep
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 eval
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 deriv_two_half
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 qef_mesh
