//! The package view (no pin list), the package list and the refusal of leaded packages.
use ballmap::{cells, font, groups, pinout, scene, svg};

const TINY: &str = include_str!("../examples/tiny-pinout.csv");

fn lattice() -> String {
    let path = std::env::var("BALLMAP_PINOUT")
        .unwrap_or_else(|_| format!("{}/projects/msxdoc/fpga/lattice/ecp5/ecp5u85pinout.csv", std::env::var("HOME").unwrap_or_default()));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("Lattice pinout {path} unreadable ({e}); set BALLMAP_PINOUT"))
}

#[test]
fn list_says_which_columns_are_ball_grids() {
    let l = pinout::list_packages(TINY).unwrap();
    let get = |n: &str| l.iter().find(|p| p.name == n).unwrap().clone();
    assert_eq!((get("TINY15").balls, get("TINY15").grid), (15, true));
    assert_eq!((get("TINY16").balls, get("TINY16").grid), (16, true));
    assert_eq!((get("TINYQFP").balls, get("TINYQFP").grid, get("TINYQFP").ring), (16, false, true));
}

#[test]
fn leaded_package_is_a_pin_ring_and_bad_numbering_is_named() {
    let pkg = pinout::read_pinout(TINY, "TINYQFP").unwrap();
    assert_eq!(cells::layout_of(&pkg), Ok(cells::Layout::Ring { per_side: 4 }));
    assert_eq!(cells::layout_of(&pinout::read_pinout(TINY, "TINY15").unwrap()), Ok(cells::Layout::Grid));
    // A pin missing: the numbering has a gap.
    let mut gap = pkg.clone();
    gap.balls.remove("7");
    let e = cells::layout_error(&gap).expect("a gap in the numbering must be named");
    assert!(e.contains("pin numbers are not 1 to 15") && e.contains("TINYQFP"), "{e}");
    // Fifteen pins in sequence are not a square ring.
    gap.balls.remove("16");
    gap.balls.insert("7".into(), pkg.balls["7"].clone());
    let e = cells::layout_error(&gap).expect("15 pins are not a multiple of 4");
    assert!(e.contains("not a multiple of 4"), "{e}");
    // Names that are neither.
    let mut odd = pkg.clone();
    odd.balls.insert("X-1".into(), pkg.balls["1"].clone());
    assert!(cells::layout_error(&odd).unwrap().contains("neither"));
}

#[test]
fn package_cells_show_function_and_bank() {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let cs = cells::package_cells(&pkg);
    let cell = |b: &str| cs.iter().find(|c| c.ball == b).unwrap().clone();
    let (a2, b4, a1) = (cell("A2"), cell("B4"), cell("A1"));
    assert_eq!((a2.net.as_str(), a2.function.as_str(), a2.kind.code()), ("PL2A", "bank 7", "used"));
    assert_eq!((b4.net.as_str(), b4.kind.code()), ("", "nc"));
    assert_eq!((a1.function.as_str(), a1.kind.code()), ("GND", "pwr"));
    // CCLK has bank 8 in the example file.
    assert_eq!(cell("D1").function, "bank 8");
}

#[test]
fn banks_are_groups_in_numeric_order() {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let cs = cells::package_cells(&pkg);
    let col = groups::colourise_banks(&cs);
    let names: Vec<(&str, usize)> = col.groups.iter().map(|g| (g.name.as_str(), g.count)).collect();
    assert_eq!(names, [("bank 0", 2), ("bank 3", 1), ("bank 4", 2), ("bank 7", 2), ("bank 8", 1)]);
}

#[test]
fn package_view_svg_has_banks_and_no_unused_line() {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let cs = cells::package_cells(&pkg);
    let col = groups::colourise_banks(&cs);
    let font = font::Font::system().expect("a sans-serif font");
    let sc = scene::build_scene_with(&cs, &col, "t", "TINY15", &font, &scene::View::package("TINY15")).unwrap();
    let s = svg::write_svg(&sc);
    assert!(s.contains("bank 7: 2 balls") && s.contains("package function, I/O bank"));
    assert!(!s.contains("UNUSED I/O"));
}

#[test]
fn lattice_package_view_counts_banks_of_cabga554() {
    let pkg = pinout::read_pinout(&lattice(), "CABGA554").unwrap();
    let cs = cells::package_cells(&pkg);
    let col = groups::colourise_banks(&cs);
    let n = |name: &str| col.groups.iter().find(|g| g.name == name).map(|g| g.count);
    // The JTAG balls are in "bank 40" in Lattice's file.
    let want = [("bank 0", 32), ("bank 1", 40), ("bank 2", 32), ("bank 3", 48), ("bank 4", 14), ("bank 40", 4), ("bank 6", 48), ("bank 7", 32), ("bank 8", 20)];
    for (name, count) in want {
        assert_eq!(n(name), Some(count), "{name}");
    }
    assert_eq!(col.groups.len(), want.len(), "{:?}", col.groups.iter().map(|g| &g.name).collect::<Vec<_>>());
    let font = font::Font::system().expect("a sans-serif font");
    scene::build_scene_with(&cs, &col, "t", "CABGA554", &font, &scene::View::package("CABGA554")).unwrap();
}
