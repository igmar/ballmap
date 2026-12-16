//! Where the tests that need the vendors' pinout files find them.
//!
//! Those files are the vendors' data and are not in this repository. The tests that read them are `#[ignore]`d,
//! so a plain `cargo test` passes on a clean clone; run them with
//!
//! ```text
//! BALLMAP_DATA=/path/to/fpga cargo test -- --include-ignored
//! ```
//!
//! `BALLMAP_DATA` is a folder with this layout (see `doc/testing.adoc`):
//!
//! ```text
//! lattice/ecp5/*.csv            Lattice ECP5 pinout CSVs
//! amd/<folder>/*.txt            AMD 7-series package files
//! altera/<folder>/*.{txt,xls,xlsx}
//! gowin/*.xlsx
//! efinix/<folder>/*.xlsx
//! ```
#![allow(dead_code)]
use std::path::PathBuf;

/// The data folder; a test that needs it fails with the instruction, never skips silently.
pub fn root() -> PathBuf {
    match std::env::var("BALLMAP_DATA") {
        Ok(p) => PathBuf::from(p),
        Err(_) => panic!("this test needs the vendors' pinout files: set BALLMAP_DATA to the folder that holds them (doc/testing.adoc)"),
    }
}

/// A file under the data folder, as text.
pub fn read(rel: &str) -> String {
    let p = root().join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{} unreadable ({e}); see doc/testing.adoc", p.display()))
}

fn with_ext(rd: std::fs::ReadDir, exts: &[&str]) -> Vec<PathBuf> {
    rd.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| exts.iter().any(|x| e == *x))).collect()
}

/// The files of a folder under the data folder with one of the extensions, sorted.
pub fn files(rel_dir: &str, exts: &[&str]) -> Vec<PathBuf> {
    let d = root().join(rel_dir);
    let rd = std::fs::read_dir(&d).unwrap_or_else(|e| panic!("{} unreadable ({e}); see doc/testing.adoc", d.display()));
    let mut v = with_ext(rd, exts);
    v.sort();
    v
}

/// The same for the sub-folders of a folder (one level: `amd/artix7`, `amd/kintex7`).
pub fn files_in_subdirs(rel_dir: &str, exts: &[&str]) -> Vec<PathBuf> {
    let d = root().join(rel_dir);
    let mut v = vec![];
    for sub in std::fs::read_dir(&d).unwrap_or_else(|e| panic!("{} unreadable ({e}); see doc/testing.adoc", d.display())).flatten() {
        if sub.path().is_dir() {
            v.extend(with_ext(std::fs::read_dir(sub.path()).unwrap(), exts));
        }
    }
    v.sort();
    assert!(!v.is_empty(), "no files under {}", d.display());
    v
}
