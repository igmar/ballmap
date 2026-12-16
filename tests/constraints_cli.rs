//! The command line with constraint files: the `constraints` subcommand and `--constraints` for drawing.
use std::process::{Command, Output};

fn ex(name: &str) -> String {
    format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ballmap")).args(args).output().expect("the ballmap binary")
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

#[test]
fn the_subcommand_writes_a_complete_pin_list() {
    let pinout = ex("tiny-pinout.csv");
    let o = run(&["constraints", &ex("tiny.xdc"), "--pinout", &pinout, "--package", "TINY15"]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let csv = text(&o.stdout);
    let lines: Vec<&str> = csv.lines().collect();
    assert_eq!(lines[0], "ball,net");
    assert_eq!(lines.len(), 16, "a header and the 15 balls of the package");
    assert!(lines.contains(&"A2,clk") && lines.contains(&"D3,uart_tx") && lines.contains(&"A1,-"), "{csv}");
    // The list is what `--pins` reads: drawing from it and from the constraint file give the same cells.
    let dir = env!("CARGO_TARGET_TMPDIR");
    let pins = format!("{dir}/cli-pins.csv");
    std::fs::write(&pins, &csv).unwrap();
    let (a, b) = (format!("{dir}/cli-a.csv"), format!("{dir}/cli-b.csv"));
    assert!(run(&["--pinout", &pinout, "--package", "TINY15", "--pins", &pins, "--cells", &a]).status.success());
    assert!(run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &ex("tiny.xdc"), "--cells", &b]).status.success());
    assert_eq!(std::fs::read_to_string(&a).unwrap(), std::fs::read_to_string(&b).unwrap());
}

#[test]
fn every_format_draws_the_same_map_and_the_summary_line_is_printed() {
    let pinout = ex("tiny-pinout.csv");
    let dir = env!("CARGO_TARGET_TMPDIR");
    let mut cells = vec![];
    for f in ["tiny.lpf", "tiny.xdc", "tiny.ucf", "tiny.qsf", "tiny.cst", "tiny.pcf"] {
        let out = format!("{dir}/cli-{f}.csv");
        let o = run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &ex(f), "--cells", &out]);
        assert!(o.status.success(), "{f}: {}", text(&o.stderr));
        assert!(text(&o.stderr).contains("15 balls, 1 without ball"), "{f}: {}", text(&o.stderr));
        // A constraint file names no supply ball: that is not a warning here.
        assert!(!text(&o.stderr).contains("has no net"), "{f}: {}", text(&o.stderr));
        cells.push(std::fs::read_to_string(&out).unwrap());
    }
    assert!(cells.windows(2).all(|w| w[0] == w[1]), "the six formats give different cells");
    assert!(cells[0].contains("A2,clk,PL2A,used") && cells[0].contains("A1,,GND,pwr"));
}

#[test]
fn the_pins_file_and_the_constraint_file_exclude_each_other_and_bad_input_is_named() {
    let pinout = ex("tiny-pinout.csv");
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--pins", &ex("tiny-pins.csv"), "--constraints", &ex("tiny.lpf")]);
    assert!(!o.status.success() && text(&o.stderr).contains("give one"), "{}", text(&o.stderr));
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &ex("tiny-groups.txt")]);
    assert!(!o.status.success() && text(&o.stderr).contains("--format"), "{}", text(&o.stderr));
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &ex("tiny-groups.txt"), "--constraints-format", "nonesuch"]);
    assert!(!o.status.success() && text(&o.stderr).contains("unknown constraint format"), "{}", text(&o.stderr));
    // A file in the right format with nothing to place.
    let dir = env!("CARGO_TARGET_TMPDIR");
    let empty = format!("{dir}/empty.lpf");
    std::fs::write(&empty, "# nothing here\nBLOCK RESETPATHS;\n").unwrap();
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &empty]);
    assert!(!o.status.success() && text(&o.stderr).contains("no pin assignments"), "{}", text(&o.stderr));
    // An assignment to a ball the package does not have.
    let bad = format!("{dir}/bad.lpf");
    std::fs::write(&bad, "LOCATE COMP \"x\" SITE \"Z9\";\n").unwrap();
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &bad]);
    assert!(!o.status.success() && text(&o.stderr).contains("Z9") && text(&o.stderr).contains("line 1"), "{}", text(&o.stderr));
}

#[test]
fn groups_work_on_constraint_ports() {
    let pinout = ex("tiny-pinout.csv");
    let dir = env!("CARGO_TARGET_TMPDIR");
    let out = format!("{dir}/cli-groups");
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--constraints", &ex("tiny.cst"), "--group", "leds=led*", "--formats", "svg", "--out", &out]);
    assert!(o.status.success(), "{}", text(&o.stderr));
    let svg = std::fs::read_to_string(format!("{out}.svg")).unwrap();
    assert!(svg.contains("leds: 2 balls"), "the two led ports form a group");
    assert!(svg.contains("DATA: 3 balls"), "the other groups are by prefix");
}
