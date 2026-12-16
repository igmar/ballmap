//! Reader for the Lattice pinout CSV (PAD, function, bank, dual function, ..., one ball column per package).
use anyhow::{bail, Context, Result};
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
}

/// Fixed leading columns before the per-package ball columns.
const FIXED: usize = 7;

pub fn read_pinout(text: &str, package: &str) -> Result<Package> {
    let body: String = text
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with('#') && !t.starts_with("\"#") && !t.trim_matches(',').is_empty()
        })
        .collect::<Vec<_>>()
        .join("\n");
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
    Ok(Package { name: package.to_string(), balls })
}
