# Q29c's measurements, every figure REPORT.md quotes, run one after the other (TESTING.md
# T13, docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q29c-bounds/run.sh >> spikes/q29c-bounds/OUTPUT.txt 2>&1
#
# Q29B names the procedure: 0 HEAD; 3lx Q29b's, a quarter turn known within 10⁻¹² of a
# quarter's multiple (A); 3lb the same, a quarter turn known as the f64 nearest one (B). The
# program prints each as its number: 0, 7 and 8.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

head=$(mktemp -d)
git archive HEAD | tar -x -C "$head"
mkdir -p "$head/spikes/q29c-bounds"
cp -R spikes/q29c-bounds/Cargo.toml spikes/q29c-bounds/Cargo.lock spikes/q29c-bounds/src "$head/spikes/q29c-bounds/"
(cd "$head/spikes/q29c-bounds" && cargo build --quiet --release --bin m1)

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q29c-bounds/copy.patch")
mkdir -p "$copy/spikes/q29c-bounds"
cp -R spikes/q29c-bounds/Cargo.toml spikes/q29c-bounds/Cargo.lock spikes/q29c-bounds/src "$copy/spikes/q29c-bounds/"
(cd "$copy/spikes/q29c-bounds" && cargo build --quiet --release --features patched)
(cd "$copy/spikes/q28-point-boxes" && cargo build --quiet)

echo "## the bed under each procedure"
(cd "$copy/spikes/q29c-bounds" && Q29B=0 ./target/release/q29c) > "$copy/bed-0.txt"
(cd "$copy/spikes/q29c-bounds" && Q29B=3lx ./target/release/q29c) > "$copy/bed-7.txt"
(cd "$copy/spikes/q29c-bounds" && Q29B=3lb ./target/release/q29c) > "$copy/bed-8.txt"
cat "$copy/bed-0.txt" "$copy/bed-7.txt" "$copy/bed-8.txt"
echo "bed: $(paste -d '|' "$copy/bed-7.txt" "$copy/bed-8.txt" | grep -v '^turn' | awk -F'|' '$1 != $2 && $1 !~ /^## procedure/ {n++} END {print n+0}') lines differ between 3lx and 3lb but the turns' and the header"

echo "## 3lx's samples on m3 whose sign M_d does not take and that no residual explains, traced"
(cd "$copy/spikes/q29c-bounds" && Q29B=3lx Q29C_TRACE=1 ./target/release/q29c m3 | grep "^judged") > "$copy/judged.txt"
cat "$copy/judged.txt"
echo "## each traced sample's faces near it, their functions in exact arithmetic of its coordinates as stored (index: 0 to 5 the bosses' cones, 6 the upright's arc, 7 and 8 the tori, then the planes)"
python3 -c "
import re, sys
from fractions import Fraction as F
cones = [(cx, cy) for cx in (-20, 0, 20) for cy in (-15, 15)]
seen = {}
for line in open(sys.argv[1]):
    m = re.search(r'local \[([^\]]*)\].*faces near \[(.*)\]', line)
    x, y, z = (F(float(t)) for t in m.group(1).split(','))
    for i in (int(k) for k in re.findall(r'\((\d+),', m.group(2))):
        if i < 6:
            cx, cy = cones[i]
            g = (x - cx) ** 2 + (y - cy) ** 2 - (3 - (z - 3) / 8) ** 2
            kind = 'cone, r² less the radius²'
        elif i == 6:
            g = x ** 2 + (z - 13) ** 2 - 144
            kind = 'arc, r² less 144'
        elif i < 9:
            cx = -31 if i == 7 else 31
            s = y ** 2 + z ** 2
            r = F(int(round(float(s) ** 0.5)))
            if r * r != s:
                kind, g = 'torus, the tube centre at an irrational distance', None
            else:
                g = (r - 8) ** 2 + (x - cx) ** 2 - 4
                kind = 'torus, the tube distance² less 4'
        else:
            continue
        key = (kind, 'zero' if g == 0 else ('none' if g is None else 'nonzero'))
        seen[key] = seen.get(key, 0) + 1
for (kind, what), n in sorted(seen.items()):
    print(f'exact: {kind}: {what}, {n}')
" "$copy/judged.txt"
echo "## Q28's digests under each procedure"
(cd "$copy/spikes/q28-point-boxes" && Q29B=0 ./target/debug/q28-point-boxes digests2) > "$copy/digests-0.txt"
(cd "$copy/spikes/q28-point-boxes" && Q29B=3lx ./target/debug/q28-point-boxes digests2) > "$copy/digests-7.txt"
(cd "$copy/spikes/q28-point-boxes" && Q29B=3lb ./target/debug/q28-point-boxes digests2) > "$copy/digests-8.txt"
cat "$copy/digests-0.txt" "$copy/digests-7.txt" "$copy/digests-8.txt"
sed 's/; 0 the same.*//' "$copy/digests-7.txt" > "$copy/a.txt"
sed 's/; 0 the same.*//' "$copy/digests-8.txt" > "$copy/b.txt"
echo "digests: $(paste -d '|' "$copy/a.txt" "$copy/b.txt" | awk -F'|' '$1 != $2 {n++} END {print n+0}') of $(wc -l < "$copy/a.txt" | tr -d ' ') lines differ between 3lx and 3lb"

echo "## M1's impeller moved off the lattice, Hermite data at 1, release: HEAD, then 3lx, three rounds"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29c-bounds/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29c-bounds/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29c-bounds/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29c-bounds/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29c-bounds/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29B=3lx "$copy/spikes/q29c-bounds/target/release/m1"

rm -rf "$head" "$copy"
