//! The AMD (Xilinx) package-file reader and the vendor-aware drawing. The examples are made up.
mod common;
use ballmap::{cells, font, groups, packages, pinout, scene, svg, vendor::Vendor};

const OLD: &str = include_str!("../examples/tiny-amd.txt");
const NEW: &str = include_str!("../examples/tiny-amd-new.txt");
const LATTICE: &str = include_str!("../examples/tiny-pinout.csv");

#[test]
fn both_file_layouts_are_detected() {
    assert!(ballmap::amd::is_amd(OLD));
    assert!(ballmap::amd::is_amd(NEW));
    assert!(!ballmap::amd::is_amd(LATTICE));
}

#[test]
fn reads_device_package_balls_and_banks() {
    let pkg = pinout::read_any(OLD, None).unwrap();
    assert_eq!((pkg.vendor, pkg.name.as_str(), pkg.device.as_deref()), (Vendor::Amd, "FTG016", Some("xcdemo")));
    assert_eq!(pkg.balls.len(), 15);
    assert_eq!(pkg.balls["A2"].function, "IO_L1P_T0_14");
    assert_eq!(pkg.balls["A2"].bank, "14");
    assert_eq!(pkg.balls["A1"].bank, "-", "NA is no bank");
    // The No-Connect column of B1 holds a list with a space; the line is still one ball.
    assert_eq!(pkg.balls["B1"].function, "IO_L2P_T0_14");
    // The newer layout names the device in a comment.
    let n = pinout::read_any(NEW, Some("FTG016")).unwrap();
    assert_eq!((n.name.as_str(), n.device.as_deref(), n.balls.len()), ("FTG016", Some("xcdemo"), 2));
}

#[test]
fn package_name_must_be_the_files() {
    let e = pinout::read_any(OLD, Some("FTG256")).unwrap_err().to_string();
    assert!(e.contains("FTG016") && e.contains("FTG256"), "{e}");
    let e = pinout::read_any(LATTICE, None).unwrap_err().to_string();
    assert!(e.contains("--package"), "{e}");
}

#[test]
fn bad_files_name_the_problem() {
    let wrong_total = OLD.replace("Total Number of Pins, 15", "Total Number of Pins, 16");
    assert!(pinout::read_any(&wrong_total, None).unwrap_err().to_string().contains("16 pins but lists 15"));
    let twice = OLD.replace("A2   IO_L1P_T0_14", "A1   IO_L1P_T0_14");
    assert!(pinout::read_any(&twice, None).unwrap_err().to_string().contains("appears twice"));
    let short = OLD.replace("A3   IO_L1N_T0_14                  0                  14    NA            NA                  HR        NA", "A3   IO_L1N_T0_14");
    assert!(pinout::read_any(&short, None).unwrap_err().to_string().contains("columns"));
}

#[test]
fn list_says_one_package() {
    let l = pinout::list_any(OLD).unwrap();
    assert_eq!(l.len(), 1);
    assert_eq!((l[0].name.as_str(), l[0].balls, l[0].grid), ("FTG016", 15, true));
}

#[test]
fn amd_names_decide_the_kinds() {
    let pkg = pinout::read_any(OLD, None).unwrap();
    let cs = cells::package_cells(&pkg);
    let cell = |b: &str| cs.iter().find(|c| c.ball == b).unwrap().clone();
    let kinds: Vec<(&str, String, &str)> = ["A1", "A4", "B3", "B4", "C2", "C3", "C4", "D1", "D3"]
        .iter()
        .map(|b| (*b, cell(b).function, cell(b).kind.code()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("A1", "GND".into(), "pwr"),
            ("A4", "VCCO".into(), "pwr"),
            ("B3", "VCCINT".into(), "pwr"),
            ("B4", "NC".into(), "nc"),
            ("C2", "MGTAVTT".into(), "pwr"),
            ("C3", "bank 216".into(), "used"), // the transceiver calibration pin is a signal
            ("C4", "GND".into(), "pwr"),
            ("D1", "VCCBRAM".into(), "pwr"),
            ("D3", "GND".into(), "pwr"),
        ]
    );
}

#[test]
fn legend_uses_amd_supply_names() {
    let pkg = pinout::read_any(OLD, None).unwrap();
    let cs = cells::package_cells(&pkg);
    let col = groups::colourise_banks(&cs);
    let font = font::Font::system().expect("a sans-serif font");
    let sc = scene::build_scene_with(&cs, &col, "t", &pkg.name, &font, &scene::View::package(&pkg.name).for_vendor(pkg.vendor)).unwrap();
    let s = svg::write_svg(&sc);
    assert!(s.contains("VCCINT: 1 ball</text>") && s.contains("VCCO: 1 ball</text>"), "legend");
    assert!(!s.contains("VCCIO"), "no Lattice names in an AMD map");
}

fn amd_files() -> Vec<std::path::PathBuf> {
    common::files_in_subdirs("amd", &["txt"])
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn every_amd_file_reads_and_matches_the_built_in_layout() {
    for f in amd_files() {
        let text = std::fs::read_to_string(&f).unwrap();
        let pkg = pinout::read_any(&text, None).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert!(cells::layout_error(&pkg).is_none(), "{}", f.display());
        assert_eq!(packages::compare(&pkg), None, "{}", f.display());
    }
}

#[test]
fn the_ultrascale_plus_layout_is_read() {
    // Two-hyphen comments, six columns, the device named twice with a slash, the pin total without a comma.
    let text = include_str!("../examples/tiny-amd-zup.txt");
    assert!(ballmap::amd::is_amd(text));
    let p = pinout::read_any(text, None).unwrap();
    assert_eq!((p.vendor, p.name.as_str(), p.device.as_deref()), (Vendor::Amd, "SFVC016", Some("xczu0eg")));
    assert_eq!(p.balls.len(), 16);
    assert_eq!(p.balls["B1"].bank, "500");
    assert_eq!(p.balls["A1"].bank, "-");
    let cs = cells::package_cells(&p);
    let kind = |b: &str| {
        let c = cs.iter().find(|c| c.ball == b).unwrap();
        (c.function.clone(), c.kind.code())
    };
    assert_eq!(kind("B2"), ("VCC_PSINTFP".into(), "pwr")); // a processor-system supply
    assert_eq!(kind("B3"), ("VCCO".into(), "pwr")); // VCCO_PSIO0_500: an I/O supply
    assert_eq!(kind("C4"), ("VCCO".into(), "pwr"));
    assert_eq!(kind("B1"), ("bank 500".into(), "used")); // PS_MIO0_500 is a signal
    assert_eq!(kind("B4"), ("NC".into(), "nc"));
    assert_eq!(kind("C2"), ("MGTAVTT".into(), "pwr"));
}
