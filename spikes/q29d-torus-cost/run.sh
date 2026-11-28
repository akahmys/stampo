# Q29d's measurements, every figure REPORT.md quotes, run one after the other (TESTING.md
# T13, docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q29d-torus-cost/run.sh >> spikes/q29d-torus-cost/OUTPUT.txt 2>&1
#
# Q29B names the procedure, as Q29c's copy has it: 0 HEAD, then each adding one item of
# ADR-0044: 1 a value exactly zero signed by d, 2 a crossing's face by its bracket's ends,
# 3 Dual's order lexicographic, 3l the probe in each shape's frame, 3lx a quarter turn
# exact. Q29D names the nearest point's search of a curve: head HEAD's, t12 its tolerance
# 10⁻¹², s narrowed by the squared distance's slope. Each copy takes the repository's
# Cargo.lock as the start of its own (docs/templates/spike.md item 4).
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

head=$(mktemp -d)
git archive HEAD | tar -x -C "$head"
mkdir -p "$head/spikes/q29d-torus-cost"
cp -R spikes/q29d-torus-cost/Cargo.toml spikes/q29d-torus-cost/src "$head/spikes/q29d-torus-cost/"
cp Cargo.lock "$head/spikes/q29d-torus-cost/"
(cd "$head/spikes/q29d-torus-cost" && cargo build --quiet --release --bin m1)

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q29d-torus-cost/copy.patch")
mkdir -p "$copy/spikes/q29d-torus-cost"
cp -R spikes/q29d-torus-cost/Cargo.toml spikes/q29d-torus-cost/src "$copy/spikes/q29d-torus-cost/"
cp Cargo.lock "$copy/spikes/q29d-torus-cost/"
(cd "$copy/spikes/q29d-torus-cost" && cargo build --quiet --release --features patched)
(cd "$copy/spikes/q29c-bounds" && cargo build --quiet --release --features patched)
ref="$copy/spikes/q29d-torus-cost/target/release/reference"

echo "## A: φ against the exact distance from M3's curve as stored, on and off it, by procedure and search"
"$ref" points "$root/spikes/q29c-bounds/OUTPUT.txt" > "$copy/points.txt"
echo "points: $(wc -l < "$copy/points.txt" | tr -d ' ')"
Q29B=0 Q29D=head "$copy/spikes/q29d-torus-cost/target/release/q29d" phi "$copy/points.txt" > "$copy/phi-0-head.txt"
Q29B=0 Q29D=t12 "$copy/spikes/q29d-torus-cost/target/release/q29d" phi "$copy/points.txt" > "$copy/phi-0-t12.txt"
Q29B=0 Q29D=s "$copy/spikes/q29d-torus-cost/target/release/q29d" phi "$copy/points.txt" > "$copy/phi-0-s.txt"
Q29B=3lx Q29D=head "$copy/spikes/q29d-torus-cost/target/release/q29d" phi "$copy/points.txt" > "$copy/phi-3lx-head.txt"
Q29B=3lx Q29D=t12 "$copy/spikes/q29d-torus-cost/target/release/q29d" phi "$copy/points.txt" > "$copy/phi-3lx-t12.txt"
Q29B=3lx Q29D=s "$copy/spikes/q29d-torus-cost/target/release/q29d" phi "$copy/points.txt" > "$copy/phi-3lx-s.txt"
"$ref" torus "$copy/points.txt" "$copy/phi-0-head.txt" "$copy/phi-0-t12.txt" "$copy/phi-0-s.txt" "$copy/phi-3lx-head.txt" "$copy/phi-3lx-t12.txt" "$copy/phi-3lx-s.txt"

echo "## A: Q29c's bed on m3 under 3lx, by search: its lines, and the samples M_d's sign is not taken at and no residual explains, classed exactly"
(cd "$copy/spikes/q29c-bounds" && Q29B=3lx Q29D=head Q29C_TRACE=1 ./target/release/q29c m3) > "$copy/bed-head.txt"
(cd "$copy/spikes/q29c-bounds" && Q29B=3lx Q29D=s Q29C_TRACE=1 ./target/release/q29c m3) > "$copy/bed-s.txt"
(cd "$copy/spikes/q29c-bounds" && Q29B=3lx Q29D=t12 Q29C_TRACE=1 ./target/release/q29c m3) > "$copy/bed-t12.txt"
for d in head s t12; do
    echo "### search $d"
    grep -v '^judged\|^trace' "$copy/bed-$d.txt"
    "$ref" judged "$copy/bed-$d.txt" | grep '^judged:'
done
echo "bed: $(grep '^m3 ' "$copy/bed-head.txt" | sed 's/; faces_at.*//' > "$copy/a.txt"; grep '^m3 ' "$copy/bed-s.txt" | sed 's/; faces_at.*//' > "$copy/b.txt"; paste -d '|' "$copy/a.txt" "$copy/b.txt" | awk -F'|' '$1 != $2 {n++} END {print n+0}') of $(wc -l < "$copy/a.txt" | tr -d ' ') m3 lines differ between the searches head and s"

echo "## A: the cost of s, Hermite data of the three curve fixtures at 0.05, release, the search head then s, three rounds"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=0 Q29D=head "$copy/spikes/q29d-torus-cost/target/release/q29d" time 0.05
python3 "$root/scripts/audit/timed.py" --wait env Q29B=0 Q29D=s "$copy/spikes/q29d-torus-cost/target/release/q29d" time 0.05
python3 "$root/scripts/audit/timed.py" --wait env Q29B=0 Q29D=head "$copy/spikes/q29d-torus-cost/target/release/q29d" time 0.05
python3 "$root/scripts/audit/timed.py" --wait env Q29B=0 Q29D=s "$copy/spikes/q29d-torus-cost/target/release/q29d" time 0.05
python3 "$root/scripts/audit/timed.py" --wait env Q29B=0 Q29D=head "$copy/spikes/q29d-torus-cost/target/release/q29d" time 0.05
python3 "$root/scripts/audit/timed.py" --wait env Q29B=0 Q29D=s "$copy/spikes/q29d-torus-cost/target/release/q29d" time 0.05

echo "## C: Q29c's samples on m3 not on a torus, and the two on a boss's base circle, exactly"
"$ref" judged "$root/spikes/q29c-bounds/OUTPUT.txt"
"$ref" edge "$copy/points.txt"
grep ' edge ' "$copy/phi-0-head.txt" | sed 's/^/procedure 0: /'
grep ' edge ' "$copy/phi-3lx-head.txt" | sed 's/^/procedure 3lx: /'

echo "## B: M1 moved off the lattice, its crossings at HEAD and under each procedure added, at the voxels 1 and 0.33, whose voxels are more than ten times as many"
for h in 1 0.33; do
    "$head/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-head.txt"
    Q29B=0 "$copy/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-0.txt"
    Q29B=1 "$copy/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-1.txt"
    Q29B=2 "$copy/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-2.txt"
    Q29B=3 "$copy/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-3.txt"
    Q29B=3l "$copy/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-3l.txt"
    Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" "$h" dump > "$copy/m1-$h-3lx.txt"
    for m in head 0 1 2 3 3l 3lx; do
        tail -n 1 "$copy/m1-$h-$m.txt" | sed "s/^/$m: /"
    done
    "$ref" crossings "$copy/m1-$h-head.txt" "$copy/m1-$h-0.txt"
    "$ref" crossings "$copy/m1-$h-0.txt" "$copy/m1-$h-1.txt"
    "$ref" crossings "$copy/m1-$h-1.txt" "$copy/m1-$h-2.txt"
    "$ref" crossings "$copy/m1-$h-2.txt" "$copy/m1-$h-3.txt"
    "$ref" crossings "$copy/m1-$h-3.txt" "$copy/m1-$h-3l.txt"
    "$ref" crossings "$copy/m1-$h-3l.txt" "$copy/m1-$h-3lx.txt"
    "$ref" crossings "$copy/m1-$h-head.txt" "$copy/m1-$h-3lx.txt"
done

echo "## B: profiles of M1 moved at 1, release, HEAD then 3lx, each whole run sampled every millisecond"
"$head/spikes/q29d-torus-cost/target/release/m1" 1 > /dev/null &
pid=$!
sample "$pid" 60 -mayDie -file "$copy/sample-head.txt" > /dev/null 2>&1
wait "$pid"
env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 1 > /dev/null &
pid=$!
sample "$pid" 60 -mayDie -file "$copy/sample-3lx.txt" > /dev/null 2>&1
wait "$pid"
"$ref" frames "$copy/sample-head.txt" "$copy/sample-3lx.txt"

echo "## B: M1 moved at 1 and at 0.33, release: HEAD, then 3lx, three rounds each"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29d-torus-cost/target/release/m1" 1
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 1
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29d-torus-cost/target/release/m1" 1
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 1
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29d-torus-cost/target/release/m1" 1
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 1
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29d-torus-cost/target/release/m1" 0.33
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 0.33
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29d-torus-cost/target/release/m1" 0.33
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 0.33
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29d-torus-cost/target/release/m1" 0.33
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29d-torus-cost/target/release/m1" 0.33

rm -rf "$head" "$copy"
