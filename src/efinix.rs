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

/// The header row of a package sheet: `Bank Number | Pin Name...`.
fn header_of(s: &Sheet) -> Option<usize> {
    s.rows.iter().take(6).position(|r| r.first().is_some_and(|c| c == "Bank Number") && r.get(1).is_some_and(|c| c.starts_with("Pin Name")))
}

/// The ball column: the first header cell that ends in digits and starts with capitals (`FBGA256`, `LQFP144`).
fn ball_col(header: &[String]) -> Option<usize> {
    header.iter().position(|h| h.len() >= 4 && h.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && h.chars().last().is_some_and(|c| c.is_ascii_digit()))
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

/// The package sheets: (device, package, sheet).
fn package_sheets(sheets: &[Sheet]) -> Vec<(&str, &str, &Sheet)> {
    sheets
        .iter()
        .filter_map(|s| {
            let (d, p) = split_sheet_name(&s.name)?;
            let hi = header_of(s)?;
            ball_col(&s.rows[hi])?;
            Some((d, p, s))
        })
        .collect()
}

pub fn is_efinix_sheets(sheets: &[Sheet]) -> bool {
    !package_sheets(sheets).is_empty()
}

fn is_grid(b: &str) -> bool {
    let i = b.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    i > 0 && b[..i].chars().all(|c| c.is_ascii_uppercase()) && b[i..].chars().all(|c| c.is_ascii_digit())
}

/// (pin name, ball) of the rows that have both.
fn pins(s: &Sheet, hi: usize, bc: usize) -> impl Iterator<Item = (&Vec<String>, &str)> {
    s.rows[hi + 1..].iter().filter_map(move |r| {
        let name = r.get(1).map(String::as_str).unwrap_or("");
        let ball = r.get(bc).map(String::as_str).unwrap_or("");
        (!name.is_empty() && !ball.is_empty()).then_some((r, ball))
    })
}

pub fn list_efinix_sheets(sheets: &[Sheet]) -> Result<Vec<PackageInfo>> {
    let mut out = vec![];
    for (_, package, s) in package_sheets(sheets) {
        let hi = header_of(s).unwrap_or(0);
        let bc = ball_col(&s.rows[hi]).unwrap_or(0);
        let balls: Vec<&str> = pins(s, hi, bc).map(|(_, b)| b).collect();
        out.push(PackageInfo { name: package.to_string(), balls: balls.len(), grid: !balls.is_empty() && balls.iter().all(|b| is_grid(b)) });
    }
    if out.is_empty() {
        bail!("Efinix workbook: no package sheets found");
    }
    Ok(out)
}

pub fn read_efinix_sheets(sheets: &[Sheet], package: &str) -> Result<Package> {
    let all = package_sheets(sheets);
    let Some((device, _, s)) = all.iter().find(|(_, p, _)| *p == package) else {
        let known: Vec<&str> = all.iter().map(|(_, p, _)| *p).collect();
        bail!("unknown package {package:?}; the workbook has {}", known.join(", "));
    };
    let hi = header_of(s).unwrap_or(0);
    let bc = ball_col(&s.rows[hi]).unwrap_or(0);
    let cfg = s.rows[hi].iter().position(|h| h.starts_with("Configuration"));
    let mut balls = BTreeMap::new();
    for (r, ball) in pins(s, hi, bc) {
        let bank = match r.first().map(String::as_str).unwrap_or("") {
            "" | "-" => "-".to_string(),
            b => b.strip_prefix("BANK").unwrap_or(b).to_string(),
        };
        let pb = PkgBall { function: r[1].clone(), bank, dual: cfg.and_then(|c| r.get(c)).cloned().unwrap_or_default() };
        if balls.insert(ball.to_string(), pb).is_some() {
            bail!("Efinix workbook: ball {ball} appears twice in package {package} ({device})");
        }
    }
    if balls.is_empty() {
        bail!("Efinix workbook: package {package} has no balls");
    }
    Ok(Package { name: package.to_string(), balls, vendor: Vendor::Efinix, device: Some(device.to_string()) })
}
