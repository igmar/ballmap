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
#[derive(Debug, Clone)]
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
    /// The names are the pin numbers 1 to N of a square leaded package, so it can be drawn as a pin ring.
    pub ring: bool,
    /// Why it cannot be drawn (empty when it can).
    pub why: String,
}

impl PackageInfo {
    /// A package from its ball (or pin) names.
    pub fn from_balls<'a>(name: String, balls: impl IntoIterator<Item = &'a str>) -> PackageInfo {
        let names: Vec<&str> = balls.into_iter().collect();
        let layout = crate::cells::layout_of_names(&name, names.iter().copied());
        PackageInfo {
            balls: names.len(),
            grid: matches!(layout, Ok(crate::cells::Layout::Grid)),
            ring: matches!(layout, Ok(crate::cells::Layout::Ring { .. })),
            why: layout.err().unwrap_or_default(),
            name,
        }
    }

    /// Whether the package can be drawn.
    pub fn drawable(&self) -> bool {
        self.grid || self.ring
    }
}

/// The packages the file offers, in column order.
pub fn list_packages(text: &str) -> Result<Vec<PackageInfo>> {
    let body = body_of(text);
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(body.as_bytes());
    let header = rdr.headers().context("pinout: no header line")?.clone();
    if header.get(0) != Some("PAD") {
        bail!("pinout: header must start with PAD, got {:?}", header.get(0));
    }
    let mut names: Vec<Vec<String>> = vec![vec![]; header.len()];
    for rec in rdr.records() {
        let rec = rec?;
        for (c, v) in names.iter_mut().enumerate().skip(FIXED) {
            let b = rec.get(c).unwrap_or("-").trim();
            if !b.is_empty() && b != "-" {
                v.push(b.to_string());
            }
        }
    }
    Ok(header.iter().enumerate().skip(FIXED).map(|(c, h)| PackageInfo::from_balls(h.to_string(), names[c].iter().map(String::as_str))).collect())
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

/// Read a pinout file of any supported vendor. A Lattice or Altera file has many packages and needs `package`;
/// an AMD file is for one package, which `package` may name (it must then be that one).
pub fn read_any(text: &str, package: Option<&str>) -> Result<Package> {
    if crate::altera::is_altera(text) {
        let p = package.context("--package is required for this file (--list-packages shows the names in it)")?;
        crate::altera::read_altera(text, p)
    } else if crate::amd::is_amd(text) {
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
    if crate::altera::is_altera(text) {
        crate::altera::list_altera(text)
    } else if crate::amd::is_amd(text) {
        let pkg = crate::amd::read_amd(text)?;
        Ok(vec![PackageInfo::from_balls(pkg.name.clone(), pkg.balls.keys().map(String::as_str))])
    } else {
        list_packages(text)
    }
}

/// Which vendor's file this is, from the content.
pub fn detect(text: &str) -> Vendor {
    if crate::altera::is_altera(text) {
        Vendor::Altera
    } else if crate::amd::is_amd(text) {
        Vendor::Amd
    } else {
        Vendor::Lattice
    }
}

/// Read a text file; a file that is not UTF-8 (the Altera files are ISO-8859-1) is read byte for byte as Latin-1.
pub fn read_file(path: &str) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| path.to_string())?;
    Ok(String::from_utf8(bytes.clone()).unwrap_or_else(|_| bytes.iter().map(|&b| b as char).collect()))
}

/// An input file: text, or a workbook read as sheets.
pub enum Source {
    Text(String),
    Sheets(Vec<crate::sheets::Sheet>),
}

/// Load a pinout file: `.xls`, `.xlsx`, `.xlsm` and `.ods` as workbooks, anything else as text.
pub fn load(path: &str) -> Result<Source> {
    if std::fs::read(path).is_ok_and(|b| b.starts_with(b"%PDF")) {
        bail!("{path}: a PDF is not read; use the vendor's spreadsheet or text file of the same pinout");
    }
    if crate::sheets::is_workbook_path(path) {
        Ok(Source::Sheets(crate::sheets::read_workbook(path)?))
    } else {
        Ok(Source::Text(read_file(path)?))
    }
}

pub fn detect_source(src: &Source) -> Vendor {
    match src {
        Source::Text(t) => detect(t),
        Source::Sheets(s) if crate::gowin::is_gowin_sheets(s) => Vendor::Gowin,
        Source::Sheets(s) if crate::efinix::is_efinix_sheets(s) => Vendor::Efinix,
        Source::Sheets(_) => Vendor::Altera,
    }
}

pub fn list_source(src: &Source) -> Result<Vec<PackageInfo>> {
    match src {
        Source::Text(t) => list_any(t),
        Source::Sheets(s) if crate::gowin::is_gowin_sheets(s) => crate::gowin::list_gowin_sheets(s),
        Source::Sheets(s) if crate::efinix::is_efinix_sheets(s) => crate::efinix::list_efinix_sheets(s),
        Source::Sheets(s) if crate::altera::is_altera_sheets(s) => crate::altera::list_altera_sheets(s),
        Source::Sheets(_) => bail!("this workbook is not a known pinout layout (Gowin, Efinix and Altera pinout workbooks are read)"),
    }
}

pub fn read_source(src: &Source, package: Option<&str>) -> Result<Package> {
    match src {
        Source::Text(t) => read_any(t, package),
        Source::Sheets(s) if crate::gowin::is_gowin_sheets(s) => {
            let p = package.context("--package is required for this file (--list-packages shows the names in it)")?;
            crate::gowin::read_gowin_sheets(s, p)
        }
        Source::Sheets(s) if crate::efinix::is_efinix_sheets(s) => {
            let p = package.context("--package is required for this file (--list-packages shows the names in it)")?;
            crate::efinix::read_efinix_sheets(s, p)
        }
        Source::Sheets(s) if crate::altera::is_altera_sheets(s) => {
            let p = package.context("--package is required for this file (--list-packages shows the names in it)")?;
            crate::altera::read_altera_sheets(s, p)
        }
        Source::Sheets(_) => bail!("this workbook is not a known pinout layout (Gowin, Efinix and Altera pinout workbooks are read)"),
    }
}
