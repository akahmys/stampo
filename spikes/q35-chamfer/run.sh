# Q35's measurements, every figure REPORT.md quotes; it quotes no time. From the
# repository's root:
#
#     sh spikes/q35-chamfer/run.sh >> spikes/q35-chamfer/OUTPUT.txt 2>&1
set -eu

repo=$(git rev-parse --show-toplevel)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d "${TMPDIR:-/tmp}/q35-chamfer.XXXXXX")
trap 'rm -rf "$copy"' EXIT

git archive HEAD | tar -x -C "$copy"
rm -rf "$copy/spikes/q35-chamfer"
mkdir -p "$copy/spikes/q35-chamfer"
cp -R "$repo/spikes/q35-chamfer/Cargo.toml" "$repo/spikes/q35-chamfer/Cargo.lock" \
    "$repo/spikes/q35-chamfer/rust-toolchain.toml" "$repo/spikes/q35-chamfer/src" \
    "$copy/spikes/q35-chamfer/"

# Part 2's chamfer in place of Node::Blend's round join; part 1 reads no code it changes.
(cd "$copy" && patch -p1 < "$repo/spikes/q35-chamfer/csg.patch" \
    && patch -p1 < "$repo/spikes/q35-chamfer/band.patch")

cargo build --manifest-path "$copy/spikes/q35-chamfer/Cargo.toml" --release --offline
bin="$copy/spikes/q35-chamfer/target/release/q35-chamfer"

"$bin" planes
"$bin" curved
"$bin" corner
"$bin" part2
