# ballmap

Draws an FPGA **package map**: a top view of a ball-grid-array (BGA) package, one cell per ball, or of a leaded package (QFP, QFN) as a ring of pins, each cell showing the ball (or pin) name, the net on it and the package function. One drawing, three outputs: SVG, PNG and PDF.

It was written for the ionboard PCB project (a Lattice ECP5 LFE5U-85F on a CABGA554 package) to check a schematic's pin assignment by eye. It reads a vendor pinout file and a pin list (or a design's constraint file) and has no built-in device data except the ball positions of known packages, which it uses to check the file.

Vendors: Lattice (ECP5 pinout CSV), AMD/Xilinx (7 series and Zynq UltraScale+ package files), Altera/Intel (pin-out text and spreadsheet files), Gowin and Efinix (pinout workbooks).

![A ball grid: nets from a pin list, coloured by group](doc/images/grid-board.svg)

## Install

From the Fedora 45 package repository:

```sh
sudo curl -o /etc/yum.repos.d/ballmap-fc45.repo https://rpm.palsenberg.com/fc45.repo
sudo dnf install ballmap
```

or from source (Rust, see Requirements):

```sh
cargo install --path . --locked      # ~/.cargo/bin/ballmap
ballmap completions bash > ~/.local/share/bash-completion/completions/ballmap   # also zsh, fish, elvish, powershell
ballmap man > ~/.local/share/man/man1/ballmap.1
```

## Quick start

```sh
cargo build --release          # target/release/ballmap
target/release/ballmap \
  --pinout examples/tiny-pinout.csv --package TINY15 \
  --pins examples/tiny-pins.csv --same examples/tiny-groups.txt \
  --title "Tiny example" --out tiny
```

This writes `tiny.svg`, `tiny.png` and `tiny.pdf`.

To see what a pinout file offers, and to draw the vendor's package alone (balls coloured by I/O bank, no pin list):

```sh
ballmap --pinout ecp5u85pinout.csv --list-packages
ballmap --pinout ecp5u85pinout.csv --package CABGA554 --out pkg
```

To see which balls a design uses, from its constraint file (Lattice LPF, Xilinx XDC and UCF, Quartus QSF, Gowin CST, iCE40 PCF):

```sh
ballmap --pinout ecp5u85pinout.csv --package CABGA554 --constraints board.lpf --out map
```

For a real board, from a KiCad netlist:

```sh
kicad-cli sch export netlist --format kicadxml -o board.xml board.kicad_sch
ballmap netlist board.xml --ref U301 --out pins.csv
ballmap --pinout ecp5u85pinout.csv --package CABGA554 --pins pins.csv \
        --title "ECP5 CABGA554" --out map
```

### What it draws

| | |
|---|---|
| ![Package view](doc/images/grid-package.svg) | ![From a constraint file](doc/images/grid-constraints.svg) |
| ![A pin ring](doc/images/ring-board.svg) | ![A rectangular ring](doc/images/ring-rect.svg) |

The pictures are made from the made-up examples in `examples/` (`tools/make_images.sh`); a real package has hundreds of cells.

## Documents

The documents are AsciiDoc (`.adoc`).

| Document | Contents |
|---|---|
| [`doc/user-guide.adoc`](doc/user-guide.adoc) | Commands, options, output, colours, groups, warnings and errors, supported packages, glossary. |
| [`doc/input-formats.adoc`](doc/input-formats.adoc) | The input files in detail: the vendors' pinout files, the `ball,net` pin list, the KiCad XML netlist, the group file, the constraint files, and the cells file written by `--cells`. |
| [`doc/design.adoc`](doc/design.adoc) | How the program is built: modules, the drawing layouts, fonts, tests. |
| [`doc/testing.adoc`](doc/testing.adoc) | The tests, the vendor data folder (`BALLMAP_DATA`), where each file came from, and how the built-in layouts are rebuilt. |
| [`doc/ball-naming-survey.adoc`](doc/ball-naming-survey.adoc) | Evidence that vendors name balls the same way, and that package gaps are fixed; its limits. |
| [`doc/releasing.adoc`](doc/releasing.adoc) | How a release is made: the checks, the tag, the RPM build, installing from source. |
| [`CHANGELOG.md`](CHANGELOG.md) | What changed in each version. |
| [`HANDOVER.adoc`](HANDOVER.adoc) | State, history, decisions, known limits and open items, for whoever takes the tool over. |
| [`examples/`](examples) | Made-up example packages, pin lists, group and constraint files; they need no vendor file. |

## Requirements

* Rust (built with 1.99; edition 2021) and the crates in `Cargo.lock`.
* A system sans-serif font: the first installed of Helvetica, Arial, Liberation Sans, DejaVu Sans. None installed is an error (the PNG and PDF would have no text).
* For the tests that read the vendors' real pinout files (`cargo test -- --include-ignored`): those files, and `pdfinfo`, `pdftotext`, `pdffonts` from poppler-utils; see [`doc/testing.adoc`](doc/testing.adoc). A plain `cargo test` needs none of that.

## Status

Version 0.1.0. A plain `cargo test` passes (the tests that need the vendors' files are ignored, and pass with `BALLMAP_DATA` set) and `cargo clippy --all-targets` is clean. Tested on pinout files of Lattice ECP5, AMD 7 series and Zynq UltraScale+, Altera Cyclone III/IV E and MAX 10, Gowin GW1N/GW2A and Efinix Trion, Titanium and Topaz only; see "Supported packages" in the user guide for what that means.

## License

MIT; see [`LICENSE`](LICENSE). The vendors' pinout files that the tests and the survey read are the vendors' data and are not part of this repository.
