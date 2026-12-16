//! The built-in package layouts (src/known.rs): consistency, and agreement with the vendor file.
use ballmap::{packages, pinout};

fn lattice() -> String {
    let path = std::env::var("BALLMAP_PINOUT")
        .unwrap_or_else(|_| format!("{}/projects/msxdoc/fpga/lattice/ecp5/ecp5u85pinout.csv", std::env::var("HOME").unwrap_or_default()));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("Lattice pinout {path} unreadable ({e}); set BALLMAP_PINOUT"))
}

#[test]
fn counts_of_the_known_packages() {
    let want = [("CABGA256", 256, 0), ("CSFBGA285", 285, 39), ("CABGA381", 381, 19), ("CABGA554", 554, 122), ("CABGA756", 756, 268)];
    for (name, balls, empty) in want {
        let k = packages::find(name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!(packages::balls(k).len(), balls, "{name} balls");
        assert_eq!(packages::empty_positions(k), empty, "{name} empty positions");
        assert!(k.rows.iter().all(|(_, c)| c.len() == k.rows[0].1.len()), "{name}: rows of different length");
    }
    assert!(packages::find("TQFP144").is_none());
}

#[test]
fn cabga554_has_two_empty_rows_and_channels() {
    let k = packages::find("CABGA554").unwrap();
    assert_eq!(k.rows.len(), 26);
    let row = |r: &str| k.rows.iter().find(|(n, _)| *n == r).unwrap().1;
    assert!(row("G").chars().all(|c| c == '.') && row("Y").chars().all(|c| c == '.'));
    assert!(row("AC").chars().all(|c| c == 'o'));
    // Columns 7 is an empty channel in rows B to E.
    for r in ["B", "C", "D", "E"] {
        assert_eq!(row(r).chars().nth(6), Some('.'), "row {r}");
    }
}

#[test]
fn every_known_package_matches_the_lattice_file() {
    let text = lattice();
    for info in pinout::list_packages(&text).unwrap() {
        let name = info.name;
        if let Some(_k) = packages::find(&name) {
            let pkg = pinout::read_pinout(&text, &name).unwrap();
            assert_eq!(packages::compare(&pkg), None, "{name}");
        }
    }
}

#[test]
fn planted_missing_and_extra_ball_are_named() {
    let text = lattice();
    let mut pkg = pinout::read_pinout(&text, "CABGA554").unwrap();
    let pb = pkg.balls.get("A2").unwrap().clone();
    pkg.balls.remove("A2");
    pkg.balls.insert("G5".into(), pb);
    let msg = packages::compare(&pkg).expect("a changed ball set must be reported");
    assert!(msg.contains("G5") && msg.contains("A2"), "{msg}");
}
