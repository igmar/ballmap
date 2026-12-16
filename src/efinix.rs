//! Reader for Efinix pinout workbooks (`t20_pinout-v3.5.xlsx`): one device per file, one sheet per package named by
//! the device and the package (`T20F256`, `T20Q144`, `T20W80`), then `Revision History`.
//!
//! A package sheet: two rows of title (`(c) 2020`, a version), then the header row `Bank Number | Pin Name(s) |
//! Configuration Function(s) | ...optional columns (MIPI Channels, DDR Interface, LVDS TX/RX Pairs, DDIO, Clock
//! Region)... | FBGA256` and one row per pin, the last column being the ball (or the pin number of a leaded
//! package: `LQFP144`). To the right of the table a colour legend sits in the same rows; it is not read.
use crate::pinout::{Package, PackageInfo, PkgBall};
use crate::sheets::Sheet;
use crate::vendor::Vendor;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

/// The columns of a package sheet.
struct Cols {
    header: usize,
    bank: usize,
    name: usize,
    ball: usize,
    config: Option<usize>,
}

/// The header row of a package sheet: `Bank Number | Pin Name...` (the Trion sheets start at column 0; the Titanium and
/// Topaz sheets have a numbering column in front, so `Bank Number` is in column 1) and the ball column: the first
/// header cell after it that starts with capitals and ends in digits (`FBGA256`, `WLCSP64`, `LQFP144`).
fn cols_of(s: &Sheet) -> Option<Cols> {
    for (header, r) in s.rows.iter().enumerate().take(6) {
        let Some(bank) = r.iter().position(|c| c == "Bank Number") else { continue };
        if !r.get(bank + 1).is_some_and(|c| c.starts_with("Pin Name")) {
            continue;
        }
        let ball = r.iter().skip(bank + 2).position(|h| h.len() >= 4 && h.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && h.chars().last().is_some_and(|c| c.is_ascii_digit()))? + bank + 2;
        let config = r.iter().position(|h| h.starts_with("Configuration"));
        return Some(Cols { header, bank, name: bank + 1, ball, config });
    }
    None
}

/// `T20F256` -> (`T20`, `F256`); the device is `T`, an optional `i` or `z`, and digits.
fn split_sheet_name(name: &str) -> Option<(&str, &str)> {
    let b = name.as_bytes();
    let mut i = 1;
    if b.first() != Some(&b'T') {
        return None;
    }
    if matches!(b.get(i), Some(b'i' | b'z')) {
        i += 1;
    }
    let digits = name[i..].chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || i + digits >= name.len() {
        return None;
    }
    Some(name.split_at(i + digits))
}

/// The package sheets: (device if the sheet name has one, package, sheet, columns). A sheet is named `T20F256` (Trion,
/// and the Titanium Ti180) or just by the package (`F256`, `W64`: most Titanium and Topaz files; the device is then in
/// the file name only). `Revision History` has no header row and is not a package.
fn package_sheets(sheets: &[Sheet]) -> Vec<(Option<&str>, &str, &Sheet, Cols)> {
    sheets
        .iter()
        .filter_map(|s| {
            let cols = cols_of(s)?;
            Some(match split_sheet_name(&s.name) {
                Some((d, p)) => (Some(d), p, s, cols),
                None => (None, s.name.as_str(), s, cols),
            })
        })
        .collect()
}

pub fn is_efinix_sheets(sheets: &[Sheet]) -> bool {
    !package_sheets(sheets).is_empty()
}

/// (row, ball) of the rows that have both a pin name and a ball.
fn pins<'a>(s: &'a Sheet, c: &'a Cols) -> impl Iterator<Item = (&'a Vec<String>, &'a str)> {
    s.rows[c.header + 1..].iter().filter_map(move |r| {
        let name = r.get(c.name).map(String::as_str).unwrap_or("");
        let ball = r.get(c.ball).map(String::as_str).unwrap_or("");
        (!name.is_empty() && !ball.is_empty()).then_some((r, ball))
    })
}

pub fn list_efinix_sheets(sheets: &[Sheet]) -> Result<Vec<PackageInfo>> {
    let mut out = vec![];
    for (_, package, s, c) in package_sheets(sheets) {
        let balls: Vec<&str> = pins(s, &c).map(|(_, b)| b).collect();
        out.push(PackageInfo::from_balls(package.to_string(), balls.iter().copied()));
    }
    if out.is_empty() {
        bail!("Efinix workbook: no package sheets found");
    }
    Ok(out)
}

pub fn read_efinix_sheets(sheets: &[Sheet], package: &str) -> Result<Package> {
    let all = package_sheets(sheets);
    let Some((device, _, s, c)) = all.iter().find(|(_, p, _, _)| *p == package) else {
        let known: Vec<&str> = all.iter().map(|(_, p, _, _)| *p).collect();
        bail!("unknown package {package:?}; the workbook has {}", known.join(", "));
    };
    let mut balls = BTreeMap::new();
    for (r, ball) in pins(s, c) {
        let bank = match r.get(c.bank).map(String::as_str).unwrap_or("") {
            "" | "-" => "-".to_string(),
            b => b.strip_prefix("BANK").unwrap_or(b).to_string(),
        };
        let pb = PkgBall { function: r[c.name].clone(), bank, dual: c.config.and_then(|i| r.get(i)).cloned().unwrap_or_default() };
        if balls.insert(ball.to_string(), pb).is_some() {
            bail!("Efinix workbook: ball {ball} appears twice in package {package}");
        }
    }
    if balls.is_empty() {
        bail!("Efinix workbook: package {package} has no balls");
    }
    Ok(Package { name: package.to_string(), balls, vendor: Vendor::Efinix, device: device.map(str::to_string) })
}
