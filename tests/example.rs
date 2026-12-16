//! Tests on the made-up example files in `examples/`: no vendor file needed.
use ballmap::{cells, groups, pinout, pins};

const PINOUT: &str = include_str!("../examples/tiny-pinout.csv");
const PINS: &str = include_str!("../examples/tiny-pins.csv");
const GROUPS: &str = include_str!("../examples/tiny-groups.txt");

fn tiny() -> Vec<cells::Cell> {
    let pkg = pinout::read_pinout(PINOUT, "TINY15").unwrap();
    let p = pins::read_pins(PINS, &pkg).unwrap();
    cells::build_cells(&pkg, &p).0
}

#[test]
fn tiny_package_has_one_empty_position() {
    let cs = tiny();
    assert_eq!(cs.len(), 15);
    assert_eq!(cells::no_ball_count(&cs), 1);
    assert_eq!(cells::row_labels(&cs), ["A", "B", "C", "D"]);
}

#[test]
fn tiny_kinds() {
    let cs = tiny();
    let kind = |b: &str| cs.iter().find(|c| c.ball == b).unwrap().kind.code();
    assert_eq!(
        [kind("A1"), kind("A2"), kind("B2"), kind("B4"), kind("C3"), kind("D2")],
        ["pwr", "used", "unused", "nc", "res", "pwr"]
    );
}

#[test]
fn tiny_groups_override_and_default() {
    let cs = tiny();
    let col = groups::colourise(&cs, &groups::parse_same(GROUPS).unwrap()).unwrap();
    let names: Vec<(&str, usize)> = col.groups.iter().map(|g| (g.name.as_str(), g.count)).collect();
    // Reading order: mem (A2), VIDEO (C1), link (D1), the rest by prefix.
    assert!(names.contains(&("mem", 3)), "{names:?}");
    assert!(names.contains(&("VIDEO", 2)), "{names:?}");
    assert!(names.contains(&("link", 2)), "{names:?}");
    assert!(col.warnings.is_empty(), "{:?}", col.warnings);
}

#[test]
fn tiny_input_errors_name_the_item() {
    let e = pinout::read_pinout(PINOUT, "NOPE").unwrap_err().to_string();
    assert!(e.contains("NOPE") && e.contains("TINY15"), "{e}");
    let pkg = pinout::read_pinout(PINOUT, "TINY16").unwrap();
    let e = pins::read_pins(PINS, &pkg).unwrap_err().to_string();
    assert!(e.contains("D4"), "{e}");
}
