//! Reader for AMD (Xilinx) ASCII package files, e.g. `xc7a35tftg256pkg.txt`: one device and one package per
//! file. Layout: comment lines starting with `#` (in newer files one of them is `#  Device   : <device><package>`);
//! `Device/Package <device><package> <date>` (older files only); a header line
//! `Pin  Pin Name  Memory Byte Group  Bank  VCCAUX Group  Super Logic Region  I/O Type  No-Connect`; one line
//! per ball; `Total Number of Pins, N`.
use crate::pinout::{Package, PkgBall};
use crate::vendor::Vendor;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// True when the text looks like an AMD package file: its first line that is not a comment or empty is the
/// `Device/Package` line (older files) or the `Pin  Pin Name ...` header (newer files).
pub fn is_amd(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with('#'))
        .is_some_and(|l| l.starts_with("Device/Package") || (l.starts_with("Pin ") && l.contains("Pin Name")))
}

/// Split `xc7a35tftg256` into (`xc7a35t`, `FTG256`): the package is three letters and three or four digits at the
/// end. This is the naming of the 7 series (FTG, FGG, FBG, CSG, CPG, FFG ...); the UltraScale families use
/// longer package names and are not read yet.
fn split_device_package(s: &str) -> Result<(String, String)> {
    let digits = s.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    if !(3..=4).contains(&digits) || s.len() < digits + 4 {
        bail!("AMD file: cannot split {s:?} into device and package (only 7-series names are read)");
    }
    let split = s.len() - digits - 3;
    let (device, package) = s.split_at(split);
    if !package[..3].chars().all(|c| c.is_ascii_alphabetic()) {
        bail!("AMD file: cannot split {s:?} into device and package (only 7-series names are read)");
    }
    Ok((device.to_string(), package.to_uppercase()))
}

pub fn read_amd(text: &str) -> Result<Package> {
    let mut device_package = None;
    let mut in_body = false;
    let mut total = None;
    let mut balls = BTreeMap::new();
    for (n, raw) in text.lines().enumerate() {
        let l = raw.trim_end_matches('\r');
        if l.starts_with('#') {
            // Newer files name the device and package in a comment: `#  Device   : xc7a12tcsg325`.
            if let Some((k, v)) = l.trim_start_matches('#').split_once(':') {
                if k.trim() == "Device" && device_package.is_none() {
                    device_package = v.split_whitespace().next().map(str::to_string);
                }
            }
            continue;
        }
        if l.trim().is_empty() {
            continue;
        }
        if let Some(rest) = l.strip_prefix("Device/Package") {
            device_package = rest.split_whitespace().next().map(str::to_string);
        } else if l.starts_with("Pin ") && l.contains("Pin Name") {
            in_body = true;
        } else if let Some(rest) = l.strip_prefix("Total Number of Pins") {
            // `Total Number of Pins, 256` or, in some files, `Total Number of Pins Generated, 484`.
            let count = rest.split_once(',').map(|(_, c)| c.trim()).unwrap_or("");
            total = Some(count.parse::<usize>().with_context(|| format!("AMD file line {}: pin total {l:?}", n + 1))?);
        } else if in_body {
            // Columns: pin, name, memory byte group, bank, VCCAUX group, super logic region, I/O type, and a last
            // column that may hold a list with spaces ("7A50T, 7A35T"): only the first four are used.
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() < 7 {
                bail!("AMD file line {}: expected at least 7 columns, got {}: {l:?}", n + 1, f.len());
            }
            let bank = match f[3] {
                "NA" => "-".to_string(),
                b => b.to_string(),
            };
            let pb = PkgBall { function: f[1].to_string(), bank, dual: String::new() };
            if balls.insert(f[0].to_string(), pb).is_some() {
                bail!("AMD file line {}: ball {} appears twice", n + 1, f[0]);
            }
        }
    }
    let dp = device_package.context("AMD file: no `Device/Package` line")?;
    let (device, package) = split_device_package(&dp)?;
    if !in_body || balls.is_empty() {
        bail!("AMD file {dp}: no ball lines after the `Pin  Pin Name ...` header");
    }
    if let Some(t) = total {
        if t != balls.len() {
            bail!("AMD file {dp}: the file says {t} pins but lists {}", balls.len());
        }
    }
    Ok(Package { name: package, balls, vendor: Vendor::Amd, device: Some(device) })
}
