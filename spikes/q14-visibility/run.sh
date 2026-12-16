# Q14's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q14-visibility/run.sh >> spikes/q14-visibility/OUTPUT.txt 2>&1
#
# Its base, the commit its patch was written against, is 8d4ae1e: the copy is of it, so that
# a later change to the code it patches leaves it running as measured.
set -eu

repo=$(git rev-parse --show-toplevel)
base=8d4ae1e
echo "## run.sh $base $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q14-visibility.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git -C "$repo" archive "$base" | tar -x -C "$copy"
rm -rf "$copy/spikes/q14-visibility"
mkdir -p "$copy/spikes/q14-visibility"
cp -R "$repo/spikes/q14-visibility/Cargo.toml" "$repo/spikes/q14-visibility/Cargo.lock" "$repo/spikes/q14-visibility/src" "$copy/spikes/q14-visibility/"

# Expose the grid operations' dc_mesh (the mesh whose quads the facets' areas are) in the copy
# alone, so the spike's ray_mesh runs on the product's own mesher without changing the crates.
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

cargo build --manifest-path "$copy/spikes/q14-visibility/Cargo.toml" --release --offline
bin="$copy/spikes/q14-visibility/target/release/q14-visibility"

"$bin"

echo "## timings (timed.py): the pass alone is the program's 'pass' figure"
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time spool none
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time spool ray_grid 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time spool ray_grid 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time spool depth_map 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time spool depth_map 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time spool ray_mesh
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 none
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 ray_grid 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 ray_grid 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 depth_map 1
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 depth_map 2
python3 "$repo/scripts/audit/timed.py" --wait -- "$bin" time m1 ray_mesh
