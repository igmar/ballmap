//! Built-in knowledge of package ball layouts (which grid positions carry a ball). The table is in
//! `known.rs`, generated from the vendor pinout files by `tools/gen_known_ecp5.py`.
use crate::known::{Known, KNOWN};
use crate::pinout::Package;
use std::collections::BTreeSet;

/// The known layout of a package name, if there is one. The names of the known packages are the
/// Lattice ECP5 ones; see `doc/ball-naming-survey.adoc` for the evidence and its limits.
pub fn find(package: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.package == package)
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
    let k = find(&pkg.name)?;
    let want = balls(k);
    let got: BTreeSet<String> = pkg.balls.keys().cloned().collect();
    if want == got {
        return None;
    }
    let extra: Vec<&String> = got.difference(&want).take(5).collect();
    let missing: Vec<&String> = want.difference(&got).take(5).collect();
    Some(format!(
        "package {} in this file has {} balls, the known {} layout has {}; in the file only: {:?}; in the known layout only: {:?}",
        pkg.name,
        got.len(),
        k.family,
        want.len(),
        extra,
        missing
    ))
}

/// The layout as text: a header line, then one line per row, `o` for a ball and `.` for none.
pub fn grid_text(k: &Known) -> String {
    let ncol = k.rows.first().map(|(_, c)| c.len()).unwrap_or(0);
    let mut s = format!(
        "{} {}: {} balls, {} empty positions, {} rows x {} columns\n",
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
