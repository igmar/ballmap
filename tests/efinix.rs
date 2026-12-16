//! The Efinix pinout-workbook reader. The example workbook is made up (`examples/tiny-efinix.xlsx`).
mod common;
use ballmap::{cells, font, groups, pinout, scene, svg, vendor::Vendor};
use std::collections::{BTreeMap, BTreeSet};

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/tiny-efinix.xlsx");

fn example() -> pinout::Source {
    pinout::load(EXAMPLE).unwrap()
}

#[test]
fn the_workbook_is_detected_as_efinix() {
    assert_eq!(pinout::detect_source(&example()), Vendor::Efinix);
}

#[test]
fn a_package_is_a_sheet_named_by_device_and_package() {
    let l = pinout::list_source(&example()).unwrap();
    // `T99F16` is package F16 of device T99; `Revision History` is not a package; the leaded sheet is a pin ring.
    let got: Vec<(&str, usize, bool)> = l.iter().map(|p| (p.name.as_str(), p.balls, p.grid)).collect();
    assert_eq!(got, [("F16", 16, true), ("Q8", 8, false)]);
}

#[test]
fn balls_banks_and_the_legend_to_the_right() {
    let p = pinout::read_source(&example(), Some("F16")).unwrap();
    assert_eq!((p.vendor, p.device.as_deref()), (Vendor::Efinix, Some("T99")));
    assert_eq!(p.balls.len(), 16, "the colour legend next to the table is not a pin");
    assert_eq!(p.balls["A3"].function, "GPIOL_00_SS_N");
    assert_eq!(p.balls["A3"].bank, "1A", "BANK1A is bank 1A");
    assert_eq!(p.balls["A3"].dual, "SS_N");
    assert_eq!(p.balls["B4"].bank, "-");
}

#[test]
fn efinix_names_decide_the_kinds() {
    let p = pinout::read_source(&example(), Some("F16")).unwrap();
    let cs = cells::package_cells(&p);
    let kind = |b: &str| {
        let c = cs.iter().find(|c| c.ball == b).unwrap();
        (c.function.clone(), c.kind.code())
    };
    assert_eq!(kind("B4"), ("GND".into(), "pwr"));
    assert_eq!(kind("C2"), ("VCC".into(), "pwr"));
    assert_eq!(kind("C3"), ("VCCIO1A".into(), "pwr"));
    assert_eq!(kind("C4"), ("VCCIO2A_2B".into(), "pwr"));
    assert_eq!(kind("D1"), ("VCCA_PLL".into(), "pwr"));
    assert_eq!(kind("D3"), ("NC".into(), "nc"));
    assert_eq!(kind("D2"), (String::new(), "used")); // REF_RES is a signal with no bank: no bank text
    assert_eq!(kind("A3"), ("bank 1A".into(), "used"));
}

#[test]
fn banks_sort_naturally_and_errors_name_the_problem() {
    let p = pinout::read_source(&example(), Some("F16")).unwrap();
    let col = groups::colourise_banks(&cells::package_cells(&p));
    let names: Vec<&str> = col.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["bank 1A", "bank 1B", "bank 2A", "no bank"]);
    let e = pinout::read_source(&example(), Some("F99")).unwrap_err().to_string();
    assert!(e.contains("F99") && e.contains("F16") && e.contains("Q8"), "{e}");
    assert!(pinout::read_source(&example(), None).unwrap_err().to_string().contains("--package"));
    let leaded = pinout::read_source(&example(), Some("Q8")).unwrap();
    assert!(matches!(cells::layout_of(&leaded), Ok(cells::Layout::Ring { .. })), "a leaded package is a pin ring");
}

#[test]
fn legend_uses_efinix_supply_names() {
    let p = pinout::read_source(&example(), Some("F16")).unwrap();
    let cs = cells::package_cells(&p);
    let col = groups::colourise_banks(&cs);
    let f = font::Font::system().expect("a sans-serif font");
    let sc = scene::build_scene_with(&cs, &col, "t", "F16", &f, &scene::View::package("F16").for_vendor(p.vendor)).unwrap();
    let s = svg::write_svg(&sc);
    assert!(s.contains("VCC: 1 ball</text>") && s.contains("VCCIO: 2 balls") && s.contains("bank 1A: 4 balls"), "legend");
}

fn efinix_files() -> Vec<std::path::PathBuf> {
    common::files_in_subdirs("efinix", &["xlsx"])
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn every_efinix_file_reads_and_a_package_name_has_one_ball_set_per_family() {
    let mut sets: BTreeMap<(String, String), (BTreeSet<String>, String)> = BTreeMap::new();
    let mut shared = 0;
    for f in efinix_files() {
        let family = f.parent().unwrap().file_name().unwrap().to_string_lossy().to_string();
        let src = pinout::load(f.to_str().unwrap()).unwrap();
        assert_eq!(pinout::detect_source(&src), Vendor::Efinix, "{}", f.display());
        for info in pinout::list_source(&src).unwrap() {
            let pkg = pinout::read_source(&src, Some(&info.name)).unwrap_or_else(|e| panic!("{} {}: {e}", f.display(), info.name));
            assert_eq!(pkg.balls.len(), info.balls, "{} {}", f.display(), info.name);
            if !info.grid {
                continue;
            }
            assert!(cells::layout_error(&pkg).is_none(), "{} {}", f.display(), info.name);
            let balls: BTreeSet<String> = pkg.balls.keys().cloned().collect();
            match sets.get(&(family.clone(), info.name.clone())) {
                Some((first, from)) => {
                    shared += 1;
                    assert_eq!(&balls, first, "{}: {} differs from {from}", f.display(), info.name);
                }
                None => {
                    sets.insert((family.clone(), info.name.clone()), (balls, f.display().to_string()));
                }
            }
        }
    }
    assert!(shared >= 1, "the files should share at least one package name (F256)");
}

#[test]
fn the_titanium_layout_has_a_numbering_column_and_bare_sheet_names() {
    // Ti and Tz workbooks: the header row starts with an empty cell and a numbering column, `Bank Number` is in the
    // second column, the sheets are named by the package alone, banks are `BL`, `TR`, ...
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/tiny-efinix-ti.xlsx");
    let src = pinout::load(path).unwrap();
    assert_eq!(pinout::detect_source(&src), Vendor::Efinix);
    let l = pinout::list_source(&src).unwrap();
    let got: Vec<(&str, usize, bool, bool)> = l.iter().map(|p| (p.name.as_str(), p.balls, p.grid, p.ring)).collect();
    assert_eq!(got, [("F16", 16, true, false), ("Q8", 8, false, true)]);
    let p = pinout::read_source(&src, Some("F16")).unwrap();
    assert_eq!(p.device, None, "the device is not in the sheet name");
    assert_eq!(p.balls["A3"].function, "GPIOT_01");
    assert_eq!(p.balls["A3"].bank, "TR");
    assert_eq!(p.balls["A1"].dual, "TDI");
    assert_eq!(p.balls["B1"].bank, "-");
    let cs = cells::package_cells(&p);
    let col = groups::colourise_banks(&cs);
    let names: Vec<&str> = col.groups.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["bank BL", "bank BR", "bank TL", "bank TR"], "{names:?}");
}
