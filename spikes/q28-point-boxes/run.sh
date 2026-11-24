# Q28's measurements, every time REPORT.md quotes, run one after the other on one copy
# (docs/templates/spike.md item 5, TESTING.md T13). From the repository's root:
#
#     sh spikes/q28-point-boxes/run.sh >> spikes/q28-point-boxes/OUTPUT.txt 2>&1
#
# It takes about an hour, B1's row of 10 000 some 21 minutes of it.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < spikes/q28-point-boxes/copy.patch)
(cd "$copy/spikes/q28-point-boxes" && cargo build --quiet --features instrumented)
bin="$copy/spikes/q28-point-boxes/target/debug/q28-point-boxes"

echo "## a row of 1000 cubes, each mode three times: 0 HEAD, 1 B1, r R1, p in parallel, rp both"
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 0
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 0
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 0
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 1
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 1
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 1
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 p
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 p
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 p
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 rp
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 rp
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 1000 rp

echo "## rows of 10 000 and 30 000"
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 10000 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 30000 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" row 10000 1

echo "## M1's impeller's Hermite data, each mode three times"
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 0
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 0
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 0
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 1
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 1
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 1
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 r
python3 "$root/scripts/audit/timed.py" --wait "$bin" m1 r

echo "## a chain of 1000 unions along a row"
python3 "$root/scripts/audit/timed.py" --wait "$bin" chain 1000 r

echo "## the eighteen fixtures' digests in each mode"
python3 "$root/scripts/audit/timed.py" --wait "$bin" digests2

rm -rf "$copy"
