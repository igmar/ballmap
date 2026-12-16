//! Reader for the Lattice pinout CSV (PAD, function, bank, dual function, ..., one ball column per package).
use anyhow::{bail, Context, Result};
use crate::vendor::Vendor;
use std::collections::BTreeMap;

/// One ball of the chosen package with its package function.
#[derive(Debug, Clone, PartialEq)]
pub struct PkgBall {
    pub function: String,
    pub bank: String,
    pub dual: String,
}

/// Balls of one package, keyed by ball name.
#[derive(Debug)]
pub struct Package {
    pub name: String,
    pub balls: BTreeMap<String, PkgBall>,
    pub vendor: Vendor,
    /// The device, when the file is for one device and package (AMD); `None` for a multi-package file.
    pub device: Option<String>,
}

/// Fixed leading columns before the per-package ball columns.
const FIXED: usize = 7;

/// The text of the file without comment lines, empty lines and lines that hold only commas.
fn body_of(text: &str) -> String {
    text
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#') && !t.starts_with("\"#") && !t.trim_matches(',').is_empty()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// One package column of a pinout file.
#[derive(Debug, Clone, PartialEq)]
pub struct PackageInfo {
    pub name: String,
    pub balls: usize,
    /// Every ball name is row letters followed by a column number, so it can be drawn as a ball grid.
    pub grid: bool,
}

fn is_grid_name(b: &str) -> bool {
    let i = b.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    i > 0 && b[..i].chars().all(|c| c.is_ascii_uppercase()) && b[i..].chars().all(|c| c.is_ascii_digit())
}

/// The packages the file offers, in column order.
pub fn list_packages(text: &str) -> Result<Vec<PackageInfo>> {
    let body = body_of(text);
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(body.as_bytes());
    let header = rdr.headers().context("pinout: no header line")?.clone();
    if header.get(0) != Some("PAD") {
        bail!("pinout: header must start with PAD, got {:?}", header.get(0));
    }
    let mut counts = vec![0usize; header.len()];
    let mut grid = vec![true; header.len()];
    for rec in rdr.records() {
        let rec = rec?;
        for (c, n) in counts.iter_mut().enumerate().skip(FIXED) {
            let b = rec.get(c).unwrap_or("-").trim();
            if !b.is_empty() && b != "-" {
                *n += 1;
                grid[c] &= is_grid_name(b);
            }
        }
    }
    Ok(header
        .iter()
        .enumerate()
        .skip(FIXED)
        .map(|(c, h)| PackageInfo { name: h.to_string(), balls: counts[c], grid: grid[c] && counts[c] > 0 })
        .collect())
}

pub fn read_pinout(text: &str, package: &str) -> Result<Package> {
    let body = body_of(text);
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(body.as_bytes());
    let header = rdr.headers().context("pinout: no header line")?.clone();
    if header.get(0) != Some("PAD") {
        bail!("pinout: header must start with PAD, got {:?}", header.get(0));
    }
    let col = header
        .iter()
        .enumerate()
        .skip(FIXED)
        .find(|(_, h)| *h == package)
        .map(|(i, _)| i);
    let Some(col) = col else {
        let known: Vec<&str> = header.iter().skip(FIXED).collect();
        bail!("unknown package {package:?}; the file has {}", known.join(", "));
    };
    let mut balls = BTreeMap::new();
    for (n, rec) in rdr.records().enumerate() {
        let rec = rec?;
        let ball = rec.get(col).unwrap_or("-").trim();
        if ball.is_empty() || ball == "-" {
            continue;
        }
        let pb = PkgBall {
            function: rec.get(1).unwrap_or("").trim().to_string(),
            bank: rec.get(2).unwrap_or("").trim().to_string(),
            dual: rec.get(3).unwrap_or("").trim().to_string(),
        };
        if balls.insert(ball.to_string(), pb).is_some() {
            bail!("pinout: ball {ball} appears twice in package {package} (data row {})", n + 1);
        }
    }
    Ok(Package { name: package.to_string(), balls, vendor: Vendor::Lattice, device: None })
}

/// Read a pinout file of any supported vendor. A Lattice file has many packages and needs `package`; an AMD
/// file is for one package, which `package` may name (it must then be that one).
pub fn read_any(text: &str, package: Option<&str>) -> Result<Package> {
    if crate::amd::is_amd(text) {
        let pkg = crate::amd::read_amd(text)?;
        if let Some(p) = package {
            if p != pkg.name {
                bail!("this AMD file is for package {} ({}), not {p:?}", pkg.name, pkg.device.as_deref().unwrap_or("?"));
            }
        }
        Ok(pkg)
    } else {
        let p = package.context("--package is required for this file (--list-packages shows the names in it)")?;
        read_pinout(text, p)
    }
}

/// The packages of a pinout file of any supported vendor.
pub fn list_any(text: &str) -> Result<Vec<PackageInfo>> {
    if crate::amd::is_amd(text) {
        let pkg = crate::amd::read_amd(text)?;
        let grid = pkg.balls.keys().all(|b| is_grid_name(b));
        Ok(vec![PackageInfo { name: pkg.name, balls: pkg.balls.len(), grid }])
    } else {
        list_packages(text)
    }
}
