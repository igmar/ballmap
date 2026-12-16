//! Reader for AMD (Xilinx) ASCII package files, e.g. `xc7a35tftg256pkg.txt`: one device and one package per
//! file. Layout: comment lines starting with `#` (7 series; in newer files one of them is
//! `#  Device   : <device><package>`) or `--` (Zynq UltraScale+: `--  Device   : xczu3egsfvc784/xazu3egsfvc784`);
//! `Device/Package <device><package> <date>` (older files only); a header line
//! `Pin  Pin Name  Memory Byte Group  Bank  VCCAUX Group  Super Logic Region  I/O Type  No-Connect`; one line
//! per ball (the UltraScale+ files have six columns, no `VCCAUX Group` and no `No-Connect`); `Total Number of Pins, N`
//! (also `Total Number of Pins Generated, N` and, in the UltraScale+ files, `Total Number of Pins N`).
use crate::pinout::{Package, PkgBall};
use crate::vendor::Vendor;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;

/// True when the text looks like an AMD package file: its first line that is not a comment or empty is the
/// `Device/Package` line (older files) or the `Pin  Pin Name ...` header (newer files).
pub fn is_amd(text: &str) -> bool {
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !is_comment(l))
        .is_some_and(|l| l.starts_with("Device/Package") || (l.starts_with("Pin ") && l.contains("Pin Name")))
}

fn is_comment(l: &str) -> bool {
    l.starts_with('#') || l.starts_with("--")
}

/// The package codes the AMD files use, as they have been seen: the letters before the pin count in the file name
/// (`ftg` in `xc7a35tftg256`, `sfvc` in `xczu3egsfvc784`). A device name can end in a letter that looks like part of
/// a code (`xc7z014s` + `clg400`), so the code is looked up in this list, the longest match first. A file with a code
/// that is not here is an error that says so: add the code.
const PACKAGE_CODES: &[&str] = &[
    "clg", "cpg", "cpga", "csg", "csga", "fbg", "ffg", "fgg", "fgga", "ftg", "ftgb", "sbg", // 7 series
    "sbva", "sfva", "sfvc", "ubva", "fbvb", "ffvb", "ffvc", "ffvf", // Zynq UltraScale+
];

/// Split `xc7a35tftg256` into (`xc7a35t`, `FTG256`) and `xczu3egsfvc784/xazu3egsfvc784` into (`xczu3eg`, `SFVC784`).
fn split_device_package(s: &str) -> Result<(String, String)> {
    // `xc7s50fgga484.pkg` (some Spartan-7 files) and `xczu3egsfvc784/xazu3egsfvc784` (two part names).
    let s = s.split('/').next().unwrap_or(s);
    let s = s.strip_suffix(".pkg").unwrap_or(s);
    let digits = s.chars().rev().take_while(|c| c.is_ascii_digit()).count();
    if !(3..=4).contains(&digits) || s.len() < digits + 4 {
        bail!("AMD file: cannot split {s:?} into device and package");
    }
    let before = &s[..s.len() - digits];
    for len in (2..=6).rev() {
        if before.len() > len {
            let (device, code) = before.split_at(before.len() - len);
            if PACKAGE_CODES.contains(&code) {
                return Ok((device.to_string(), format!("{}{}", code.to_uppercase(), &s[s.len() - digits..])));
            }
        }
    }
    bail!("AMD file: the package code of {s:?} is not known (the letters before the pin count); add it to PACKAGE_CODES in src/amd.rs")
}

pub fn read_amd(text: &str) -> Result<Package> {
    let mut device_package = None;
    let mut in_body = false;
    let mut total = None;
    let mut balls = BTreeMap::new();
    for (n, raw) in text.lines().enumerate() {
        let l = raw.trim_end_matches('\r');
        if is_comment(l) {
            // Newer files name the device and package in a comment: `#  Device   : xc7a12tcsg325`.
            if let Some((k, v)) = l.trim_start_matches(['#', '-']).split_once(':') {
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
            // `Total Number of Pins, 256`, `Total Number of Pins Generated, 484` or `Total Number of Pins 784`.
            let count = rest.split(|c: char| c == ',' || c.is_whitespace()).rfind(|t| !t.is_empty()).unwrap_or("");
            total = Some(count.parse::<usize>().with_context(|| format!("AMD file line {}: pin total {l:?}", n + 1))?);
        } else if in_body {
            // Columns: pin, name, memory byte group, bank, VCCAUX group, super logic region, I/O type, and a last
            // column that may hold a list with spaces ("7A50T, 7A35T"): only the first four are used.
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() < 4 {
                bail!("AMD file line {}: expected at least 4 columns, got {}: {l:?}", n + 1, f.len());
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

#[cfg(test)]
mod tests {
    use super::split_device_package;

    #[test]
    fn device_and_package_are_split_by_the_known_codes() {
        let ok = |s: &str| split_device_package(s).unwrap();
        assert_eq!(ok("xc7a35tftg256"), ("xc7a35t".into(), "FTG256".into()));
        assert_eq!(ok("xc7k160tfbg676"), ("xc7k160t".into(), "FBG676".into()));
        // A device name that ends in a letter that could belong to the code: `s` of the Zynq-7000S, `g` of `eg`.
        assert_eq!(ok("xc7z014sclg400"), ("xc7z014s".into(), "CLG400".into()));
        assert_eq!(ok("xczu3egsfvc784/xazu3egsfvc784"), ("xczu3eg".into(), "SFVC784".into()));
        assert_eq!(ok("xc7s50fgga484.pkg"), ("xc7s50".into(), "FGGA484".into()));
        assert_eq!(ok("xc7s6cpga196"), ("xc7s6".into(), "CPGA196".into()));
        let e = split_device_package("xc9x1qqzz256").unwrap_err().to_string();
        assert!(e.contains("not known") && e.contains("PACKAGE_CODES"), "{e}");
    }
}
