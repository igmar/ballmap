//! Cell data: one cell per ball, plus the grid (rows x columns).
use crate::pinout::Package;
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

fn is_power(f: &str) -> bool {
    ["GND", "VCC", "VTT", "VSS"].iter().any(|p| f.starts_with(p))
}

/// Power function names are shown as the category (VCCIO0 stays, VSSx -> GND).
fn power_category(f: &str) -> String {
    if f.starts_with("VSS") { "GND".into() } else { f.to_string() }
}

/// The cells, plus warnings for nets that cannot be drawn as given.
pub fn build_cells(pkg: &Package, pins: &BTreeMap<String, String>) -> (Vec<Cell>, Vec<String>) {
    let mut warnings = vec![];
    let cells = pkg
        .balls
        .iter()
        .map(|(ball, pb)| {
            let net = pins[ball].clone();
            let f = pb.function.as_str();
            let (kind, function) = if is_power(f) {
                (Kind::Power, power_category(f))
            } else if f == "NC" {
                (Kind::Nc, f.to_string())
            } else if f == "RESERVED" {
                (Kind::Reserved, f.to_string())
            } else if net.is_empty() {
                (Kind::Unused, f.to_string())
            } else {
                (Kind::Used, f.to_string())
            };
            // NC and RESERVED balls carry no net in the drawing: say so instead of dropping it silently.
            let net = if matches!(kind, Kind::Nc | Kind::Reserved) {
                if !net.is_empty() {
                    warnings.push(format!("ball {ball} is {} in the package but the pin list gives it net {net}; the net is not drawn", function));
                }
                String::new()
            } else {
                net
            };
            if kind == Kind::Power && net.is_empty() {
                warnings.push(format!("supply ball {ball} ({f}) has no net in the pin list"));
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

/// An error when the package is not a ball grid: every ball name must be row letters followed by a column
/// number (`A2`, `AF26`). A leaded package (pins `1`, `2`, ...) is refused here.
pub fn grid_error(pkg: &Package) -> Option<String> {
    let bad = |b: &str| match split_ball(b) {
        Some((r, _)) => r.is_empty() || !r.chars().all(|c| c.is_ascii_uppercase()) || !b.chars().last().is_some_and(|c| c.is_ascii_digit()),
        None => true,
    };
    let first = pkg.balls.keys().find(|b| bad(b))?;
    Some(format!(
        "package {}: ball names are not row letters followed by a column number (first: {first:?}); only ball grids (BGA) are drawn",
        pkg.name
    ))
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
