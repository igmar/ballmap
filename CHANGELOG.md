# Changelog

All notable changes. The version is the one in `Cargo.toml`; a release is a git tag `vX.Y.Z`.

## 0.1.0 (first release, unreleased)

First version, moved out of the ionboard PCB project.

* Draws a package map as SVG, PNG and PDF: a ball grid (BGA), or a ring of pins round a body for a leaded package
  (QFP, QFN): square, rectangular (`--ring-sides`), with an exposed pad.
* Reads vendor pinout files of Lattice (ECP5), AMD/Xilinx (7 series, Zynq UltraScale+), Altera/Intel (Cyclone III/IV E,
  MAX 10), Gowin (GW1N, GW2A) and Efinix (Trion, Titanium, Topaz); the vendor is detected from the content.
* Nets from a pin list (`ball,net`), a KiCad XML netlist (`netlist`) or a design's constraint file (`--constraints`:
  Lattice LPF, Xilinx XDC and UCF, Quartus QSF, Gowin CST, iCE40 PCF; `constraints` writes the pin list).
* The package view (the vendor's pinout alone, coloured by I/O bank), `--list-packages`, `--same` and `--group` for colours.
* Built-in ball layouts of 74 packages, used to check a pinout file; `packages` prints them.
* `--font`, `--scale`, shell completions (`completions SHELL`) and a manual page (`man`).
* MIT licence.
