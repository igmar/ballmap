#!/bin/sh
# Regenerates doc/images/*.svg from the made-up examples in examples/ (no vendor data). Needs a built binary:
#   cargo build --release && tools/make_images.sh
set -eu
cd "$(dirname "$0")/.."
B="${BALLMAP:-target/release/ballmap}"
P=examples/tiny-pinout.csv
O=doc/images
mkdir -p "$O"
$B --pinout $P --package TINY15 --pins examples/tiny-pins.csv --same examples/tiny-groups.txt \
   --title "Board view: nets from a pin list, groups by name" --formats svg --out $O/grid-board 2>/dev/null
$B --pinout $P --package TINY15 \
   --title "Package view: the vendor's pinout alone, coloured by bank" --formats svg --out $O/grid-package 2>/dev/null
$B --pinout $P --package TINY15 --constraints examples/tiny.lpf \
   --title "From a constraint file (Lattice LPF)" --formats svg --out $O/grid-constraints 2>/dev/null
$B --pinout $P --package TINYQFP --pins examples/tiny-qfp-pins.csv \
   --title "A leaded package: a pin ring, counter-clockwise from pin 1" --formats svg --out $O/ring-board 2>/dev/null
$B --pinout $P --package TINYRECT --ring-sides 6,4 \
   --title "A rectangular leaded package: --ring-sides 6,4" --formats svg --out $O/ring-rect 2>/dev/null
$B --pinout $P --package TINYQFNEP \
   --title "A QFN with its exposed pad" --formats svg --out $O/ring-qfn 2>/dev/null
ls -l $O | awk 'NR>1{print $5, $9}'
