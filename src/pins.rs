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

/// Whether a site name is the kind of name a ball (or leaded pin) of the package has: a letters-and-number name in
/// a ball grid, a plain number in a pin ring. Other sites (`PLL_TL0`, a slice `R17C10D`) are not pins.
fn looks_like_pin(site: &str, ring: bool) -> bool {
    if ring {
        !site.is_empty() && site.chars().all(|c| c.is_ascii_digit())
    } else {
        let i = site.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
        i > 0 && site[..i].chars().all(|c| c.is_ascii_uppercase()) && site[i..].chars().all(|c| c.is_ascii_digit())
    }
}

/// The net per ball from a constraint file's assignments: every ball of the package, empty when the design does
/// not use it. A site that has the shape of a pin but is not in the package is an error (line named); other sites
/// (PLLs, slices) are skipped and counted in the warnings. A ball with two ports gets both names joined with ` & `.
pub fn from_assignments(pkg: &Package, assigns: &[crate::constraints::Assign]) -> Result<(BTreeMap<String, String>, Vec<String>)> {
    let ring = pkg.balls.keys().any(|b| !b.is_empty() && b.chars().all(|c| c.is_ascii_digit()));
    let mut out: BTreeMap<String, String> = pkg.balls.keys().map(|b| (b.clone(), String::new())).collect();
    let mut warnings = vec![];
    let mut skipped: Vec<&str> = vec![];
    for a in assigns {
        match out.get_mut(&a.site) {
            Some(net) if net.is_empty() => *net = a.net.clone(),
            Some(net) => {
                if !net.split(" & ").any(|n| n == a.net) {
                    warnings.push(format!("line {}: {} is already used by {net}; both names are shown", a.line, a.site));
                    *net = format!("{net} & {}", a.net);
                }
            }
            None if looks_like_pin(&a.site, ring) => {
                bail!("line {}: {} is placed on {}, which is not a {} of package {}", a.line, a.net, a.site, if ring { "pin" } else { "ball" }, pkg.name)
            }
            None => skipped.push(&a.site),
        }
    }
    if !skipped.is_empty() {
        let mut names: Vec<&str> = skipped.clone();
        names.sort_unstable();
        names.dedup();
        let n = skipped.len();
        warnings.push(format!(
            "{n} assignment{} to a site that is not a pin {} skipped (for example {})",
            if n == 1 { "" } else { "s" },
            if n == 1 { "was" } else { "were" },
            names.iter().take(3).copied().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok((out, warnings))
}
