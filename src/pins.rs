//! Reader for the pin list: CSV `ball,net`.
use crate::pinout::Package;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

/// Net per ball; empty string = unused.
pub fn read_pins(text: &str, pkg: &Package) -> Result<BTreeMap<String, String>> {
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes());
    let h = rdr.headers()?.clone();
    if h.get(0).map(str::trim) != Some("ball") {
        bail!("pin list: header line must be `ball,net`");
    }
    let mut out = BTreeMap::new();
    for (n, rec) in rdr.records().enumerate() {
        let rec = rec?;
        let ball = rec.get(0).unwrap_or("").trim();
        if ball.is_empty() {
            continue;
        }
        let net = rec.get(1).unwrap_or("").trim();
        let net = if net == "-" { "" } else { net };
        if !pkg.balls.contains_key(ball) {
            bail!("pin list line {}: ball {ball} is not in package {}", n + 2, pkg.name);
        }
        if out.insert(ball.to_string(), net.to_string()).is_some() {
            bail!("pin list line {}: ball {ball} appears twice", n + 2);
        }
    }
    let missing: Vec<&String> = pkg.balls.keys().filter(|b| !out.contains_key(*b)).collect();
    if !missing.is_empty() {
        let first = missing.iter().take(5).map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        bail!("pin list lacks {} ball(s) of package {}: {first}...", missing.len(), pkg.name);
    }
    Ok(out)
}
