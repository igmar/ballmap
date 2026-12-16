//! The Altera (Intel) pin-out text reader. The example is made up (and, like the real files, ISO-8859-1).
use ballmap::{cells, font, groups, pinout, scene, svg, vendor::Vendor};
use std::collections::{BTreeMap, BTreeSet};

fn example() -> String {
    pinout::read_file(concat!(env!("CARGO_MANIFEST_DIR"), "/examples/tiny-altera.txt")).unwrap()
}

#[test]
fn a_latin1_file_is_read_and_detected() {
    let t = example();
    assert!(t.contains("Cyclone\u{ae} IV"), "the registered sign must survive as one character");
    assert!(ballmap::altera::is_altera(&t));
    assert!(!ballmap::altera::is_altera(include_str!("../examples/tiny-amd.txt")));
    assert!(!ballmap::altera::is_altera(include_str!("../examples/tiny-pinout.csv")));
    assert_eq!(pinout::detect(&t), Vendor::Altera);
}

#[test]
fn a_shared_column_serves_two_packages() {
    let l = pinout::list_any(&example()).unwrap();
    let names: Vec<(&str, usize, bool)> = l.iter().map(|p| (p.name.as_str(), p.balls, p.grid)).collect();
    assert_eq!(names, [("F016", 16, true), ("U016", 16, true), ("E016", 16, false)]);
    let f = pinout::read_any(&example(), Some("F016")).unwrap();
    let u = pinout::read_any(&example(), Some("U016")).unwrap();
    assert_eq!(f.balls.keys().collect::<Vec<_>>(), u.balls.keys().collect::<Vec<_>>());
}

#[test]
fn functions_banks_and_device() {
    let p = pinout::read_any(&example(), Some("F016")).unwrap();
    assert_eq!((p.vendor, p.device.as_deref()), (Vendor::Altera, Some("EPDEMO1")));
    // A plain IO pin shows its optional function; with none it stays IO.
    assert_eq!(p.balls["A2"].function, "DIFFIO_L1p");
    assert_eq!(p.balls["B1"].function, "IO");
    assert_eq!(p.balls["A2"].bank, "1");
    assert_eq!(p.balls["A1"].bank, "-", "a supply pin has no bank");
    assert_eq!(p.balls["B2"].dual, "nCONFIG");
}

#[test]
fn altera_names_decide_the_kinds() {
    let p = pinout::read_any(&example(), Some("F016")).unwrap();
    let cs = cells::package_cells(&p);
    let kind = |b: &str| {
        let c = cs.iter().find(|c| c.ball == b).unwrap();
        (c.function.clone(), c.kind.code())
    };
    assert_eq!(kind("A1"), ("GND".into(), "pwr"));
    assert_eq!(kind("C2"), ("GND".into(), "pwr")); // GNDA1
    assert_eq!(kind("A4"), ("VCCIO1".into(), "pwr"));
    assert_eq!(kind("B3"), ("VCCINT".into(), "pwr"));
    assert_eq!(kind("C4"), ("VCCA".into(), "pwr"));
    assert_eq!(kind("B4"), ("NC".into(), "nc"));
    assert_eq!(kind("C3"), ("RESERVED".into(), "res"));
    assert_eq!(kind("B2"), ("bank 1".into(), "used")); // nCONFIG is a signal
}

#[test]
fn errors_name_the_problem() {
    let e = pinout::read_any(&example(), Some("F999")).unwrap_err().to_string();
    assert!(e.contains("F999") && e.contains("F016") && e.contains("U016") && e.contains("E016"), "{e}");
    assert!(pinout::read_any(&example(), None).unwrap_err().to_string().contains("--package"));
    let leaded = pinout::read_any(&example(), Some("E016")).unwrap();
    assert!(matches!(cells::layout_of(&leaded), Ok(cells::Layout::Ring { .. })), "a leaded package is a pin ring");
    // Two rows with the same ball: A2 copied over A3's cell in the F016 column.
    let twice = example().replacen("\tA3\t3\t", "\tA2\t3\t", 1);
    assert!(pinout::read_any(&twice, Some("F016")).unwrap_err().to_string().contains("appears twice"));
}

#[test]
fn legend_uses_altera_supply_names() {
    let p = pinout::read_any(&example(), Some("F016")).unwrap();
    let cs = cells::package_cells(&p);
    let col = groups::colourise_banks(&cs);
    let f = font::Font::system().expect("a sans-serif font");
    let sc = scene::build_scene_with(&cs, &col, "t", "F016", &f, &scene::View::package("F016").for_vendor(p.vendor)).unwrap();
    let s = svg::write_svg(&sc);
    assert!(s.contains("VCCINT: 1 balls") && s.contains("VCCIO: 1 balls") && s.contains("bank 1: 3 balls"), "legend");
}

/// Directory with the Altera pin-out files: $BALLMAP_ALTERA_DIR, else $HOME/projects/msxdoc/fpga/altera (one
/// folder per family). Missing or empty is a failure, never a skip.
fn altera_files() -> Vec<std::path::PathBuf> {
    let dir = std::env::var("BALLMAP_ALTERA_DIR").unwrap_or_else(|_| format!("{}/projects/msxdoc/fpga/altera", std::env::var("HOME").unwrap_or_default()));
    let mut v = vec![];
    for sub in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("Altera dir {dir} unreadable ({e}); set BALLMAP_ALTERA_DIR")).flatten() {
        if sub.path().is_dir() {
            v.extend(
                std::fs::read_dir(sub.path())
                    .unwrap()
                    .flatten()
                    .map(|f| f.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "txt" || e == "xls" || e == "xlsx")),
            );
        }
    }
    assert!(!v.is_empty(), "no Altera files under {dir}");
    v
}

#[test]
fn every_altera_file_reads_and_a_package_name_has_one_ball_set() {
    let mut sets: BTreeMap<String, (BTreeSet<String>, String)> = BTreeMap::new();
    let mut shared = 0;
    for f in altera_files() {
        let src = pinout::load(f.to_str().unwrap()).unwrap();
        for info in pinout::list_source(&src).unwrap() {
            if !info.grid {
                continue;
            }
            let pkg = pinout::read_source(&src, Some(&info.name)).unwrap_or_else(|e| panic!("{} {}: {e}", f.display(), info.name));
            assert!(cells::layout_error(&pkg).is_none(), "{} {}", f.display(), info.name);
            assert_eq!(pkg.balls.len(), info.balls, "{} {}", f.display(), info.name);
            let balls: BTreeSet<String> = pkg.balls.keys().cloned().collect();
            match sets.get(&info.name) {
                Some((first, from)) => {
                    shared += 1;
                    assert_eq!(&balls, first, "{}: {} differs from {from}", f.display(), info.name);
                }
                None => {
                    sets.insert(info.name.clone(), (balls, f.display().to_string()));
                }
            }
        }
    }
    assert!(shared >= 1, "the files should share at least one package name (F256)");
    // The Cyclone IV E workbooks and the text files must agree on F256 with the Cyclone III file.
    assert!(sets.contains_key("F256") && sets.contains_key("F484"));
}

#[test]
fn a_workbook_with_one_pin_table_is_read() {
    // The Cyclone IV E workbooks have the table on a sheet called `Pin List`, with a three-package column.
    let f = altera_files().into_iter().find(|p| p.extension().is_some_and(|e| e == "xls")).expect("an .xls file in the Altera directory");
    let src = pinout::load(f.to_str().unwrap()).unwrap();
    assert_eq!(pinout::detect_source(&src), Vendor::Altera);
    let names: Vec<String> = pinout::list_source(&src).unwrap().into_iter().map(|p| p.name).collect();
    assert!(names.iter().any(|n| n == "F256") && names.iter().any(|n| n == "U256"), "{names:?}");
    let p = pinout::read_source(&src, Some("F256")).unwrap();
    assert_eq!(p.balls.len(), 256);
    // A whole number in a spreadsheet cell is a pin number, not `1.0`: the leaded column is listed as such.
    let leaded = pinout::read_source(&src, Some("E144")).map(|p| p.balls.keys().next().cloned());
    if let Ok(Some(first)) = leaded {
        assert!(!first.contains('.'), "{first}");
    }
}

#[test]
fn a_workbook_with_a_sheet_per_package_is_read() {
    // MAX 10: one sheet per package, the ball in the first column.
    let f = altera_files().into_iter().find(|p| p.extension().is_some_and(|e| e == "xlsx")).expect("an .xlsx file in the Altera directory");
    let src = pinout::load(f.to_str().unwrap()).unwrap();
    let l = pinout::list_source(&src).unwrap();
    assert!(l.len() >= 2 && l.iter().all(|p| p.grid), "{l:?}");
    let u324 = pinout::read_source(&src, Some("U324")).unwrap();
    assert_eq!(u324.balls.len(), 324);
    assert!(pinout::read_source(&src, None).unwrap_err().to_string().contains("--package"));
    let e = pinout::read_source(&src, Some("X999")).unwrap_err().to_string();
    assert!(e.contains("X999") && e.contains("U324"), "{e}");
    // MAX 10 has `NC` balls and numbered or lettered sub-banks ("1A").
    let cs = ballmap::cells::package_cells(&u324);
    assert!(cs.iter().any(|c| c.kind.code() == "nc"));
}
