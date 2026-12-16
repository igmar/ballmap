//! The pin-ring layout of leaded packages (QFP, QFN, ...): numbering, drawing, and every real leaded package.
use ballmap::{cells, font, groups, pinout, scene, svg, vendor::Vendor};

const TINY: &str = include_str!("../examples/tiny-pinout.csv");

fn ring_scene(pkg: &pinout::Package) -> scene::Scene {
    let cs = cells::package_cells(pkg);
    let col = groups::colourise_banks(&cs);
    let f = font::Font::system().expect("a sans-serif font");
    scene::build_scene_with(&cs, &col, "t", &pkg.name, &f, &scene::View::package(&pkg.name).for_vendor(pkg.vendor)).unwrap()
}

#[test]
fn pins_run_counter_clockwise_from_the_top_of_the_left_side() {
    // Four pins per side: a 6 x 6 grid of cells with empty corners.
    let pos: Vec<(usize, usize)> = (1..=16).map(|k| cells::ring_position(k, 4)).collect();
    assert_eq!(pos[0], (0, 1), "pin 1: top of the left side");
    assert_eq!(pos[3], (0, 4), "pin 4: bottom of the left side");
    assert_eq!(pos[4], (1, 5), "pin 5: left end of the bottom side");
    assert_eq!(pos[7], (4, 5), "pin 8: right end of the bottom side");
    assert_eq!(pos[8], (5, 4), "pin 9: bottom of the right side");
    assert_eq!(pos[11], (5, 1), "pin 12: top of the right side");
    assert_eq!(pos[12], (4, 0), "pin 13: right end of the top side");
    assert_eq!(pos[15], (1, 0), "pin 16: left end of the top side, next to pin 1");
    // Every pin has its own cell and no pin is in a corner.
    let set: std::collections::BTreeSet<_> = pos.iter().collect();
    assert_eq!(set.len(), 16);
    assert!(pos.iter().all(|&(c, r)| !((c == 0 || c == 5) && (r == 0 || r == 5))));
    // A larger package: 144 pins, 36 per side.
    assert_eq!(cells::ring_position(1, 36), (0, 1));
    assert_eq!(cells::ring_position(144, 36), (1, 0));
    assert_eq!(cells::ring_position(73, 36), (37, 36));
}

#[test]
fn the_ring_scene_has_a_body_a_dot_and_pins_for_units() {
    let pkg = pinout::read_pinout(TINY, "TINYQFP").unwrap();
    let sc = ring_scene(&pkg);
    assert!(sc.items.iter().any(|i| matches!(i, scene::Item::Circle { .. })), "the pin-1 dot");
    let s = svg::write_svg(&sc);
    assert!(s.contains("<circle"), "the dot is in the SVG");
    assert!(s.contains("16 pins, 4 per side") && s.contains("Cell: pin, package function, I/O bank"));
    assert!(s.contains("GND: 2 pins") || s.contains(": 2 pins"), "legend counts pins");
    assert!(!s.contains("NO BALL") && !s.contains(" balls"), "no ball words in a pin ring");
    // Pin 1 sits left of and above the middle of the body; pin 16 is next to it on the top side.
    let xy = |k: &str| {
        let i = sc.items.iter().position(|i| matches!(i, scene::Item::Text { s, bold, .. } if s == k && *bold)).expect("pin number text");
        match &sc.items[i] {
            scene::Item::Text { x, y, .. } => (*x, *y),
            _ => unreachable!(),
        }
    };
    let (p1, p4, p5, p16) = (xy("1"), xy("4"), xy("5"), xy("16"));
    assert!(p1.0 == p4.0 && p1.1 < p4.1, "left side runs downwards");
    assert!(p5.1 > p4.1 && p5.0 > p4.0, "bottom side starts at the left");
    assert!(p16.1 < p1.1 && p16.0 > p1.0, "top side ends beside pin 1, above it");
}

#[test]
fn a_ring_of_the_example_workbooks_is_drawn_too() {
    // The made-up Gowin and Efinix workbooks each have a leaded sheet.
    for (file, pkg) in [("tiny-gowin.xlsx", "QN16"), ("tiny-efinix.xlsx", "Q8")] {
        let path = format!("{}/examples/{file}", env!("CARGO_MANIFEST_DIR"));
        let src = pinout::load(&path).unwrap();
        let p = pinout::read_source(&src, Some(pkg)).unwrap();
        assert!(matches!(cells::layout_of(&p), Ok(cells::Layout::Ring { .. })), "{file} {pkg}");
    }
}

fn lattice_with_tqfp() -> String {
    let path = std::env::var("BALLMAP_LATTICE_TQFP")
        .unwrap_or_else(|_| format!("{}/projects/msxdoc/fpga/lattice/ecp5/fpga-sc-02034-3-0-ecp5u-45-pinout.csv", std::env::var("HOME").unwrap_or_default()));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("Lattice pinout {path} unreadable ({e}); set BALLMAP_LATTICE_TQFP"))
}

#[test]
fn the_lattice_tqfp144_is_a_ring_of_36_per_side_that_fits_its_page() {
    let text = lattice_with_tqfp();
    let pkg = pinout::read_pinout(&text, "TQFP144").unwrap();
    assert_eq!(cells::layout_of(&pkg), Ok(cells::Layout::Ring { per_side: 36 }));
    let sc = ring_scene(&pkg);
    // 38 x 38 cells at the grid pitch, plus the legend.
    assert!(sc.w > 38.0 * scene::PITCH && sc.h > 38.0 * scene::PITCH, "{} x {}", sc.w, sc.h);
    let s = svg::write_svg(&sc);
    assert!(s.contains("144 pins, 36 per side"));
}

/// Every leaded package of every vendor's files on disk draws without an error (every text fits its cell).
#[test]
fn every_leaded_package_on_disk_draws() {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut files: Vec<std::path::PathBuf> = vec![];
    for dir in ["lattice/ecp5", "gowin", "altera/cyclone3", "altera/cyclone4e", "altera/max10", "efinix/trion"] {
        if let Ok(rd) = std::fs::read_dir(format!("{home}/projects/msxdoc/fpga/{dir}")) {
            files.extend(rd.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| matches!(e.to_str(), Some("csv" | "xlsx" | "xls" | "txt")))));
        }
    }
    assert!(files.len() > 10, "{} pinout files found", files.len());
    let mut rings = 0;
    let mut vendors = std::collections::BTreeSet::new();
    for f in files {
        let Ok(src) = pinout::load(f.to_str().unwrap()) else { continue };
        let Ok(list) = pinout::list_source(&src) else { continue };
        for info in list.into_iter().filter(|i| i.ring) {
            let pkg = pinout::read_source(&src, Some(&info.name)).unwrap_or_else(|e| panic!("{} {}: {e}", f.display(), info.name));
            assert!(matches!(cells::layout_of(&pkg), Ok(cells::Layout::Ring { .. })), "{} {}", f.display(), info.name);
            let _ = ring_scene(&pkg);
            rings += 1;
            vendors.insert(pkg.vendor.name());
        }
    }
    assert!(rings >= 20, "{rings} leaded packages drawn");
    for v in [Vendor::Lattice, Vendor::Altera, Vendor::Gowin, Vendor::Efinix] {
        assert!(vendors.contains(v.name()), "no leaded package of {} was drawn", v.name());
    }
}
