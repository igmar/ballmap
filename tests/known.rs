//! The built-in package layouts (src/known.rs): consistency, and agreement with the vendor file.
mod common;
use ballmap::{packages, pinout, vendor::Vendor};

fn lattice() -> String {
    common::read("lattice/ecp5/ecp5u85pinout.csv")
}

#[test]
fn counts_of_the_known_packages() {
    let want = [("CABGA256", 256, 0), ("CSFBGA285", 285, 39), ("CABGA381", 381, 19), ("CABGA554", 554, 122), ("CABGA756", 756, 268)];
    for (name, balls, empty) in want {
        let k = packages::find(Vendor::Lattice, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!(packages::balls(k).len(), balls, "{name} balls");
        assert_eq!(packages::empty_positions(k), empty, "{name} empty positions");
        assert!(k.rows.iter().all(|(_, c)| c.len() == k.rows[0].1.len()), "{name}: rows of different length");
    }
    assert!(packages::find(Vendor::Lattice, "TQFP144").is_none());
}

#[test]
fn cabga554_has_two_empty_rows_and_channels() {
    let k = packages::find(Vendor::Lattice, "CABGA554").unwrap();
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
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn every_known_package_matches_the_lattice_file() {
    let text = lattice();
    for info in pinout::list_packages(&text).unwrap() {
        let name = info.name;
        if let Some(_k) = packages::find(Vendor::Lattice, &name) {
            let pkg = pinout::read_pinout(&text, &name).unwrap();
            assert_eq!(packages::compare(&pkg), None, "{name}");
        }
    }
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn planted_missing_and_extra_ball_are_named() {
    let text = lattice();
    let mut pkg = pinout::read_pinout(&text, "CABGA554").unwrap();
    let pb = pkg.balls.get("A2").unwrap().clone();
    pkg.balls.remove("A2");
    pkg.balls.insert("G5".into(), pb);
    let msg = packages::compare(&pkg).expect("a changed ball set must be reported");
    assert!(msg.contains("G5") && msg.contains("A2"), "{msg}");
}

#[test]
fn counts_of_the_known_amd_packages() {
    let want = [("FTG256", 256, 0), ("CPG236", 238, 123), ("CSG325", 324, 0), ("FGG484", 484, 0), ("FBG484", 484, 0)];
    for (name, balls, empty) in want {
        let k = packages::find(Vendor::Amd, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!(packages::balls(k).len(), balls, "{name} balls");
        assert_eq!(packages::empty_positions(k), empty, "{name} empty positions");
    }
    // CPG236 is a perimeter array: its centre block has no balls (D4 and E8 empty, A1 and W19 present).
    let k = packages::find(Vendor::Amd, "CPG236").unwrap();
    let b = packages::balls(k);
    assert!(!b.contains("D4") && !b.contains("E8") && b.contains("A1") && b.contains("W19"));
    // Same package name, different vendors: the name alone does not pick a layout.
    assert!(packages::find_named("CABGA256").len() == 1 && packages::find(Vendor::Amd, "CABGA256").is_none());
}

#[test]
fn counts_of_the_known_altera_packages() {
    let want = [("F256", 256, 0), ("U256", 256, 0), ("F484", 484, 0), ("U484", 484, 0), ("M164", 164, 61)];
    for (name, balls, empty) in want {
        let k = packages::find(Vendor::Altera, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!(packages::balls(k).len(), balls, "{name} balls");
        assert_eq!(packages::empty_positions(k), empty, "{name} empty positions");
    }
    // F780 has 780 balls in a 28 x 28 grid: four positions have none.
    let k = packages::find(Vendor::Altera, "F780").unwrap();
    assert_eq!((packages::balls(k).len(), packages::empty_positions(k)), (780, 4));
    // Packages seen in one device file only are not built in.
    assert!(packages::find(Vendor::Altera, "F324").is_none() && packages::find(Vendor::Altera, "U324").is_none());
}

#[test]
fn counts_of_the_known_gowin_packages() {
    let want = [("MG160", 160, 36), ("UG169", 169, 0), ("MG196", 196, 0), ("PG256", 256, 0), ("UG324", 324, 0), ("PG484", 484, 0)];
    for (name, balls, empty) in want {
        let k = packages::find(Vendor::Gowin, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!(packages::balls(k).len(), balls, "{name} balls");
        assert_eq!(packages::empty_positions(k), empty, "{name} empty positions");
    }
    // MG160 is a 14 x 14 array with an empty 6 x 6 centre (rows E to K, columns 5 to 10).
    let b = packages::balls(packages::find(Vendor::Gowin, "MG160").unwrap());
    assert!(b.contains("A1") && b.contains("P14") && !b.contains("G7") && !b.contains("K8") && b.contains("L8"));
    // Packages seen in one device file only are not built in; the same name in two vendors is two entries.
    assert!(packages::find(Vendor::Gowin, "UG256").is_none() && packages::find(Vendor::Gowin, "MG100").is_none());
}

#[test]
fn counts_of_the_known_efinix_packages() {
    let want = [("F49", 49), ("F81", 81), ("F169", 169), ("F256", 256), ("F324", 324), ("F400", 400), ("F484", 484), ("F576", 576)];
    for (name, balls) in want {
        let k = packages::find(Vendor::Efinix, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!(packages::balls(k).len(), balls, "{name} balls");
        assert_eq!(packages::empty_positions(k), 0, "{name}: a full matrix");
    }
    assert!(packages::find(Vendor::Efinix, "W80").is_none(), "seen in one device file only");
}

/// The finding of the ball-naming survey: packages with a full matrix of the same size use the same ball names in
/// every vendor (JEDEC lettering). Checked on the built-in layouts of all five vendors.
#[test]
fn full_matrices_of_one_size_have_one_set_of_names_in_every_vendor() {
    let sets = |names: &[(Vendor, &str)]| -> Vec<std::collections::BTreeSet<String>> {
        names.iter().map(|(v, n)| packages::balls(packages::find(*v, n).unwrap_or_else(|| panic!("{n}")))).collect()
    };
    let all_equal = |v: Vec<std::collections::BTreeSet<String>>| v.windows(2).all(|w| w[0] == w[1]);
    // 16 x 16 = 256 balls
    assert!(all_equal(sets(&[(Vendor::Lattice, "CABGA256"), (Vendor::Amd, "FTG256"), (Vendor::Altera, "F256"), (Vendor::Altera, "U256"), (Vendor::Gowin, "PG256"), (Vendor::Efinix, "F256")])));
    // 18 x 18 = 324 balls (AMD's CSG325 has 324)
    assert!(all_equal(sets(&[(Vendor::Amd, "CSG325"), (Vendor::Gowin, "UG324"), (Vendor::Efinix, "F324")])));
    // 22 x 22 = 484 balls
    assert!(all_equal(sets(&[(Vendor::Amd, "FGG484"), (Vendor::Amd, "FBG484"), (Vendor::Altera, "F484"), (Vendor::Altera, "U484"), (Vendor::Gowin, "PG484"), (Vendor::Efinix, "F484")])));
    // 13 x 13 = 169 balls
    assert!(all_equal(sets(&[(Vendor::Gowin, "UG169"), (Vendor::Efinix, "F169")])));
}

#[test]
fn counts_of_the_newer_amd_and_efinix_packages() {
    // AMD: more 7-series packages (Spartan-7, Zynq-7000, Kintex-7) and four Zynq UltraScale+ ones; all full matrices.
    let amd = [
        ("CLG400", 400), ("CSGA225", 225), ("CSGA324", 324), ("CPGA196", 196), ("FTGB196", 196), ("FBG676", 676), ("FFG676", 676), ("FGGA676", 676),
        ("FGGA484", 484), ("FBG900", 900), ("FFG900", 900), ("FFG901", 900), ("FFG1156", 1156), ("SBVA484", 484), ("SFVA625", 625), ("SFVC784", 784), ("FFVB1156", 1156),
    ];
    for (name, balls) in amd {
        let k = packages::find(Vendor::Amd, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!((packages::balls(k).len(), packages::empty_positions(k)), (balls, 0), "{name}");
    }
    // A package name can be in several families of a vendor: Efinix F256 is a Trion, a Titanium and a Topaz package.
    let fams: Vec<&str> = packages::find_all(Vendor::Efinix, "F256").iter().map(|k| k.family).collect();
    assert!(fams.len() >= 2 && fams.contains(&"Trion") && fams.contains(&"Titanium"), "{fams:?}");
    for (name, balls) in [("J361", 361), ("G400", 400), ("N900", 900), ("N1156", 1156), ("K484", 484), ("C529", 529), ("F100S3F2", 100)] {
        let k = packages::find(Vendor::Efinix, name).unwrap_or_else(|| panic!("{name} not built in"));
        assert_eq!((packages::balls(k).len(), packages::empty_positions(k)), (balls, 0), "{name}");
    }
}

/// More sizes of the cross-vendor finding, from the AMD and Efinix families added later.
#[test]
fn more_full_matrices_have_one_set_of_names_in_every_vendor() {
    let all = |v: Vendor, n: &str| -> Vec<std::collections::BTreeSet<String>> {
        let found = packages::find_all(v, n);
        assert!(!found.is_empty(), "{n} not built in");
        found.iter().map(|k| packages::balls(k)).collect()
    };
    let same = |list: &[(Vendor, &str)]| {
        let sets: Vec<_> = list.iter().flat_map(|(v, n)| all(*v, n)).collect();
        assert!(sets.windows(2).all(|w| w[0] == w[1]), "{list:?}");
    };
    same(&[(Vendor::Amd, "CPGA196"), (Vendor::Amd, "FTGB196"), (Vendor::Gowin, "MG196")]); // 14 x 14
    same(&[(Vendor::Amd, "CSGA225"), (Vendor::Efinix, "F225")]); // 15 x 15
    same(&[(Vendor::Amd, "CLG400"), (Vendor::Efinix, "F400"), (Vendor::Efinix, "G400")]); // 20 x 20
    same(&[(Vendor::Amd, "FBG676"), (Vendor::Amd, "FFG676"), (Vendor::Amd, "FGGA676"), (Vendor::Efinix, "N676")]); // 26 x 26
    same(&[(Vendor::Amd, "FBG900"), (Vendor::Amd, "FFG900"), (Vendor::Amd, "FFG901"), (Vendor::Efinix, "N900")]); // 30 x 30
    same(&[(Vendor::Amd, "FFG1156"), (Vendor::Amd, "FFVB1156"), (Vendor::Efinix, "N1156")]); // 34 x 34
    same(&[(Vendor::Amd, "SBVA484"), (Vendor::Amd, "FGGA484"), (Vendor::Efinix, "J484"), (Vendor::Efinix, "K484"), (Vendor::Efinix, "L484"), (Vendor::Efinix, "N484")]); // 22 x 22
}
