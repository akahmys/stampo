# Q29's measurements, every figure REPORT.md quotes, run one after the other on one copy
# (docs/templates/spike.md item 5, TESTING.md T13). From the repository's root:
#
#     sh spikes/q29-lattice-position/run.sh >> spikes/q29-lattice-position/OUTPUT.txt 2>&1
#
# θ is read from Q29_SHIFT by the patched copy: 0 (HEAD's lattice), 2^-10, the golden
# ratio's fraction 0.618…, and that less ½, 0.118…. Q29_ON_LATTICE takes the tests'
# fixtures back onto the lattice (hermite_shell.rs, hermite_blend.rs); Q29_TEST_SHIFT moves
# them by one amount along each axis, or by three.
set -eu

root=$(pwd)
echo "## run.sh $(git rev-parse --short HEAD) $(date +%Y-%m-%d)"

head=$(mktemp -d)
git archive HEAD | tar -x -C "$head"
mkdir -p "$head/spikes/q29-lattice-position"
cp -R spikes/q29-lattice-position/Cargo.toml spikes/q29-lattice-position/Cargo.lock spikes/q29-lattice-position/src "$head/spikes/q29-lattice-position/"
(cd "$head/spikes/q29-lattice-position" && cargo build --quiet --release --bin m1)

copy=$(mktemp -d)
git archive HEAD | tar -x -C "$copy"
(cd "$copy" && patch -p1 --quiet < "$root/spikes/q29-lattice-position/copy.patch")
mkdir -p "$copy/spikes/q29-lattice-position"
cp -R spikes/q29-lattice-position/Cargo.toml spikes/q29-lattice-position/Cargo.lock spikes/q29-lattice-position/src "$copy/spikes/q29-lattice-position/"
(cd "$copy/spikes/q29-lattice-position" && cargo build --quiet --release --features patched)

echo "## the sweep: M3, M4 and M1's volute at each voxel, each θ"
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0 ./target/release/q29 sweep)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.0009765625 ./target/release/q29 sweep)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.6180339887498949 ./target/release/q29 sweep)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.1180339887498949 ./target/release/q29 sweep)

echo "## Q28's eighteen fixtures, each θ"
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0 ./target/release/q29 q28)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.0009765625 ./target/release/q29 q28)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.6180339887498949 ./target/release/q29 q28)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.1180339887498949 ./target/release/q29 q28)

echo "## M3 written to a cache file and read back, each θ"
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0 ./target/release/q29 roundtrip)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.0009765625 ./target/release/q29 roundtrip)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.6180339887498949 ./target/release/q29 roundtrip)
(cd "$copy/spikes/q29-lattice-position" && Q29_SHIFT=0.1180339887498949 ./target/release/q29 roundtrip)

echo "## stampino's tests, each θ, the fixtures as they are and back on the lattice"
for theta in 0 0.0009765625 0.6180339887498949 0.1180339887498949; do
  for lattice in off on; do
    echo "### tests θ $theta, fixtures $lattice the lattice"
    if [ "$lattice" = on ]; then
      (cd "$copy" && Q29_SHIFT=$theta Q29_ON_LATTICE=1 cargo test --quiet --release -p stampino --no-fail-fast 2>&1 | grep -E "^test result|FAILED$|^test .* \.\.\. FAILED" || true)
    else
      (cd "$copy" && Q29_SHIFT=$theta cargo test --quiet --release -p stampino --no-fail-fast 2>&1 | grep -E "^test result|FAILED$|^test .* \.\.\. FAILED" || true)
    fi
  done
done

echo "## HEAD's lattice (θ 0), the two tests' fixtures moved by −θ·h along each axis alike, then by unlike moves"
for move in -0.000244140625 -0.15450849718747373 -0.029508497187473725 -0.000244140625,-0.0911,-0.0377 -0.15450849718747373,-0.0295084971874737,-0.0712 -0.0295084971874737,-0.1132,-0.0477; do
  echo "### θ 0, fixtures moved by ($move)"
  (cd "$copy" && Q29_SHIFT=0 Q29_TEST_SHIFT=$move cargo test --quiet --release -p stampino --test hermite_blend --test hermite_shell 2>&1 | grep -E "^test result|panicked|rad off|against|inner crossing" || true)
done

echo "## M1's impeller's Hermite data at 1, release: HEAD, then each θ, three rounds"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.0009765625 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.6180339887498949 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.1180339887498949 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.0009765625 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.6180339887498949 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.1180339887498949 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait "$head/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.0009765625 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.6180339887498949 "$copy/spikes/q29-lattice-position/target/release/m1"
python3 "$root/scripts/audit/timed.py" --wait env Q29_SHIFT=0.1180339887498949 "$copy/spikes/q29-lattice-position/target/release/m1"

rm -rf "$head" "$copy"
