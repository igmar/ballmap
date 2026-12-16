#!/usr/bin/env python3
"""Rebuilds src/known.rs from the vendors' pinout files under $BALLMAP_DATA (layout: doc/testing.adoc).

Usage: BALLMAP_DATA=/path/to/fpga python3 -I tools/regen_known.py

Needs xlrd and openpyxl (Altera, Gowin and Efinix workbooks). The ionboard variant ecp5u85pinout-v2.csv and
duplicate downloads named "... (1).xlsx" are left out: they would count as extra devices.
"""
import glob, os, subprocess, sys

root = os.environ.get("BALLMAP_DATA")
if not root:
    sys.exit("set BALLMAP_DATA to the folder with the vendors' pinout files (doc/testing.adoc)")
here = os.path.dirname(os.path.abspath(__file__))


def files(*patterns):
    out = []
    for p in patterns:
        out += sorted(glob.glob(os.path.join(root, p)))
    skip = {"ecp5u85pinout-v2.csv"}
    return [f for f in out if os.path.basename(f) not in skip and "(1)" not in os.path.basename(f)]


args = [sys.executable, "-W", "ignore", "-I", os.path.join(here, "gen_known.py"), os.path.join(here, "..", "src", "known.rs")]
for flag, pats in [
    ("--lattice", ["lattice/ecp5/*pinout*.csv"]),
    ("--amd", ["amd/*/*.txt"]),
    ("--altera", ["altera/*/*.txt", "altera/*/*.xls", "altera/*/*.xlsx"]),
    ("--gowin", ["gowin/*.xlsx"]),
    ("--efinix", ["efinix/*/*.xlsx"]),
]:
    f = files(*pats)
    if not f:
        sys.exit(f"no files for {flag} under {root} ({pats})")
    args += [flag] + f
sys.exit(subprocess.call(args))
