# Q29b's measurements, every figure REPORT.md quotes, run one after the other (TESTING.md
# T13, docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q29b-ties/run.sh >> spikes/q29b-ties/OUTPUT.txt 2>&1
#
# Q29B names the procedure: 0 HEAD; 1 a shape's exact zero signed by its gradient along d;
# 2 also a crossing's face by its bracket's ends; x also exact quarter turns; 3 Dual's order
# and kinks one-sided along a probe, d for a sample, the edge then d for a crossing; 3x
# also exact quarter turns; 3l, 3's probe turned back into each shape's own frame; 3lx
# also exact quarter turns. The program prints each as its number, 0 to 7.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

head=$(mktemp -d)
git archive HEAD | tar -x -C "$head"
mkdir -p "$head/spikes/q29b-ties"
cp -R spikes/q29b-ties/Cargo.toml spikes/q29b-ties/Cargo.lock spikes/q29b-ties/src "$head/spikes/q29b-ties/"
(cd "$head/spikes/q29b-ties" && cargo build --quiet --release --bin m1)

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q29b-ties/copy.patch")
mkdir -p "$copy/spikes/q29b-ties"
cp -R spikes/q29b-ties/Cargo.toml spikes/q29b-ties/Cargo.lock spikes/q29b-ties/src "$copy/spikes/q29b-ties/"
(cd "$copy/spikes/q29b-ties" && cargo build --quiet --release --features patched)
(cd "$copy/spikes/q28-point-boxes" && cargo build --quiet)

echo "## the bed under each procedure"
(cd "$copy/spikes/q29b-ties" && Q29B=0 ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=1 ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=2 ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=x ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=3 ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=3x ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=3l ./target/release/q29b)
(cd "$copy/spikes/q29b-ties" && Q29B=3lx ./target/release/q29b)

echo "## 3's and 3lx's samples on the boundary whose sign M_d does not take, traced on m3 and ring"
(cd "$copy/spikes/q29b-ties" && Q29B=3 Q29A_TRACE=1 ./target/release/q29b ring | grep -E "^trace (decided|hermite) M_d" | sort | uniq -c)
(cd "$copy/spikes/q29b-ties" && Q29B=3lx Q29A_TRACE=1 ./target/release/q29b m3 | grep -E "^trace (decided|hermite) M_d" | sort | uniq -c)
(cd "$copy/spikes/q29b-ties" && Q29B=3lx Q29A_TRACE=1 ./target/release/q29b ring | grep -E "^trace (decided|hermite) M_d" | sort | uniq -c)

echo "## the boss's radius in f64 at m3's points traced under 3lx, local x and y, its centre's, radius, radius less 3"
python3 -c "
import math
for (x, y, cx, cy) in [(1.8, -17.4, 0, -15), (-2.4, -16.8, 0, -15), (-1.8, -17.400000000000002, 0, -15), (-18.2, -17.400000000000002, -20, -15), (-21.8, -17.400000000000002, -20, -15), (1.8, 12.6, 0, 15), (-1.7999999999999998, 17.4, 0, 15), (2.4, -13.200000000000001, 0, -15), (-2.9999999999999996, -15.0, 0, -15)]:
    r = math.hypot(x - cx, y - cy)
    print(x, y, cx, cy, repr(r), repr(r - 3))
"

echo "## stampino's tests failing under 3lx, their messages"
(cd "$copy" && Q29B=3lx cargo test --quiet --release -p stampino --lib point::tests 2>&1 | grep -A2 "panicked" || true)
(cd "$copy" && Q29B=3lx cargo test --quiet --release -p stampino --test operand_hermite_patterns 2>&1 | grep -A1 "panicked" || true)

echo "## Q28's eighteen fixtures' digests, HEAD's procedure and 3lx's"
(cd "$copy/spikes/q28-point-boxes" && Q29B=0 ./target/debug/q28-point-boxes digests2) > "$copy/digests-0.txt"
(cd "$copy/spikes/q28-point-boxes" && Q29B=3lx ./target/debug/q28-point-boxes digests2) > "$copy/digests-3.txt"
cat "$copy/digests-0.txt" "$copy/digests-3.txt"
sed 's/; 0 the same.*//' "$copy/digests-0.txt" > "$copy/a.txt"
sed 's/; 0 the same.*//' "$copy/digests-3.txt" > "$copy/b.txt"
echo "digests: $(paste -d '|' "$copy/a.txt" "$copy/b.txt" | awk -F'|' '$1 != $2 {n++} END {print n+0}') of $(wc -l < "$copy/a.txt" | tr -d ' ') lines differ between HEAD's procedure and 3lx"

echo "## stampino's tests under 3lx"
(cd "$copy" && Q29B=3lx cargo test --quiet --release -p stampino --no-fail-fast 2>&1 | grep -E "^test result|FAILED$|panicked" || true)

echo "## M1's impeller's Hermite data at 1, release: HEAD, then 3lx, three rounds"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29b-ties/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29b-ties/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29b-ties/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29b-ties/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29b-ties/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29b-ties/target/release/m1"

rm -rf "$head" "$copy"
