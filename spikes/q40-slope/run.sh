# Q40's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q40-slope/run.sh >> spikes/q40-slope/OUTPUT.txt 2>&1
#
# Its base, the commit its patch was written against, is 2296868: the copy is of it, so that
# a later change to the code it patches leaves it running as measured.
set -eu

repo=$(git rev-parse --show-toplevel)
base=2296868
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q40-slope.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git -C "$repo" archive "$base" | tar -x -C "$copy"
rm -rf "$copy/spikes/q40-slope"
mkdir -p "$copy/spikes/q40-slope"
cp -R "$repo/spikes/q40-slope/Cargo.toml" "$repo/spikes/q40-slope/Cargo.lock" "$repo/spikes/q40-slope/src" "$copy/spikes/q40-slope/"

# Expose the grid operations' dc_mesh (the mesh surface_area sums) in the copy alone, so the
# spike measures the product's own mesher without changing the base's crates.
python3 - "$copy" <<'PY'
import pathlib, sys
root = pathlib.Path(sys.argv[1])
def patch(rel, old, new):
    p = root / rel
    text = p.read_text()
    assert text.count(old) == 1, (rel, old)
    p.write_text(text.replace(old, new, 1))
patch("crates/stampo/src/lib.rs", "pub use qef::{dual_contouring, redistance};",
      "pub use qef::{dc_mesh, dual_contouring, redistance};")
qef = root / "crates/stampo/src/qef.rs"
qef.write_text(qef.read_text()
    + "\n/// The spike's door to the grid operations' `dc_mesh`.\n"
    + "pub fn dc_mesh(hermite: &brodo::hermite::Hermite, h: f64) -> Result<Mesh, EvalError> {\n"
    + "    Ok(crate::grid::qef::dc_mesh(hermite, h)?)\n}\n")
PY

cargo build --manifest-path "$copy/spikes/q40-slope/Cargo.toml" --release --offline
bin="$copy/spikes/q40-slope/target/release/q40-slope"

"$bin"

echo "## timings (timed.py)"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss eval
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss dc_tri
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss dc_repaired
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss hermite_quad
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time boss sn_tri
