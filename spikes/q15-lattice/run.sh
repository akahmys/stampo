# Q15's measurements, every figure REPORT.md quotes, its times among them
# (docs/templates/spike.md item 5). From the repository's root:
#
#     sh spikes/q15-lattice/run.sh >> spikes/q15-lattice/OUTPUT.txt 2>&1
#
# Its base is 1d65a44, which copy.patch (the hidden module `lattice_spike`) was written
# against; the release profile, a user's. Each run a process of its own, so that its time
# and memory are its own.
set -eu

root=$(pwd)
base=1d65a44
echo "## run.sh $(git rev-parse --short "$base") $(date +%Y-%m-%d)"

copy=$(mktemp -d)
git archive "$base" | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q15-lattice/copy.patch")
mkdir -p "$copy/spikes/q15-lattice"
cp -R spikes/q15-lattice/Cargo.toml spikes/q15-lattice/Cargo.lock spikes/q15-lattice/src "$copy/spikes/q15-lattice/"
cp rust-toolchain.toml "$copy/spikes/q15-lattice/"
(cd "$copy/spikes/q15-lattice" && cargo build --quiet --release)
bin="$copy/spikes/q15-lattice/target/release/q15-lattice"

# Bits: the three modes against each other and the broken one, the lattice against the
# reference, on every fixture, at 8 cells, h 0.2 and 0.1.
"$bin" check sc 2 0.2
"$bin" check bcc 2 0.2
"$bin" check oct 2 0.2
"$bin" check bcc-off 2 0.2
"$bin" check graded 2 0.2
"$bin" check steep 2 0.2
"$bin" check sphere 2 0.2
"$bin" check sc 2 0.1
"$bin" check bcc 2 0.1
"$bin" check oct 2 0.1
"$bin" check bcc-off 2 0.1
"$bin" check graded 2 0.1
"$bin" check steep 2 0.1
"$bin" check sphere 2 0.1

# Growth: 512, 5832 and 64000 struts of bcc at h 0.2, each ten times the one before or more.
python3 scripts/audit/timed.py --wait "$bin" baseline 4 0.2
python3 scripts/audit/timed.py --wait "$bin" baseline 9 0.2
python3 scripts/audit/timed.py --wait "$bin" baseline 16 0.2
python3 scripts/audit/timed.py --wait "$bin" run bcc 2 0.2 all
python3 scripts/audit/timed.py --wait "$bin" run bcc 5 0.2 all
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.2 region
python3 scripts/audit/timed.py --wait "$bin" run bcc 9 0.2 region
python3 scripts/audit/timed.py --wait "$bin" run bcc 20 0.2 region
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.2 periodic
python3 scripts/audit/timed.py --wait "$bin" run bcc 9 0.2 periodic
python3 scripts/audit/timed.py --wait "$bin" run bcc 20 0.2 periodic
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.2 cube
python3 scripts/audit/timed.py --wait "$bin" run bcc 9 0.2 cube
python3 scripts/audit/timed.py --wait "$bin" run bcc 20 0.2 cube

# A point query by C's list and by C′'s, the region's whole cube's, against B's every
# strut: at 100000 points over the body's box grown by a cell, then at as many moved to
# their regions' corners; every fixture at 64 cells, h 0.2 and 0.1.
for f in sc bcc oct bcc-off graded steep sphere; do
  for h in 0.2 0.1; do
    "$bin" points "$f" 4 "$h" 100000
    "$bin" corners "$f" 4 "$h" 100000
  done
done

# r/h from 1 to 8: bcc's struts of 0.4 at 64 cells.
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.4 region
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.1 region
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.05 region
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.4 periodic
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.1 periodic
python3 scripts/audit/timed.py --wait "$bin" run bcc 4 0.05 periodic

# Every fixture at 729 cells, h 0.2, its crossings bisected.
python3 scripts/audit/timed.py --wait "$bin" run sc 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run bcc 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run oct 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run bcc-off 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run graded 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run steep 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run sphere 9 0.2 region x
python3 scripts/audit/timed.py --wait "$bin" run sc 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run bcc 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run oct 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run bcc-off 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run graded 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run steep 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run sphere 9 0.2 periodic x
python3 scripts/audit/timed.py --wait "$bin" run sc 9 0.2 cube x
python3 scripts/audit/timed.py --wait "$bin" run bcc 9 0.2 cube x
python3 scripts/audit/timed.py --wait "$bin" run oct 9 0.2 cube x
python3 scripts/audit/timed.py --wait "$bin" run bcc-off 9 0.2 cube x
python3 scripts/audit/timed.py --wait "$bin" run graded 9 0.2 cube x
python3 scripts/audit/timed.py --wait "$bin" run steep 9 0.2 cube x
python3 scripts/audit/timed.py --wait "$bin" run sphere 9 0.2 cube x

rm -rf "$copy"
