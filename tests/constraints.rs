//! Constraint-file import: six formats on made-up files of the TINY15 example package.
use ballmap::constraints::{parse, Assign, Format};
use ballmap::{cells, pinout, pins};

const TINY: &str = include_str!("../examples/tiny-pinout.csv");

fn file(name: &str) -> String {
    std::fs::read_to_string(format!("{}/examples/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn pairs(a: &[Assign]) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = a.iter().map(|x| (x.net.clone(), x.site.clone())).collect();
    v.sort();
    v
}

fn expected() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = [("clk", "A2"), ("led0", "A3"), ("led1", "B1"), ("data0", "B2"), ("data1", "C1"), ("data2", "C2"), ("uart_tx", "D3")]
        .iter()
        .map(|(n, s)| (n.to_string(), s.to_string()))
        .collect();
    v.sort();
    v
}

const FILES: [(&str, Format); 6] = [("tiny.lpf", Format::Lpf), ("tiny.xdc", Format::Xdc), ("tiny.ucf", Format::Ucf), ("tiny.qsf", Format::Qsf), ("tiny.cst", Format::Cst), ("tiny.pcf", Format::Pcf)];

#[test]
fn all_six_formats_give_the_same_assignments() {
    for (name, f) in FILES {
        let a = parse(&file(name), f).unwrap_or_else(|e| panic!("{name}: {e}"));
        let got = pairs(&a);
        // The LPF also names a PLL and a slice: those are sites, kept by the parser and skipped later.
        let got: Vec<_> = got.into_iter().filter(|(_, s)| !s.starts_with("PLL_") && !s.starts_with('R') || s == "RESERVED").collect();
        assert_eq!(got, expected(), "{name}");
    }
}

#[test]
fn the_format_comes_from_the_extension() {
    for (name, f) in FILES {
        assert_eq!(Format::of_path(name), Some(f), "{name}");
    }
    assert_eq!(Format::of_path("design.sdc"), None);
    assert_eq!(Format::from_name("LPF"), Some(Format::Lpf));
}

#[test]
fn comments_blocks_continuations_and_other_commands_are_handled() {
    // LPF: `ghost` is inside a block comment, two statements share a line, the last one spans two lines, case is free.
    let lpf = parse(&file("tiny.lpf"), Format::Lpf).unwrap();
    assert!(!lpf.iter().any(|a| a.net == "ghost"));
    assert!(lpf.iter().any(|a| a.net == "led1" && a.line == 6), "{lpf:?}");
    assert!(lpf.iter().any(|a| a.net == "data0"), "lower case keywords");
    assert!(lpf.iter().any(|a| a.net == "uart_tx" && a.site == "D3"), "a statement on two lines");
    assert!(lpf.iter().all(|a| a.net != "grp"), "UGROUP is not a pin assignment");
    // XDC: a -dict over two lines with a backslash, a braced port, a quoted port, a trailing comment.
    let xdc = parse(&file("tiny.xdc"), Format::Xdc).unwrap();
    assert!(xdc.iter().any(|a| a.net == "data0" && a.site == "B2"));
    assert!(xdc.iter().any(|a| a.net == "led1" && a.site == "B1"));
    assert_eq!(xdc.len(), 7, "set_property without a pin and create_clock are not assignments");
    // QSF: a quoted and a braced -to name; set_instance_assignment is not an assignment.
    assert_eq!(parse(&file("tiny.qsf"), Format::Qsf).unwrap().len(), 7);
    // UCF: attributes after a bar do not disturb the pin.
    assert!(parse(&file("tiny.ucf"), Format::Ucf).unwrap().iter().any(|a| a.net == "led0" && a.site == "A3"));
}

#[test]
fn bus_names_keep_their_brackets() {
    let lpf = parse("LOCATE COMP \"sdram_dq[27]\" SITE \"C3\";", Format::Lpf).unwrap();
    assert_eq!(lpf[0].net, "sdram_dq[27]");
    let xdc = parse("set_property PACKAGE_PIN H16 [get_ports {led[0]}]", Format::Xdc).unwrap();
    assert_eq!((xdc[0].net.as_str(), xdc[0].site.as_str()), ("led[0]", "H16"));
    let ucf = parse("NET \"led<0>\" LOC = \"H16\";", Format::Ucf).unwrap();
    assert_eq!(ucf[0].net, "led<0>");
    let qsf = parse("set_location_assignment PIN_A2 -to led[0]", Format::Qsf).unwrap();
    assert_eq!(qsf[0].net, "led[0]");
}

#[test]
fn unsupported_forms_are_named() {
    let e = parse("set_property PACKAGE_PIN A2 [get_ports {a b}]", Format::Xdc).unwrap_err().to_string();
    assert!(e.contains("line 1") && e.contains("several ports"), "{e}");
    let e = parse("IO_LOC \"bus\" A2, A3;", Format::Cst).unwrap_err().to_string();
    assert!(e.contains("line 1") && e.contains("several pins"), "{e}");
}

#[test]
fn assignments_become_a_pin_list_for_a_package() {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let (map, warnings) = pins::from_assignments(&pkg, &parse(&file("tiny.lpf"), Format::Lpf).unwrap()).unwrap();
    assert_eq!(map.len(), 15, "every ball of the package has an entry");
    assert_eq!(map["A2"], "clk");
    assert_eq!(map["D3"], "uart_tx");
    assert_eq!(map["A1"], "", "a ball the design does not use is empty");
    assert!(warnings.iter().any(|w| w.contains("1 assignment to a site that is not a pin was skipped") && w.contains("PLL_TL0")), "{warnings:?}");
    // The cells: used balls carry the port, the rest keep their kind.
    let (cs, _) = cells::build_cells(&pkg, &map);
    let kind = |b: &str| cs.iter().find(|c| c.ball == b).unwrap().kind.code();
    assert_eq!((kind("A2"), kind("B2"), kind("A1"), kind("B4")), ("used", "used", "pwr", "nc"));
    // The same list from the other formats.
    for (name, f) in FILES {
        let (m, w) = pins::from_assignments(&pkg, &parse(&file(name), f).unwrap()).unwrap();
        assert_eq!(m, map, "{name}");
        assert!(name == "tiny.lpf" || w.is_empty(), "{name}: {w:?}");
    }
}

#[test]
fn a_site_that_looks_like_a_ball_but_is_not_one_is_an_error_with_its_line() {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let a = parse("# c\nLOCATE COMP \"ok\" SITE \"A2\";\nLOCATE COMP \"bad\" SITE \"Z9\";\n", Format::Lpf).unwrap();
    let e = pins::from_assignments(&pkg, &a).unwrap_err().to_string();
    assert!(e.contains("line 3") && e.contains("bad") && e.contains("Z9") && e.contains("TINY15"), "{e}");
}

#[test]
fn two_ports_on_one_ball_are_both_shown_with_a_warning() {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let a = parse("LOCATE COMP \"a\" SITE \"A2\";\nLOCATE COMP \"b\" SITE \"A2\";\nLOCATE COMP \"a\" SITE \"A2\";\n", Format::Lpf).unwrap();
    let (map, w) = pins::from_assignments(&pkg, &a).unwrap();
    assert_eq!(map["A2"], "a & b");
    assert_eq!(w.len(), 1, "the repeated identical assignment is not a conflict: {w:?}");
}

#[test]
fn a_leaded_package_takes_pin_numbers() {
    let pkg = pinout::read_pinout(TINY, "TINYQFP").unwrap();
    let a = parse("set_io clk 3\nset_io led 11\nset_io pll PLL_X\n", Format::Pcf).unwrap();
    let (map, w) = pins::from_assignments(&pkg, &a).unwrap();
    assert_eq!((map["3"].as_str(), map["11"].as_str()), ("clk", "led"));
    assert!(w.iter().any(|x| x.contains("PLL_X")));
    let bad = parse("set_io clk 99\n", Format::Pcf).unwrap();
    assert!(pins::from_assignments(&pkg, &bad).unwrap_err().to_string().contains("not a pin of package TINYQFP"));
}
