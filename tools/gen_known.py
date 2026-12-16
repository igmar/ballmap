#!/usr/bin/env python3
"""Writes src/known.rs: the ball layouts of the BGA packages, from the vendors' pinout files.

Usage: python3 -I tools/gen_known.py OUT.rs [--min-devices N] [--lattice FILE.csv ...] [--amd FILE.txt ...]
                                          [--altera FILE.txt|.xls|.xlsx ...] [--gowin FILE.xlsx ...] [--efinix FILE.xlsx ...]

Lattice files are the pinout CSVs (one column per package); AMD files are the ASCII package files (one device
and package per file, e.g. xc7a35tftg256pkg.txt); Altera files are the pin-out tables (.txt, .xls, or the MAX 10
.xlsx with one sheet per package); Gowin files are the pinout workbooks (a `Pin List` sheet, a column per
package); Efinix files are the pinout workbooks (a sheet per package, e.g. `T20F256`). Leaded packages are skipped, and so is a package that fewer than N devices
(default 2) carry. A package name must give the same ball set in every file of its vendor and family; otherwise
the script stops. Rows run from the first to the
last row of the JEDEC lettering, empty rows included; each row is a string of `o` (ball) and `.` (no ball),
column 1 first.
"""
import csv, io, os, re, sys

JED = "ABCDEFGHJKLMNPRTUVWY"
SEQ = list(JED) + [a + b for a in JED for b in JED]
GRID = re.compile(r"[A-Z]+[0-9]+")


def read_lattice(path):
    rows = list(csv.reader(open(path, encoding="utf-8", errors="replace")))
    i = next(n for n, r in enumerate(rows) if r and r[0] == "PAD")
    head = rows[i]
    out = {}
    for c in range(7, len(head)):
        balls = {r[c].strip() for r in rows[i + 1:] if len(r) > c and r[c].strip() not in ("", "-")}
        if balls and all(GRID.fullmatch(b) for b in balls):
            out[head[c]] = balls
    return ("Lattice", "ECP5"), out


PACKAGE_CODES = ["clg", "cpg", "cpga", "csg", "csga", "fbg", "ffg", "fgg", "fgga", "ftg", "ftgb", "sbg",
                 "sbva", "sfva", "sfvc", "ubva", "fbvb", "ffvb", "ffvc", "ffvf"]  # as in src/amd.rs


def split_amd(devpkg):
    """`xc7a35tftg256` -> (`xc7a35t`, `FTG256`); `xczu3egsfvc784/xazu3egsfvc784` -> (`xczu3eg`, `SFVC784`)."""
    devpkg = devpkg.split("/")[0].removesuffix(".pkg")
    m = re.fullmatch(r"(.*?)([a-z]+)([0-9]{3,4})", devpkg)
    before = devpkg[: len(devpkg) - len(m.group(3))] if m else ""
    for n in range(6, 1, -1):
        if len(before) > n and before[-n:] in PACKAGE_CODES:
            return before[:-n], before[-n:].upper() + m.group(3)
    sys.exit(f"{devpkg}: unknown AMD package code")


def read_amd(path):
    balls, dev, body, total = set(), None, False, None
    comment = lambda l: l.startswith("#") or l.startswith("--")
    for line in open(path, encoding="utf-8", errors="replace").read().replace("\r", "").split("\n"):
        if comment(line):
            m = re.match(r"[#-]+\s*Device\s*:\s*(\S+)", line)
            if m and dev is None:
                dev = m.group(1)
            continue
        if not line.strip():
            continue
        m = re.match(r"Device/Package (\S+)", line)
        if m:
            dev = m.group(1)
        elif line.startswith("Pin ") and "Pin Name" in line:
            body = True
        elif line.startswith("Total Number of Pins"):
            total = int(re.split(r"[,\s]+", line.strip())[-1])
        elif body:
            balls.add(line.split()[0])
    device, package = split_amd(dev)
    if total != len(balls) or not all(GRID.fullmatch(b) for b in balls):
        sys.exit(f"{path}: not a usable AMD package file")
    family = "Zynq UltraScale+" if device.startswith("xczu") else "7 series"
    return ("AMD", family), {package: balls}


def norm(c):
    return re.sub(r"\s+", " ", str(c).strip())


def altera_names(header):
    header = re.sub(r" \(\d+\)$", "", header)
    return [x.strip().replace(" ", "") for x in header.split("/") if x.strip()]


def altera_rows(path):
    """Rows of the pin table (txt, xls) as lists of strings, or the sheets of a workbook (xlsx)."""
    if path.lower().endswith(".xlsx"):
        import openpyxl
        wb = openpyxl.load_workbook(path, read_only=True)
        return [(ws.title, [[norm(c) if c is not None else "" for c in r] for r in ws.iter_rows(values_only=True)]) for ws in wb.worksheets]
    if path.lower().endswith(".xls"):
        import xlrd
        wb = xlrd.open_workbook(path)
        out = []
        for sh in wb.sheets():
            out.append((sh.name, [[norm(sh.cell_value(r, c)).removesuffix(".0") if isinstance(sh.cell_value(r, c), float) else norm(sh.cell_value(r, c)) for c in range(sh.ncols)] for r in range(sh.nrows)]))
        return out
    text = open(path, encoding="latin-1").read()
    return [("text", [[norm(c) for c in r] for r in csv.reader(io.StringIO(text), delimiter="\t")])]


def read_altera(path):
    sheets = altera_rows(path)
    title = " ".join(c for _, rows in sheets for r in rows[:3] for c in r if "Pin Information for" in c)
    family = "MAX 10" if re.search(r"MAX\W*10", title) else "Cyclone III/IV E"
    out = {}
    for _, rows in sheets:
        hi = next((i for i, r in enumerate(rows[:8]) if r and r[0].startswith("Bank Number")), None)
        if hi is not None:  # one table, a column per package (or per group of packages)
            head = rows[hi]
            for i, c in enumerate(head[5:], 5):
                if not c or c.startswith("DQS"):
                    break
                balls = {r[i] for r in rows[hi + 1:] if len(r) > i and len(r) > 2 and r[2] and r[i]}
                for n in altera_names(c):
                    if balls and all(GRID.fullmatch(b) for b in balls):
                        out[n] = balls
        elif len(rows) > 2 and len(rows[1]) > 1 and rows[1][1].startswith("Bank Number"):  # MAX 10: a sheet per package
            balls = {r[0] for r in rows[2:] if len(r) > 3 and r[0] and r[3]}
            if balls and all(GRID.fullmatch(b) for b in balls):
                out[rows[1][0]] = balls
    return ("Altera", family), out


def read_gowin(path):
    import openpyxl
    wb = openpyxl.load_workbook(path, read_only=True)
    ws = wb["Pin List"]
    rows = [[norm(c) if c is not None else "" for c in r] for r in ws.iter_rows(values_only=True)]
    hi = next(i for i, r in enumerate(rows) if r and r[0] == "Pin Name")
    note = lambda t: re.sub(r"\[.*?\]", "", t).strip()
    head = rows[hi]
    first = next((i + 1 for i, c in enumerate(head) if note(c).startswith("Differential Pair")), 5)
    out = {}
    for i, c in enumerate(head):
        name = note(c)
        if i < first or not name or name in ("LVDS", "X16"):
            continue
        balls = set()
        for r in rows[hi + 1:]:
            if not r[0] or len(r) <= i:
                continue
            cell = note(r[i].split("(")[0])
            if not cell or cell in ("GND", "-"):
                continue
            head_ = cell.split("_")[0]
            balls.add(head_ if GRID.fullmatch(head_) else cell)
        if balls and all(GRID.fullmatch(b) for b in balls):
            out[name] = balls
    return ("Gowin", "GW1N/GW2A"), out


def read_efinix(path):
    import openpyxl
    wb = openpyxl.load_workbook(path, read_only=True)
    base = os.path.basename(path).lower()
    family = "Titanium" if base.startswith("ti") else "Topaz" if base.startswith("tz") else "Trion"
    out = {}
    for ws in wb.worksheets:
        rows = [[norm(c) if c is not None else "" for c in r] for r in ws.iter_rows(values_only=True)]
        hdr = None
        for i, r in enumerate(rows[:6]):
            if "Bank Number" in r:
                bn = r.index("Bank Number")
                if len(r) > bn + 1 and r[bn + 1].startswith("Pin Name"):
                    hdr = (i, bn)
                    break
        if hdr is None:
            continue
        i, bn = hdr
        bc = next((k for k, h in enumerate(rows[i]) if k >= bn + 2 and len(h) >= 4 and h[0].isupper() and h[-1].isdigit()), None)
        if bc is None:
            continue
        m = re.fullmatch(r"(T[iz]?[0-9]+)(.+)", ws.title)
        package = m.group(2) if m else ws.title
        balls = {r[bc] for r in rows[i + 1:] if len(r) > bc and len(r) > bn + 1 and r[bn + 1] and r[bc]}
        if balls and all(GRID.fullmatch(b) for b in balls):
            out[package] = balls
    return ("Efinix", family), out


def main():
    args = sys.argv[1:]
    out_path, files, mode, min_devices = args[0], [], None, 2
    it = iter(args[1:])
    for a in it:
        if a == "--min-devices":
            min_devices = int(next(it))
        elif a in ("--lattice", "--amd", "--altera", "--gowin", "--efinix"):
            mode = a
        else:
            files.append((mode, a))
    seen = {}  # (vendor, family, package) -> (balls, first file, count)
    for mode, f in files:
        key, pkgs = {"--lattice": read_lattice, "--amd": read_amd, "--altera": read_altera, "--gowin": read_gowin, "--efinix": read_efinix}[mode](f)
        for name, balls in pkgs.items():
            k = key + (name,)
            if k in seen and seen[k][0] != balls:
                sys.exit(f"{k}: {f} differs from {seen[k][1]}")
            first = seen[k][1] if k in seen else f
            seen[k] = (balls, first, (seen[k][2] if k in seen else 0) + 1)
    skipped = sorted(k for k, v in seen.items() if v[2] < min_devices)
    seen = {k: v for k, v in seen.items() if v[2] >= min_devices}
    lines = [
        "//! Ball layouts of BGA packages (generated by tools/gen_known.py; do not edit).",
        "//! Source: the vendors' pinout files named in doc/ball-naming-survey.adoc; every device that has a",
        "//! package gives the same ball set. `o` = ball, `.` = no ball; column 1 first.",
        "use crate::vendor::Vendor;",
        "",
        "pub struct Known {",
        "    pub vendor: Vendor,",
        "    pub family: &'static str,",
        "    pub package: &'static str,",
        "    /// Devices (pinout files) the layout was read from.",
        "    pub devices: usize,",
        "    pub rows: &'static [(&'static str, &'static str)],",
        "}",
        "",
        "pub const KNOWN: &[Known] = &[",
    ]
    for (vendor, family, name) in sorted(seen, key=lambda k: (k[0], len(seen[k][0]), k[2])):
        balls, _, n = seen[(vendor, family, name)]
        split = [re.fullmatch(r"([A-Z]+)([0-9]+)", b).groups() for b in balls]
        pos = [SEQ.index(r) for r, _ in split]
        ncol = max(int(c) for _, c in split)
        lines.append(f'    Known {{ vendor: Vendor::{vendor.capitalize()}, family: "{family}", package: "{name}", devices: {n}, rows: &[')
        for p in range(min(pos), max(pos) + 1):
            r = SEQ[p]
            s = "".join("o" if f"{r}{c}" in balls else "." for c in range(1, ncol + 1))
            lines.append(f'        ("{r}", "{s}"),')
        lines.append("    ] },")
    lines.append("];")
    open(out_path, "w").write("\n".join(lines) + "\n")
    for (vendor, family, name), (balls, f, n) in sorted(seen.items()):
        print(f"{vendor} {family} {name}: {len(balls)} balls, {n} file(s)")
    for k in skipped:
        print(f"skipped (fewer than {min_devices} device files): {' '.join(k)}")


main()
