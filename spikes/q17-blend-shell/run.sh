# Q17's measurements, every figure REPORT.md quotes, its times and memory by
# `scripts/audit/timed.py` (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q17-blend-shell/run.sh >> spikes/q17-blend-shell/OUTPUT.txt 2>&1
#
# Two copies of the base commit, the one the patches were written against, each with
# `phi.patch` (the product's pointwise field made public, the measure): one with arris
# 0.9.1 as the base has it, one with `arris-0.13.patch` raising it to 0.13.0. Each fixture
# is run alone, in order, in each.
set -eu

base=726994f
repo=$(git rev-parse --show-toplevel)
echo "## run.sh $base $(date +%Y-%m-%d)"

work=$(mktemp -d "${TMPDIR:-/tmp}/q17-blend-shell.XXXXXX")
trap 'rm -rf "$work"' EXIT

for mode in v091 v013; do
    mkdir -p "$work/$mode"
    git archive "$base" | tar -x -C "$work/$mode"
    rm -rf "$work/$mode/spikes/q17-blend-shell"
    mkdir -p "$work/$mode/spikes/q17-blend-shell" "$work/$mode/step"
    cp -R "$repo/spikes/q17-blend-shell/Cargo.toml" "$repo/spikes/q17-blend-shell/Cargo.lock" \
        "$repo/spikes/q17-blend-shell/rust-toolchain.toml" "$repo/spikes/q17-blend-shell/src" \
        "$work/$mode/spikes/q17-blend-shell/"
    (cd "$work/$mode" && patch -p1 < "$repo/spikes/q17-blend-shell/phi.patch")
done
(cd "$work/v013" && patch -p1 < "$repo/spikes/q17-blend-shell/arris-0.13.patch")

cargo build --quiet --release --offline --manifest-path "$work/v091/spikes/q17-blend-shell/Cargo.toml"
cargo build --quiet --release --offline --manifest-path "$work/v013/spikes/q17-blend-shell/Cargo.toml"
a="$work/v091/spikes/q17-blend-shell/target/release/q17-blend-shell"
b="$work/v013/spikes/q17-blend-shell/target/release/q17-blend-shell"
DRAWEXE -b -c "puts \"DRAWEXE [dversion]\"" 2>/dev/null | grep -m1 "^DRAWEXE"

echo "## arris 0.9.1"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" B1 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" B2 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" B3 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" B4 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" B5 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" B6 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" C1 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" C2 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" C3 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" S1 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" S2 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" S3 --dir "$work/v091/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$a" S4 --dir "$work/v091/step"

echo "## arris 0.13.0"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" B1 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" B2 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" B3 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" B4 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" B5 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" B6 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" C1 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" C2 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" C3 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" S1 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" S2 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" S3 --dir "$work/v013/step"
python3 "$repo/scripts/audit/timed.py" --wait -- "$b" S4 --dir "$work/v013/step"
