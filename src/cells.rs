//! Cell data: one cell per ball, plus the grid (rows x columns).
use crate::pinout::Package;
use crate::vendor::Class;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Supply or ground; the category is the package function prefix (GND, VCC, VCCIO0, ...).
    Power,
    Nc,
    Reserved,
    Unused,
    Used,
}

impl Kind {
    pub fn code(&self) -> &'static str {
        match self {
            Kind::Power => "pwr",
            Kind::Nc => "nc",
            Kind::Reserved => "res",
            Kind::Unused => "unused",
            Kind::Used => "used",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Cell {
    pub ball: String,
    pub net: String,
    pub function: String,
    pub kind: Kind,
}

/// The cells, plus warnings for nets that cannot be drawn as given.
pub fn build_cells(pkg: &Package, pins: &BTreeMap<String, String>) -> (Vec<Cell>, Vec<String>) {
    let mut warnings = vec![];
    let what = if matches!(layout_of(pkg), Ok(Layout::Ring { .. })) { "pin" } else { "ball" };
    let cells = pkg
        .balls
        .iter()
        .map(|(ball, pb)| {
            let net = pins[ball].clone();
            let f = pb.function.as_str();
            let (kind, function) = match pkg.vendor.classify(f) {
                Class::Power(cat) => (Kind::Power, cat),
                Class::Nc => (Kind::Nc, "NC".to_string()),
                Class::Reserved => (Kind::Reserved, "RESERVED".to_string()),
                Class::Signal if net.is_empty() => (Kind::Unused, f.to_string()),
                Class::Signal => (Kind::Used, f.to_string()),
            };
            // NC and RESERVED balls carry no net in the drawing: say so instead of dropping it silently.
            let net = if matches!(kind, Kind::Nc | Kind::Reserved) {
                if !net.is_empty() {
                    warnings.push(format!("{what} {ball} is {} in the package but the pin list gives it net {net}; the net is not drawn", function));
                }
                String::new()
            } else {
                net
            };
            if kind == Kind::Power && net.is_empty() {
                warnings.push(format!("supply {what} {ball} ({f}) has no net in the pin list"));
            }
            Cell { ball: ball.clone(), net, function, kind }
        })
        .collect();
    (cells, warnings)
}

/// Split a ball name into (row letters, column number).
pub fn split_ball(b: &str) -> Option<(String, u32)> {
    let i = b.find(|c: char| c.is_ascii_digit())?;
    Some((b[..i].to_string(), b[i..].parse().ok()?))
}

/// Row letters in the JEDEC order (no I, O, Q, S, X, Z): A..H, J..N, P, R, T..W, Y, AA..AY, BA..
pub fn row_sequence() -> Vec<String> {
    const L: &str = "ABCDEFGHJKLMNPRTUVWY";
    let mut v: Vec<String> = L.chars().map(String::from).collect();
    for a in L.chars() {
        for b in L.chars() {
            v.push(format!("{a}{b}"));
        }
    }
    v
}

/// Every row of the package grid, from the first to the last row that has a ball, empty rows
/// (G and Y of the CABGA554) included. A ball row outside the JEDEC letters falls back to the rows with balls.
pub fn row_labels(cells: &[Cell]) -> Vec<String> {
    let mut used: Vec<String> = cells.iter().filter_map(|c| split_ball(&c.ball)).map(|(r, _)| r).collect();
    used.sort_by(|a, b| (a.len(), a).cmp(&(b.len(), b)));
    used.dedup();
    let seq = row_sequence();
    let pos: Option<Vec<usize>> = used.iter().map(|r| seq.iter().position(|x| x == r)).collect();
    match pos {
        Some(p) if !p.is_empty() => seq[*p.iter().min().unwrap()..=*p.iter().max().unwrap()].to_vec(),
        _ => used,
    }
}

pub fn max_col(cells: &[Cell]) -> u32 {
    cells.iter().filter_map(|c| split_ball(&c.ball)).map(|(_, c)| c).max().unwrap_or(0)
}

/// Number of grid positions without a ball.
pub fn no_ball_count(cells: &[Cell]) -> usize {
    row_labels(cells).len() * max_col(cells) as usize - cells.len()
}

pub fn cells_csv(cells: &[Cell]) -> String {
    let mut s = String::from("ball,net,function,kind\n");
    for c in cells {
        s += &format!("{},{},{},{}\n", c.ball, c.net, c.function, c.kind.code());
    }
    s
}

/// How a package is drawn: a grid of balls, or a ring of pins round a square body (QFP, QFN, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Grid,
    /// Pins numbered 1 to 4 x `per_side`, counter-clockwise from the top of the left side.
    Ring { per_side: usize },
}

fn is_grid_ball(b: &str) -> bool {
    match split_ball(b) {
        Some((r, _)) => !r.is_empty() && r.chars().all(|c| c.is_ascii_uppercase()) && b.chars().last().is_some_and(|c| c.is_ascii_digit()),
        None => false,
    }
}

/// A leaded package's pin ring: the pins on the top and bottom sides (`across`), on the left and right sides (`down`),
/// the number of pins, and the exposed pad when the names list one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingShape {
    pub across: usize,
    pub down: usize,
    pub pins: usize,
    pub pad: Option<String>,
}

/// Names that are an exposed pad (the thermal pad of a QFN), not a numbered pin.
fn is_pad_name(n: &str) -> bool {
    matches!(n.to_ascii_uppercase().as_str(), "EP" | "EPAD" | "E-PAD" | "PAD" | "TAB" | "GND_PAD" | "GNDPAD" | "EXPOSED_PAD" | "THERMAL_PAD")
}

/// The pin ring of a leaded package from its names, or `Ok(None)` when the names are a ball grid. The names are the
/// pin numbers 1 to N, N the pins of a square package (a multiple of 4, at least 8), or 2 x (across + down) when the
/// sides are given (`sides`: the pins on the top and bottom, and on the left and right). A QFN's exposed pad may be
/// listed too: as a name like `EP`, or as pin N + 1 when the pins 1 to N + 1 are one more than a multiple of 4.
pub fn ring_shape_of_names<'a>(package: &str, names: impl IntoIterator<Item = &'a str>, sides: Option<(usize, usize)>) -> Result<Option<RingShape>, String> {
    let names: Vec<&str> = names.into_iter().collect();
    if names.is_empty() {
        return Err(format!("package {package}: no balls"));
    }
    if names.iter().all(|b| is_grid_ball(b)) {
        return Ok(None);
    }
    let mut pins: Vec<u32> = vec![];
    let mut pad: Option<String> = None;
    for n in &names {
        if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
            pins.push(n.parse().map_err(|_| format!("package {package}: pin number {n:?} is too large"))?);
        } else if is_pad_name(n) && pad.is_none() {
            pad = Some(n.to_string());
        } else {
            let first = names.iter().find(|b| !is_grid_ball(b) && !b.chars().all(|c| c.is_ascii_digit()) && !is_pad_name(b)).unwrap_or(&names[0]);
            return Err(format!(
                "package {package}: ball names are neither row letters followed by a column number (a ball grid) nor the pin numbers 1 to N of a leaded package (first: {first:?})"
            ));
        }
    }
    pins.sort_unstable();
    pins.dedup();
    if pad.is_none() && pins.len() >= 9 && pins.len() % 4 == 1 && pins.last().copied() == Some(pins.len() as u32) && sides.is_none_or(|(a, d)| 2 * (a + d) + 1 == pins.len()) {
        // Pins 1 to N + 1, with N a multiple of 4: the last is the exposed pad.
        pad = pins.pop().map(|p| p.to_string());
    }
    let n = pins.len();
    if pins.first().copied() != Some(1) || pins.last().copied() != Some(n as u32) {
        let missing = (1..=*pins.last().unwrap_or(&0)).find(|k| !pins.contains(k)).unwrap_or(0);
        return Err(format!("package {package}: the pin numbers are not 1 to {n} (pin {missing} is missing or the numbering has gaps); a pin ring is drawn only for pins 1 to N"));
    }
    match sides {
        Some((a, d)) => {
            if a < 2 || d < 2 || n != 2 * (a + d) {
                return Err(format!("package {package}: {n} pins do not fit {a} across and {d} down (2 x ({a} + {d}) = {}); the sides need at least 2 pins each", 2 * (a + d)));
            }
            Ok(Some(RingShape { across: a, down: d, pins: n, pad }))
        }
        None => {
            if !n.is_multiple_of(4) || n < 8 {
                return Err(format!("package {package}: {n} pins are not a multiple of 4 (at least 8): a square pin ring is assumed; for a rectangular package give the pins on each side (--ring-sides ACROSS,DOWN)"));
            }
            Ok(Some(RingShape { across: n / 4, down: n / 4, pins: n, pad }))
        }
    }
}

/// The layout of a package from its ball names: `Grid` when every name is row letters followed by a column
/// number (`A2`, `AF26`); `Ring` when the names are the pin numbers 1 to N of a square leaded package (144 pins are
/// 36 on each side), with or without an exposed pad; an error sentence otherwise.
pub fn layout_of_names<'a>(package: &str, names: impl IntoIterator<Item = &'a str> + Clone) -> Result<Layout, String> {
    Ok(match ring_shape_of_names(package, names, None)? {
        None => Layout::Grid,
        Some(s) => Layout::Ring { per_side: s.across },
    })
}

/// The layout of a package, or `None`'s opposite: an error sentence when it cannot be drawn.
pub fn layout_of(pkg: &Package) -> Result<Layout, String> {
    layout_of_names(&pkg.name, pkg.balls.keys().map(String::as_str))
}

/// An error sentence when the package can be drawn neither as a ball grid nor as a pin ring.
pub fn layout_error(pkg: &Package) -> Option<String> {
    layout_of(pkg).err()
}

/// The layout of cells already built (their balls are valid names).
pub fn layout_of_cells(cells: &[Cell]) -> Layout {
    layout_of_names("", cells.iter().map(|c| c.ball.as_str())).unwrap_or(Layout::Grid)
}

/// Position of pin `k` (1-based) in the ring of `across` pins on the top and bottom and `down` pins on the left and
/// right: (column, row) in a grid of across + 2 by down + 2 cells whose corners are empty. Pins go down the left
/// side, along the bottom, up the right side and back along the top (counter-clockwise seen from above), pin 1 at
/// the top of the left side.
pub fn ring_position_rect(k: usize, across: usize, down: usize) -> (usize, usize) {
    if k <= down {
        (0, k)
    } else if k <= down + across {
        (k - down, down + 1)
    } else if k <= 2 * down + across {
        (across + 1, down - (k - down - across - 1))
    } else {
        (across - (k - 2 * down - across - 1), 0)
    }
}

/// The same for a square package of `n` pins on each side.
pub fn ring_position(k: usize, n: usize) -> (usize, usize) {
    ring_position_rect(k, n, n)
}

/// The cells of the package view: no pin list. A signal ball shows its package function in the net's place
/// and its bank (`bank 7`, or empty when the file gives none) in the function's place.
pub fn package_cells(pkg: &Package) -> Vec<Cell> {
    let pins: BTreeMap<String, String> = pkg.balls.keys().map(|b| (b.clone(), String::new())).collect();
    let (cells, _) = build_cells(pkg, &pins);
    cells
        .into_iter()
        .map(|mut c| {
            if c.kind == Kind::Unused {
                let pb = &pkg.balls[&c.ball];
                let bank = match pb.bank.as_str() {
                    "" | "-" => String::new(),
                    b => format!("bank {b}"),
                };
                c.net = pb.function.clone();
                c.function = bank;
                c.kind = Kind::Used;
            }
            c
        })
        .collect()
}
