//! Reader for Gowin pinout workbooks (`UGxxx_GW1N-9 Pinout.xlsx`): one device per file; the `Pin List` sheet has a
//! row per pad (`Pin Name`, `Function`, `BANK`, `Configuration Function`, `Differential Pair`, then `LVDS` and
//! `X16` in the larger devices; the GW2A and GW2AR files add a `DQS` column after `Function`) and a column per
//! package. The columns are found by their header names. Packages are the columns after those (`QN48`, `MG196`,
//! `UG256`, `PG256`, `CS30`, ...); a header may carry a note marker (`QN60[2]`).
//!
//! Cells in a package column: the ball (or the pin number of a leaded package); empty: the pad is not bonded in
//! this package. Two spellings need care, both seen in the files:
//! * `GND[1]`: the pad is tied to ground inside the package, there is no ball (the footnote says so): skipped.
//! * `D4_R13A`: a ball with a suffix naming the pad's alternate (CS81X): the ball is the part before the `_`.
//!
//! A ball that two pads share (CS81X `E5`) is one ball whose function is both pad names, joined with ` & `.
use crate::pinout::{Package, PackageInfo, PkgBall};
use crate::sheets::Sheet;
use crate::vendor::Vendor;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

/// The sheet with the pin table: called `Pin List`, header row `Pin Name | Function | BANK | ...`.
fn pin_sheet(sheets: &[Sheet]) -> Option<&Sheet> {
    sheets.iter().find(|s| {
        s.name == "Pin List"
            && s.rows.iter().take(4).any(|r| r.first().is_some_and(|c| c == "Pin Name") && r.get(1).is_some_and(|c| c == "Function") && r.iter().any(|c| c == "BANK"))
    })
}

pub fn is_gowin_sheets(sheets: &[Sheet]) -> bool {
    pin_sheet(sheets).is_some()
}

fn header_row(s: &Sheet) -> usize {
    s.rows.iter().position(|r| r.first().is_some_and(|c| c == "Pin Name")).unwrap_or(0)
}

/// `QN60[2]` -> `QN60`.
fn strip_note(s: &str) -> &str {
    match s.find('[') {
        Some(i) => s[..i].trim_end(),
        None => s,
    }
}

/// The index of a header cell, by its text (a note marker is ignored); the bank and configuration columns.
fn col_of(header: &[String], starts: &str) -> Option<usize> {
    header.iter().position(|h| strip_note(h).starts_with(starts))
}

/// The package columns: (name, column index), after `Differential Pair`, without `LVDS` and `X16`.
fn columns(header: &[String]) -> Vec<(String, usize)> {
    let first = col_of(header, "Differential Pair").map_or(5, |i| i + 1);
    header
        .iter()
        .enumerate()
        .skip(first)
        .map(|(i, h)| (i, strip_note(h)))
        .filter(|(_, h)| !h.is_empty() && *h != "LVDS" && *h != "X16")
        .map(|(i, h)| (h.to_string(), i))
        .collect()
}

/// The ball of a cell, or `None` when the cell has no ball (empty, or the pad is grounded inside the package).
fn clean_ball(cell: &str) -> Option<String> {
    // `L7(Tie to VSS by 1 k ohm)`: a ball with a remark; the ball is what comes before the bracket.
    let c = cell.split('(').next().unwrap_or("").trim();
    let c = strip_note(c);
    if c.is_empty() || c == "GND" || c == "-" {
        return None;
    }
    let c = match c.split_once('_') {
        Some((head, _)) if is_grid(head) => head,
        _ => c,
    };
    Some(c.to_string())
}

fn is_grid(b: &str) -> bool {
    let i = b.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    i > 0 && b[..i].chars().all(|c| c.is_ascii_uppercase()) && b[i..].chars().all(|c| c.is_ascii_digit())
}

pub fn list_gowin_sheets(sheets: &[Sheet]) -> Result<Vec<PackageInfo>> {
    let Some(s) = pin_sheet(sheets) else { bail!("Gowin workbook: no `Pin List` sheet") };
    let hi = header_row(s);
    let mut out = vec![];
    for (name, col) in columns(&s.rows[hi]) {
        let mut balls: Vec<String> = s.rows[hi + 1..]
            .iter()
            .filter(|r| r.first().is_some_and(|n| !n.is_empty()))
            .filter_map(|r| r.get(col).and_then(|c| clean_ball(c)))
            .collect();
        balls.sort();
        balls.dedup();
        out.push(PackageInfo { grid: balls.iter().all(|b| is_grid(b)) && !balls.is_empty(), name, balls: balls.len() });
    }
    Ok(out)
}

pub fn read_gowin_sheets(sheets: &[Sheet], package: &str) -> Result<Package> {
    let Some(s) = pin_sheet(sheets) else { bail!("Gowin workbook: no `Pin List` sheet") };
    let hi = header_row(s);
    let cols = columns(&s.rows[hi]);
    let Some((_, col)) = cols.iter().find(|(n, _)| n == package) else {
        let known: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
        bail!("unknown package {package:?}; the file has {}", known.join(", "));
    };
    let (bank_col, config_col) = (col_of(&s.rows[hi], "BANK").unwrap_or(2), col_of(&s.rows[hi], "Configuration"));
    let mut balls: BTreeMap<String, PkgBall> = BTreeMap::new();
    for r in &s.rows[hi + 1..] {
        let name = strip_note(r.first().map(String::as_str).unwrap_or(""));
        let Some(ball) = r.get(*col).and_then(|c| clean_ball(c)) else { continue };
        if name.is_empty() {
            continue;
        }
        let bank = match r.get(bank_col).map(String::as_str).unwrap_or("") {
            "" | "N/A" => "-".to_string(),
            b => b.to_string(),
        };
        let dual = config_col.and_then(|c| r.get(c)).cloned().unwrap_or_default();
        match balls.get_mut(&ball) {
            Some(prev) => {
                // Two pads on one ball: keep both names.
                prev.function = format!("{} & {}", prev.function, name);
            }
            None => {
                balls.insert(ball, PkgBall { function: name.to_string(), bank, dual });
            }
        }
    }
    if balls.is_empty() {
        bail!("Gowin workbook: package {package} has no balls");
    }
    Ok(Package { name: package.to_string(), balls, vendor: Vendor::Gowin, device: None })
}
