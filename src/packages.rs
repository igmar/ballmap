//! Built-in knowledge of package ball layouts (which grid positions carry a ball). The table is in
//! `known.rs`, generated from the vendor pinout files by `tools/gen_known.py`.
use crate::known::{Known, KNOWN};
use crate::pinout::Package;
use crate::vendor::Vendor;
use std::collections::BTreeSet;

/// The known layout of a package name for a vendor, if there is one. A package name is not unique across
/// vendors or families; the table says which family each layout was read from, and
/// `doc/ball-naming-survey.adoc` gives the evidence and its limits.
pub fn find(vendor: Vendor, package: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.vendor == vendor && k.package == package)
}

/// Every known layout of a vendor with this package name: a name can occur in several families (Efinix F256 is a
/// Trion, a Titanium and a Topaz package).
pub fn find_all(vendor: Vendor, package: &str) -> Vec<&'static Known> {
    KNOWN.iter().filter(|k| k.vendor == vendor && k.package == package).collect()
}

/// Every known layout with this package name (any vendor).
pub fn find_named(package: &str) -> Vec<&'static Known> {
    KNOWN.iter().filter(|k| k.package == package).collect()
}

/// The ball names of a known layout.
pub fn balls(k: &Known) -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    for (row, cols) in k.rows {
        for (i, c) in cols.chars().enumerate() {
            if c == 'o' {
                s.insert(format!("{row}{}", i + 1));
            }
        }
    }
    s
}

/// Number of grid positions without a ball.
pub fn empty_positions(k: &Known) -> usize {
    k.rows.iter().map(|(_, c)| c.chars().filter(|&x| x == '.').count()).sum()
}

/// `None` when the package read from the pinout file has exactly the known ball set; otherwise a sentence
/// that says how it differs.
pub fn compare(pkg: &Package) -> Option<String> {
    let all = find_all(pkg.vendor, &pkg.name);
    let first = all.first()?;
    let got: BTreeSet<String> = pkg.balls.keys().cloned().collect();
    if all.iter().any(|k| balls(k) == got) {
        return None;
    }
    let want = balls(first);
    let extra: Vec<&String> = got.difference(&want).take(5).collect();
    let missing: Vec<&String> = want.difference(&got).take(5).collect();
    let others = if all.len() > 1 { format!(" (and {} more known family layouts, none equal)", all.len() - 1) } else { String::new() };
    Some(format!(
        "package {} in this file has {} balls, the known {} {} layout has {}{others}; in the file only: {:?}; in the known layout only: {:?}",
        pkg.name,
        got.len(),
        first.vendor.name(),
        first.family,
        want.len(),
        extra,
        missing
    ))
}

/// The layout as text: a header line, then one line per row, `o` for a ball and `.` for none.
pub fn grid_text(k: &Known) -> String {
    let ncol = k.rows.first().map(|(_, c)| c.len()).unwrap_or(0);
    let mut s = format!(
        "{} {} {}: {} balls, {} empty positions, {} rows x {} columns\n",
        k.vendor.name(),
        k.family,
        k.package,
        balls(k).len(),
        empty_positions(k),
        k.rows.len(),
        ncol
    );
    s += &format!("{:>4} {}\n", "", (1..=ncol).map(|c| (c % 10).to_string()).collect::<String>());
    for (r, c) in k.rows {
        s += &format!("{r:>4} {c}\n");
    }
    s
}
