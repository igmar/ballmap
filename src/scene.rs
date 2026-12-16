//! The scene: one list of rectangles, hatches and text, built once and written by every output.
use crate::cells::*;
use crate::font::Font;
use crate::groups::Colouring;
use crate::vendor::Vendor;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

pub type Rgb = (u8, u8, u8);

#[derive(Debug, Clone)]
pub enum Item {
    Rect { x: f64, y: f64, w: f64, h: f64, fill: Rgb, stroke: Rgb, sw: f64 },
    Hatch { x: f64, y: f64, w: f64, h: f64, color: Rgb },
    Text { x: f64, y: f64, s: String, size: f64, bold: bool, color: Rgb, center: bool },
}

#[derive(Debug)]
pub struct Scene {
    pub w: f64,
    pub h: f64,
    pub title: String,
    pub font_family: String,
    pub items: Vec<Item>,
}

pub const NO_BALL: Rgb = (89, 89, 89);
const LINE: Rgb = (51, 51, 51);
const BLACK: Rgb = (0, 0, 0);
const WHITE: Rgb = (255, 255, 255);

const NOTES: [&str; 9] = [
    "Power and ground balls show their type; VSS is shown as GND; the I/O supply balls of all banks share one colour.",
    "Signal balls are coloured by group: nets with the same name prefix, or the groups given with --same.",
    "A signal ball strapped to a supply (e.g. CFG_1 on GND) is coloured by its function prefix.",
    "UNUSED I/O = valid FPGA I/O with no net.",
    "NO BALL is dark hatched: no physical package ball.",
    "VENDOR NC = physical ball whose package function is NC.",
    "RESERVED = ball the vendor marks RESERVED; leave open.",
    "Top view; rows and columns as in the vendor pinout.",
    "Nets are shown in full; long names are wrapped at underscores, by measured width.",
];

pub const CW: f64 = 65.0;
pub const PITCH: f64 = 68.4;
pub const X0: f64 = 70.0;
pub const Y0: f64 = 215.0;

fn fill_for(c: &Cell, group: Option<Rgb>) -> Rgb {
    match c.kind {
        Kind::Power => match c.function.as_str() {
            "GND" => (140, 140, 140),
            f if f.starts_with("VCCIO") => (242, 158, 51),
            f if f == "VCCAUX" || f == "MGTVCCAUX" || f == "VCCX" => (166, 89, 204),
            "VCC" | "VCCINT" => (219, 64, 64),
            "VCCO" => (242, 158, 51),
            _ => (204, 128, 128),
        },
        Kind::Nc => WHITE,
        Kind::Reserved => (235, 235, 235),
        Kind::Unused => (247, 247, 209),
        Kind::Used => group.unwrap_or((153, 191, 242)),
    }
}

/// Room for a text line in a cell: the cell width less the left offset (3) and a right margin (2).
pub const MAX_W: f64 = CW - 5.0;
pub const LINE_STEP: f64 = 8.0;
const MIN_SIZE: f64 = 4.0;

/// Wrap one word (no spaces) at underscores into lines no wider than `maxw` at `size`.
fn wrap_underscores(n: &str, font: &Font, size: f64, maxw: f64) -> Vec<String> {
    let mut lines = vec![];
    let mut cur = String::new();
    for p in n.split('_') {
        let t = if cur.is_empty() { p.to_string() } else { format!("{cur}_{p}") };
        if cur.is_empty() || font.width(&t, size, false) <= maxw {
            cur = t;
        } else {
            lines.push(format!("{cur}_"));
            cur = p.to_string();
        }
    }
    lines.push(cur);
    lines
}

/// Wrap a net name into lines no wider than `maxw` at `size`: at underscores, and, for a name made of several
/// words (a ball that two pads share: `IOT6B/MODE0 & IOT7B/MODE2`), at the spaces first. A line may still be
/// too wide when one piece alone is.
pub fn wrap_net(n: &str, font: &Font, size: f64, maxw: f64) -> Vec<String> {
    if !n.contains(' ') {
        return wrap_underscores(n, font, size, maxw);
    }
    let mut lines: Vec<String> = vec![];
    for word in n.split(' ') {
        for piece in wrap_underscores(word, font, size, maxw) {
            match lines.last_mut() {
                Some(last) if font.width(&format!("{last} {piece}"), size, false) <= maxw => {
                    last.push(' ');
                    last.push_str(&piece);
                }
                _ => lines.push(piece),
            }
        }
    }
    lines
}

/// The lines and font size for a net: wrapped by measured width; the font shrinks only when a piece alone
/// is too wide; an error when even the smallest size does not fit.
pub fn fit_net(n: &str, font: &Font, size: f64, maxw: f64) -> Result<(Vec<String>, f64)> {
    let mut sz = size;
    while sz >= MIN_SIZE {
        let lines = wrap_net(n, font, sz, maxw);
        if lines.iter().all(|l| font.width(l, sz, false) <= maxw) {
            return Ok((lines, sz));
        }
        sz -= 0.2;
    }
    bail!("net {n} does not fit a cell even at {MIN_SIZE} px")
}

/// Page size for a grid of `nrows` x `ncol`: (width, height, legend x).
pub fn page_for(nrows: usize, ncol: u32) -> (f64, f64, f64) {
    let lx = (X0 + ncol as f64 * PITCH + 32.0).floor();
    (lx + 568.0, Y0 + nrows as f64 * PITCH + 16.6, lx)
}

/// What differs between the board view (nets from a pin list) and the package view (the vendor's file alone).
pub struct View {
    pub vendor: Vendor,
    pub subtitle: String,
    pub notes: Vec<String>,
    /// Leave the "UNUSED I/O" legend line out when it would say 0.
    pub hide_unused: bool,
}

impl View {
    /// The board view: ball, board net, package function.
    pub fn board(package: &str) -> View {
        View {
            vendor: Vendor::Lattice,
            subtitle: format!("Package {package}, top view. Cell: ball, board net, package function."),
            notes: NOTES.iter().map(|s| s.to_string()).collect(),
            hide_unused: false,
        }
    }

    /// The same view for another vendor: its names for the core and I/O supplies in the legend.
    pub fn for_vendor(mut self, vendor: Vendor) -> View {
        self.vendor = vendor;
        self
    }

    /// The package view: ball, package function, I/O bank; coloured by bank.
    pub fn package(package: &str) -> View {
        View {
            vendor: Vendor::Lattice,
            subtitle: format!("Package {package}, top view. Cell: ball, package function, I/O bank."),
            notes: PACKAGE_NOTES.iter().map(|s| s.to_string()).collect(),
            hide_unused: true,
        }
    }
}

const PACKAGE_NOTES: [&str; 6] = [
    "Package view: drawn from the vendor's pinout file alone; no board nets.",
    "Power and ground balls show their type; VSS is shown as GND; the I/O supply balls of all banks share one colour.",
    "Other balls are coloured by I/O bank; balls with no bank are grouped as 'no bank'.",
    "NO BALL is dark hatched: no physical package ball.",
    "VENDOR NC = physical ball whose package function is NC; RESERVED = ball the vendor marks RESERVED.",
    "Top view; rows and columns as in the vendor pinout.",
];

pub fn build_scene(cells: &[Cell], col: &Colouring, title: &str, package: &str, font: &Font) -> Result<Scene> {
    build_scene_with(cells, col, title, package, font, &View::board(package))
}

pub fn build_scene_with(cells: &[Cell], col: &Colouring, title: &str, package: &str, font: &Font, view: &View) -> Result<Scene> {
    let by_ball: BTreeMap<&str, (usize, &Cell)> = cells.iter().enumerate().map(|(i, c)| (c.ball.as_str(), (i, c))).collect();
    let rows = row_labels(cells);
    let ncol = max_col(cells);
    let mut items = vec![];
    let t = |x, y, s: &str, size, bold, color, center| Item::Text { x, y, s: s.to_string(), size, bold, color, center };
    items.push(t(55.0, 48.0, title, 22.0, true, BLACK, false));
    let _ = package;
    items.push(t(55.0, 70.0, &view.subtitle, 9.0, false, BLACK, false));
    for ci in 1..=ncol {
        items.push(t(X0 + (ci - 1) as f64 * PITCH + CW / 2.0, Y0 - 14.0, &ci.to_string(), 10.0, true, BLACK, true));
    }
    let mut nob = 0;
    for (ri, r) in rows.iter().enumerate() {
        let y = Y0 + ri as f64 * PITCH;
        items.push(t(X0 - 26.0, y + CW / 2.0 + 4.0, r, 10.0, true, BLACK, true));
        for ci in 1..=ncol {
            let x = X0 + (ci - 1) as f64 * PITCH;
            let name = format!("{r}{ci}");
            let Some(&(ci_, c)) = by_ball.get(name.as_str()) else {
                nob += 1;
                items.push(Item::Rect { x, y, w: CW, h: CW, fill: NO_BALL, stroke: LINE, sw: 0.4 });
                items.push(Item::Hatch { x, y, w: CW, h: CW, color: (191, 191, 191) });
                items.push(t(x + CW / 2.0, y + CW / 2.0 + 3.0, "NO BALL", 6.5, true, WHITE, true));
                continue;
            };
            items.push(Item::Rect { x, y, w: CW, h: CW, fill: fill_for(c, col.group_of[ci_].map(|g| col.groups[g].color)), stroke: LINE, sw: 0.5 });
            items.push(t(x + 3.0, y + 9.0, &c.ball, 8.0, true, BLACK, false));
            if c.kind == Kind::Power {
                items.push(t(x + 3.0, y + 23.0, &c.function, 8.0, true, BLACK, false));
                let mut ly = y + 33.0;
                if !c.net.is_empty() && c.net != c.function {
                    let (lines, sz) = fit_net(&c.net, font, 6.6, MAX_W).map_err(|e| anyhow::anyhow!("ball {}: {e}", c.ball))?;
                    for ln in lines {
                        items.push(t(x + 3.0, ly, &ln, sz, false, BLACK, false));
                        ly += LINE_STEP;
                    }
                }
            } else {
                let mut ly = y + 19.0;
                if !c.net.is_empty() {
                    let (lines, sz) = fit_net(&c.net, font, 6.6, MAX_W).map_err(|e| anyhow::anyhow!("ball {}: {e}", c.ball))?;
                    for ln in lines {
                        items.push(t(x + 3.0, ly, &ln, sz, false, BLACK, false));
                        ly += LINE_STEP;
                    }
                }
                items.push(t(x + 3.0, y + CW - 4.0, &c.function, 6.8, false, (38, 38, 38), false));
            }
        }
    }
    // Legend: fixed kinds, then signal groups, then the notes.
    let (pw_, ph_, lx) = page_for(rows.len(), ncol);
    let mut ly = 130.0;
    items.push(t(lx, ly, "Legend", 14.0, true, BLACK, false));
    ly += 22.0;
    let pw = |f: &dyn Fn(&str) -> bool| cells.iter().filter(|c| c.kind == Kind::Power && f(&c.function)).count();
    let n = |k: Kind| cells.iter().filter(|c| c.kind == k).count();
    let mut entries: Vec<(String, usize, Rgb, bool)> = vec![("NO BALL".into(), nob, NO_BALL, true)];
    let core = |f: &str| f == "VCC" || f == "VCCINT";
    let io = |f: &str| f.starts_with("VCCIO") || f == "VCCO";
    let aux = |f: &str| f == "VCCAUX" || f == "MGTVCCAUX" || f == "VCCX";
    let other = pw(&|f| f != "GND" && !core(f) && !aux(f) && !io(f));
    for (l, k, c) in [
        ("GND".to_string(), pw(&|f| f == "GND"), (140, 140, 140)),
        (view.vendor.core_label().to_string(), pw(&core), (219, 64, 64)),
        (view.vendor.aux_label().to_string(), pw(&aux), (166, 89, 204)),
        (view.vendor.io_label().to_string(), pw(&io), (242, 158, 51)),
        ("other supply".to_string(), other, (204, 128, 128)),
    ] {
        if k > 0 {
            entries.push((l, k, c, false));
        }
    }
    for g in &col.groups {
        entries.push((g.name.clone(), g.count, g.color, false));
    }
    if !(view.hide_unused && n(Kind::Unused) == 0) {
        entries.push(("UNUSED I/O".into(), n(Kind::Unused), (247, 247, 209), false));
    }
    entries.push(("RESERVED".into(), n(Kind::Reserved), (235, 235, 235), false));
    entries.push(("VENDOR NC".into(), n(Kind::Nc), WHITE, false));
    for (label, count, fill, hatch) in entries {
        items.push(Item::Rect { x: lx, y: ly - 9.0, w: 14.0, h: 12.0, fill, stroke: LINE, sw: 0.5 });
        if hatch {
            items.push(Item::Hatch { x: lx, y: ly - 9.0, w: 14.0, h: 12.0, color: (191, 191, 191) });
        }
        items.push(t(lx + 20.0, ly, &format!("{label}: {count} balls"), 9.0, false, BLACK, false));
        ly += 19.0;
    }
    ly += 10.0;
    items.push(t(lx, ly, "Notes", 12.0, true, BLACK, false));
    ly += 18.0;
    for note in &view.notes {
        items.push(t(lx, ly, note, 8.0, false, BLACK, false));
        ly += 14.0;
    }
    // The page follows the grid and the legend; the legend may be the taller part.
    let h = ph_.max(ly + 20.0).round();
    Ok(Scene { w: pw_.round(), h, title: title.to_string(), font_family: font.family.clone(), items })
}
