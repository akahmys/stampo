# Q22d's measurements, every figure REPORT.md quotes (docs/templates/spike.md item 5); it
# quotes no time. From the repository's root:
#
#     sh spikes/q22d-estimate/run.sh >> spikes/q22d-estimate/OUTPUT.txt 2>&1
#
# Three estimates of a solid's mass properties' error against the error itself, on closed
# forms, and the factor each needs.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q22d-estimate/copy.patch")
mkdir -p "$copy/spikes/q22d-estimate"
cp -R spikes/q22d-estimate/Cargo.toml spikes/q22d-estimate/Cargo.lock spikes/q22d-estimate/src "$copy/spikes/q22d-estimate/"
(cd "$copy/spikes/q22d-estimate" && cargo build --quiet --release)
(cd "$copy/spikes/q22d-estimate" && ./target/release/q22d-estimate)
