# Q22c's measurements, every figure REPORT.md quotes (docs/templates/spike.md item 5); it
# quotes no time. From the repository's root:
#
#     sh spikes/q22c-m1-reference/run.sh >> spikes/q22c-m1-reference/OUTPUT.txt 2>&1
#
# M1's mass properties by arris over its B-rep, fused and by parts, the premises the parts
# rest on, the reference's error bounds, and Q22's `corrected` against it. HEAD's crates as
# they are.
set -eu

echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
mkdir -p "$copy/spikes/q22c-m1-reference"
cp -R spikes/q22c-m1-reference/Cargo.toml spikes/q22c-m1-reference/Cargo.lock spikes/q22c-m1-reference/src "$copy/spikes/q22c-m1-reference/"
(cd "$copy/spikes/q22c-m1-reference" && cargo build --quiet --release)
(cd "$copy/spikes/q22c-m1-reference" && ./target/release/q22c-m1-reference)
