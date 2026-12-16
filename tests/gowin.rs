//! The Gowin pinout-workbook reader. The example workbook is made up (`examples/tiny-gowin.xlsx`).
use ballmap::{cells, font, groups, pinout, scene, svg, vendor::Vendor};
use std::collections::{BTreeMap, BTreeSet};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/tiny-gowin.xlsx");

fn example() -> pinout::Source {
    pinout::load(EXAMPLE).unwrap()
}

#[test]
fn the_workbook_is_detected_as_gowin() {
    assert_eq!(pinout::detect_source(&example()), Vendor::Gowin);
}

#[test]
fn packages_are_the_columns_after_the_fixed_ones() {
    let l = pinout::list_source(&example()).unwrap();
    let got: Vec<(&str, usize, bool)> = l.iter().map(|p| (p.name.as_str(), p.balls, p.grid)).collect();
    // LVDS and X16 are not packages; `MG16[1]` is MG16; the grounded-pad cell GND[1] is not a ball.
    assert_eq!(got, [("QN16", 12, false), ("MG16", 11, true), ("MG16X", 12, true)]);
}

#[test]
fn balls_banks_shared_balls_and_suffixes() {
    let p = pinout::read_source(&example(), Some("MG16")).unwrap();
    assert_eq!(p.vendor, Vendor::Gowin);
    assert_eq!(p.balls["A1"].function, "IOB1A");
    assert_eq!(p.balls["A1"].bank, "1");
    assert!(!p.balls.contains_key("B3"), "GND[1] means the pad is grounded inside the package: no ball");
    // Two pads on one ball: both names, bank of the first.
    assert_eq!(p.balls["B1"].function, "IOT3A/MODE0 & IOT3B/MODE1");
    assert_eq!(p.balls["B1"].bank, "2");
    assert_eq!(p.balls["A4"].bank, "-", "N/A is no bank");
    // `A1_R1A` is ball A1.
    let x = pinout::read_source(&example(), Some("MG16X")).unwrap();
    assert!(x.balls.contains_key("A1") && x.balls.contains_key("B3") && !x.balls.keys().any(|b| b.contains('_')));
}

#[test]
fn gowin_names_decide_the_kinds() {
    let p = pinout::read_source(&example(), Some("MG16")).unwrap();
    let cs = cells::package_cells(&p);
    let kind = |b: &str| {
        let c = cs.iter().find(|c| c.ball == b).unwrap();
        (c.function.clone(), c.kind.code())
    };
    assert_eq!(kind("A4"), ("VCC".into(), "pwr"));
    assert_eq!(kind("B4"), ("VCCX".into(), "pwr"));
    assert_eq!(kind("C1"), ("VCCIO1".into(), "pwr"));
    assert_eq!(kind("C2"), ("GND".into(), "pwr")); // VSS
    assert_eq!(kind("C4"), ("NC".into(), "nc"));
    assert_eq!(kind("A1"), ("bank 1".into(), "used"));
}

#[test]
fn errors_name_the_problem() {
    let e = pinout::read_source(&example(), Some("XX99")).unwrap_err().to_string();
    assert!(e.contains("XX99") && e.contains("QN16") && e.contains("MG16") && e.contains("MG16X"), "{e}");
    assert!(pinout::read_source(&example(), None).unwrap_err().to_string().contains("--package"));
    let leaded = pinout::read_source(&example(), Some("QN16")).unwrap();
    assert!(matches!(cells::layout_of(&leaded), Ok(cells::Layout::Ring { .. })), "a leaded package is a pin ring");
    let pdf = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/not-a-pinout.pdf");
    assert!(pinout::load(pdf).err().expect("a PDF is refused").to_string().contains("PDF is not read"));
}

#[test]
fn legend_uses_gowin_supply_names_and_a_shared_ball_fits() {
    let p = pinout::read_source(&example(), Some("MG16")).unwrap();
    let cs = cells::package_cells(&p);
    let col = groups::colourise_banks(&cs);
    let f = font::Font::system().expect("a sans-serif font");
    let sc = scene::build_scene_with(&cs, &col, "t", "MG16", &f, &scene::View::package("MG16").for_vendor(p.vendor)).unwrap();
    let s = svg::write_svg(&sc);
    assert!(s.contains("VCC: 1 balls") && s.contains("VCCX: 1 balls") && s.contains("VCCIO: 1 balls"), "legend");
    assert!(!s.contains("VCCAUX"), "Gowin's auxiliary supply is VCCX");
    // The shared ball's two pad names are wrapped at the spaces: no line holds both.
    assert!(s.contains(">IOT3B/MODE1<") && !s.contains("IOT3A/MODE0 &amp; IOT3B/MODE1"), "wrapped at the spaces");
}

/// Directory with the Gowin workbooks: $BALLMAP_GOWIN_DIR, else $HOME/projects/msxdoc/fpga/gowin. Missing or
/// without any `.xlsx` is a failure, never a skip.
fn gowin_files() -> Vec<std::path::PathBuf> {
    let dir = std::env::var("BALLMAP_GOWIN_DIR").unwrap_or_else(|_| format!("{}/projects/msxdoc/fpga/gowin", std::env::var("HOME").unwrap_or_default()));
    let v: Vec<_> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("Gowin dir {dir} unreadable ({e}); set BALLMAP_GOWIN_DIR"))
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e == "xlsx"))
        .collect();
    assert!(!v.is_empty(), "no Gowin .xlsx files under {dir}");
    v
}

#[test]
fn every_gowin_file_reads_and_a_package_name_has_one_ball_set() {
    let mut sets: BTreeMap<String, (BTreeSet<String>, String)> = BTreeMap::new();
    for f in gowin_files() {
        let src = pinout::load(f.to_str().unwrap()).unwrap();
        assert_eq!(pinout::detect_source(&src), Vendor::Gowin, "{}", f.display());
        for info in pinout::list_source(&src).unwrap() {
            let pkg = pinout::read_source(&src, Some(&info.name)).unwrap_or_else(|e| panic!("{} {}: {e}", f.display(), info.name));
            assert_eq!(pkg.balls.len(), info.balls, "{} {}", f.display(), info.name);
            if !info.grid {
                continue;
            }
            assert!(cells::layout_error(&pkg).is_none(), "{} {}", f.display(), info.name);
            let balls: BTreeSet<String> = pkg.balls.keys().cloned().collect();
            match sets.get(&info.name) {
                Some((first, from)) => assert_eq!(&balls, first, "{}: {} differs from {from}", f.display(), info.name),
                None => {
                    sets.insert(info.name.clone(), (balls, f.display().to_string()));
                }
            }
        }
    }
    assert!(!sets.is_empty());
}
