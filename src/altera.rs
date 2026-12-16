//! Reader for Altera (Intel) pin-out text files, e.g. `EP4CE6.txt`: a tab-separated table of one device with a
//! column per package (or per pair of packages that share their ball names: `F256/ U256`). Layout: a title
//! block (`Pin Information for the Cyclone IV EP4CE6 Device`), a header row starting `Bank Number`, then one row per
//! pin: bank, VREFB group, pin name, optional function, configuration function, one ball cell per package column,
//! DQS columns; footnote rows at the end. The same tables come as workbooks: the Cyclone IV E `.xls` has the
//! table on its `Pin List` sheet; the MAX 10 `.xlsx` has one sheet per package, with the ball in the first column
//! (`U324 | Bank Number | VREF | Pin Name/Function | Optional Function(s) | Configuration Function | ...`).
use crate::pinout::{Package, PackageInfo, PkgBall};
use crate::sheets::Sheet;
use crate::vendor::Vendor;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// True when the text looks like an Altera pin-out file: `Pin Information for the` near the top and a header row
/// that starts with `Bank Number`.
pub fn is_altera(text: &str) -> bool {
    let head: String = text.chars().take(4000).collect();
    head.contains("Pin Information for the") && head.contains("Bank Number")
}

fn rows(text: &str) -> Result<Vec<Vec<String>>> {
    let mut rdr = csv::ReaderBuilder::new().delimiter(b'\t').quoting(true).flexible(true).has_headers(false).from_reader(text.as_bytes());
    let mut out = vec![];
    for rec in rdr.records() {
        let rec = rec.context("Altera file: not a tab-separated table")?;
        out.push(rec.iter().map(|c| c.split_whitespace().collect::<Vec<_>>().join(" ")).collect());
    }
    Ok(out)
}

/// The device from the title cell: `Pin Information for the Cyclone IV EP4CE6 Device` -> `EP4CE6`.
fn device_of(rows: &[Vec<String>]) -> Option<String> {
    let cell = rows.iter().take(4).flatten().find(|c| c.contains("Pin Information for the"))?;
    let before = cell.split(" Device").next()?;
    before.split_whitespace().last().map(str::to_string)
}

/// One package column: the package names it serves (`F256/ U256` -> F256 and U256) and its column index.
struct Col {
    names: Vec<String>,
    index: usize,
}

/// `E144 (4)` -> `E144`; `F256/ U256` -> two names.
fn package_names(header: &str) -> Vec<String> {
    let h = match header.find(" (") {
        Some(i) => &header[..i],
        None => header,
    };
    h.split('/').map(|s| s.split_whitespace().collect::<String>()).filter(|s| !s.is_empty()).collect()
}

fn columns(header: &[String]) -> Vec<Col> {
    let mut cols = vec![];
    for (i, h) in header.iter().enumerate().skip(5) {
        if h.is_empty() || h.starts_with("DQS") {
            break;
        }
        cols.push(Col { names: package_names(h), index: i });
    }
    cols
}

fn header_index(rows: &[Vec<String>]) -> Result<usize> {
    rows.iter().position(|r| r.first().is_some_and(|c| c.starts_with("Bank Number"))).context("Altera file: no `Bank Number` header row")
}

/// The function shown for a pin: the pin name, but for a plain `IO` pin its optional function (`DIFFIO_L1p`).
fn function_of(r: &[String]) -> String {
    let name = r.get(2).map(String::as_str).unwrap_or("");
    let opt = r.get(3).map(String::as_str).unwrap_or("");
    if name == "IO" && !opt.is_empty() { opt.to_string() } else { name.to_string() }
}

/// `B1` -> `1`; a blank bank (supply pins) -> `-`.
fn bank_of(r: &[String]) -> String {
    match r.first().map(String::as_str).unwrap_or("") {
        "" => "-".into(),
        b => b.strip_prefix('B').unwrap_or(b).to_string(),
    }
}

pub fn list_altera(text: &str) -> Result<Vec<PackageInfo>> {
    list_rows(&rows(text)?)
}

fn list_rows(rows: &[Vec<String>]) -> Result<Vec<PackageInfo>> {
    let hi = header_index(rows)?;
    let mut out = vec![];
    for col in columns(&rows[hi]) {
        let balls: Vec<&str> = rows[hi + 1..]
            .iter()
            .filter(|r| r.get(2).is_some_and(|n| !n.is_empty()))
            .filter_map(|r| r.get(col.index).map(String::as_str))
            .filter(|b| !b.is_empty())
            .collect();
        let grid = balls.iter().all(|b| {
            let i = b.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
            i > 0 && b[..i].chars().all(|c| c.is_ascii_uppercase()) && b[i..].chars().all(|c| c.is_ascii_digit())
        });
        for name in &col.names {
            out.push(PackageInfo { name: name.clone(), balls: balls.len(), grid });
        }
    }
    Ok(out)
}

pub fn read_altera(text: &str, package: &str) -> Result<Package> {
    read_rows(&rows(text)?, package)
}

fn read_rows(rows: &[Vec<String>], package: &str) -> Result<Package> {
    let hi = header_index(rows)?;
    let cols = columns(&rows[hi]);
    let Some(col) = cols.iter().find(|c| c.names.iter().any(|n| n == package)) else {
        let known: Vec<String> = cols.iter().flat_map(|c| c.names.clone()).collect();
        bail!("unknown package {package:?}; the file has {}", known.join(", "));
    };
    let mut balls = BTreeMap::new();
    for (n, r) in rows[hi + 1..].iter().enumerate() {
        if r.get(2).is_none_or(|name| name.is_empty()) {
            continue; // footnotes and blank rows
        }
        let ball = r.get(col.index).map(String::as_str).unwrap_or("");
        if ball.is_empty() {
            continue; // no ball in this package
        }
        let pb = PkgBall { function: function_of(r), bank: bank_of(r), dual: r.get(4).cloned().unwrap_or_default() };
        if balls.insert(ball.to_string(), pb).is_some() {
            bail!("Altera file: ball {ball} appears twice in package {package} (data row {})", n + 1);
        }
    }
    if balls.is_empty() {
        bail!("Altera file: package {package} has no balls");
    }
    Ok(Package { name: package.to_string(), balls, vendor: Vendor::Altera, device: device_of(rows) })
}

// ---- workbooks

/// The sheet that holds a whole pin table (header row starting `Bank Number`).
fn table_sheet(sheets: &[Sheet]) -> Option<&Sheet> {
    sheets.iter().find(|s| s.rows.iter().take(8).any(|r| r.first().is_some_and(|c| c.starts_with("Bank Number"))))
}

/// The per-package sheets of the MAX 10 style: the second row is `<package> | Bank Number | ...`.
fn package_sheets(sheets: &[Sheet]) -> Vec<(&str, &Sheet)> {
    sheets
        .iter()
        .filter_map(|s| {
            let r = s.rows.get(1)?;
            (r.get(1).is_some_and(|c| c.starts_with("Bank Number")) && r.first().is_some_and(|c| !c.is_empty())).then(|| (r[0].as_str(), s))
        })
        .collect()
}

/// True when the workbook looks like an Altera pin-out workbook.
pub fn is_altera_sheets(sheets: &[Sheet]) -> bool {
    let titled = sheets.iter().any(|s| s.rows.iter().take(3).flatten().any(|c| c.contains("Pin Information for")));
    titled && (table_sheet(sheets).is_some() || !package_sheets(sheets).is_empty())
}

pub fn list_altera_sheets(sheets: &[Sheet]) -> Result<Vec<PackageInfo>> {
    if let Some(t) = table_sheet(sheets) {
        return list_rows(&t.rows);
    }
    let mut out = vec![];
    for (name, s) in package_sheets(sheets) {
        let balls: Vec<&str> = s.rows[2..].iter().filter_map(|r| r.first().map(String::as_str)).filter(|b| !b.is_empty()).collect();
        let grid = balls.iter().all(|b| is_ball_name(b));
        out.push(PackageInfo { name: name.to_string(), balls: balls.len(), grid });
    }
    if out.is_empty() {
        bail!("Altera workbook: no pin table and no per-package sheets found");
    }
    Ok(out)
}

fn is_ball_name(b: &str) -> bool {
    let i = b.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    i > 0 && b[..i].chars().all(|c| c.is_ascii_uppercase()) && b[i..].chars().all(|c| c.is_ascii_digit())
}

pub fn read_altera_sheets(sheets: &[Sheet], package: &str) -> Result<Package> {
    if let Some(t) = table_sheet(sheets) {
        return read_rows(&t.rows, package);
    }
    let per = package_sheets(sheets);
    let Some((_, s)) = per.iter().find(|(n, _)| *n == package) else {
        let known: Vec<&str> = per.iter().map(|(n, _)| *n).collect();
        bail!("unknown package {package:?}; the workbook has {}", known.join(", "));
    };
    let mut balls = BTreeMap::new();
    for (n, r) in s.rows[2..].iter().enumerate() {
        let ball = r.first().map(String::as_str).unwrap_or("");
        let name = r.get(3).map(String::as_str).unwrap_or("");
        if ball.is_empty() || name.is_empty() {
            continue;
        }
        // Row layout: ball, bank, VREF group, pin name, optional function, configuration function.
        let mut row = vec![r.get(1).cloned().unwrap_or_default(), r.get(2).cloned().unwrap_or_default()];
        row.extend(r.iter().skip(3).take(3).cloned());
        // A plain IO pin with no optional function shows its dedicated Tx/Rx channel (`DIFFIO_RX_L1n`).
        if row.get(3).is_some_and(|o| o.is_empty()) {
            if let Some(ch) = r.get(6).filter(|c| !c.is_empty()) {
                row[3] = ch.clone();
            }
        }
        let pb = PkgBall { function: function_of(&row_as_table(&row)), bank: bank_of_sub(r.get(1)), dual: r.get(5).cloned().unwrap_or_default() };
        if balls.insert(ball.to_string(), pb).is_some() {
            bail!("Altera workbook: ball {ball} appears twice in package {package} (data row {})", n + 1);
        }
    }
    let device = sheets.iter().flat_map(|s| s.rows.iter().take(3).flatten()).find(|c| c.contains("Pin Information for")).map(|c| c.trim_start_matches("Pin Information for").trim().to_string());
    Ok(Package { name: package.to_string(), balls, vendor: Vendor::Altera, device })
}

/// The table layout `function_of` expects: bank, VREF, name, optional function, configuration function.
fn row_as_table(row: &[String]) -> Vec<String> {
    vec![String::new(), String::new(), row.get(2).cloned().unwrap_or_default(), row.get(3).cloned().unwrap_or_default(), row.get(4).cloned().unwrap_or_default()]
}

/// MAX 10 banks are `1A`, `1B`, `3`; a blank bank is none.
fn bank_of_sub(b: Option<&String>) -> String {
    match b.map(String::as_str).unwrap_or("") {
        "" => "-".into(),
        b => b.to_string(),
    }
}
