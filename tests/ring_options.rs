//! Rectangular pin rings, the exposed pad, and the output scale: made-up packages of `examples/tiny-pinout.csv`.
use ballmap::{cells, font, groups, pinout, png, scene, svg};
use std::process::{Command, Output};

const TINY: &str = include_str!("../examples/tiny-pinout.csv");

fn pkg(name: &str) -> pinout::Package {
    pinout::read_pinout(TINY, name).unwrap()
}

fn names(p: &pinout::Package) -> Vec<&str> {
    p.balls.keys().map(String::as_str).collect()
}

fn scene_of(p: &pinout::Package, view: scene::View) -> scene::Scene {
    let cs = cells::package_cells(p);
    let col = groups::colourise_banks(&cs);
    scene::build_scene_with(&cs, &col, "t", &p.name, &font::Font::system().expect("a font"), &view).unwrap()
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ballmap")).args(args).output().unwrap()
}

#[test]
fn a_rectangular_ring_numbers_counter_clockwise_along_unequal_sides() {
    // 6 pins on the top and bottom, 4 on the left and right: an 8 x 6 grid of cells with empty corners.
    let pos = |k| cells::ring_position_rect(k, 6, 4);
    assert_eq!((pos(1), pos(4)), ((0, 1), (0, 4)), "down the left side");
    assert_eq!((pos(5), pos(10)), ((1, 5), (6, 5)), "along the bottom, left to right");
    assert_eq!((pos(11), pos(14)), ((7, 4), (7, 1)), "up the right side");
    assert_eq!((pos(15), pos(20)), ((6, 0), (1, 0)), "back along the top, right to left");
    let all: std::collections::BTreeSet<_> = (1..=20).map(pos).collect();
    assert_eq!(all.len(), 20);
    // A square ring is the special case.
    assert!((1..=16).all(|k| cells::ring_position(k, 4) == cells::ring_position_rect(k, 4, 4)));
}

#[test]
fn the_sides_are_checked_against_the_pin_count() {
    let p = pkg("TINYRECT");
    let shape = |sides| cells::ring_shape_of_names(&p.name, names(&p), sides);
    // Without the sides a ring is square: 20 pins are 5 per side.
    let sq = shape(None).unwrap().unwrap();
    assert_eq!((sq.across, sq.down, sq.pins), (5, 5, 20));
    let r = shape(Some((6, 4))).unwrap().unwrap();
    assert_eq!((r.across, r.down), (6, 4));
    let e = shape(Some((7, 4))).unwrap_err();
    assert!(e.contains("20 pins do not fit 7 across and 4 down"), "{e}");
    let e = shape(Some((9, 1))).unwrap_err();
    assert!(e.contains("at least 2 pins"), "{e}");
    // Eighteen pins are not a square ring, and the message names the way out.
    let info = pinout::PackageInfo::from_balls("X18".into(), (1..=18).map(|k| k.to_string()).collect::<Vec<_>>().iter().map(String::as_str));
    assert!(!info.drawable() && info.why.contains("--ring-sides"), "{}", info.why);
}

#[test]
fn a_rectangular_ring_scene_is_wider_than_tall() {
    let p = pkg("TINYRECT");
    let sq = scene_of(&p, scene::View::package("TINYRECT"));
    let rect = scene_of(&p, scene::View::package("TINYRECT").with_ring_sides(6, 4));
    // 7 x 7 cells against 8 x 6: the page is wider by a column and lower by a row (the legend sets a floor on the height).
    assert!(rect.w > sq.w && rect.h <= sq.h, "{} x {} against {} x {}", rect.w, rect.h, sq.w, sq.h);
    let s = svg::write_svg(&rect);
    assert!(s.contains("20 pins, 6 across and 4 down"));
}

#[test]
fn an_exposed_pad_is_drawn_in_the_body_not_in_the_ring() {
    // TINYQFNEP lists the pad as `EP`; TINYQFN17 as pin 17 of 17 (one more than a multiple of 4).
    for (name, pad) in [("TINYQFNEP", "EP"), ("TINYQFN17", "17")] {
        let p = pkg(name);
        let sh = cells::ring_shape_of_names(name, names(&p), None).unwrap().unwrap();
        assert_eq!((sh.across, sh.down, sh.pins, sh.pad.as_deref()), (4, 4, 16, Some(pad)), "{name}");
        assert_eq!(cells::layout_of(&p), Ok(cells::Layout::Ring { per_side: 4 }));
        let s = svg::write_svg(&scene_of(&p, scene::View::package(name)));
        assert!(s.contains("16 pins, 4 per side, exposed pad") && s.contains(">exposed pad<"), "{name}");
        assert!(s.contains(&format!(">{pad}<")), "the pad cell carries its name {pad}");
    }
    // The pad of the second package is pin 17 only because the numbering 1..17 ends one past a multiple of 4: a package
    // whose pins are 1..16 and 18 is not a ring.
    let mut gap = pkg("TINYQFN17");
    gap.balls.remove("17");
    gap.balls.insert("19".into(), pkg("TINYQFN17").balls["17"].clone());
    assert!(cells::layout_error(&gap).unwrap().contains("not 1 to"));
}

#[test]
fn the_scale_multiplies_the_page_in_svg_png_and_pdf() {
    let sc = scene_of(&pkg("TINYQFP"), scene::View::package("TINYQFP"));
    let one = png::svg_to_png(&svg::write_svg(&sc)).unwrap();
    let half = png::svg_to_png(&svg::write_svg_scaled(&sc, 0.5)).unwrap();
    assert_eq!((one.1, one.2), (sc.w as u32, sc.h as u32));
    assert!((half.1 as f64 - sc.w / 2.0).abs() <= 1.0 && (half.2 as f64 - sc.h / 2.0).abs() <= 1.0, "{} x {} for {} x {}", half.1, half.2, sc.w, sc.h);
    let s = svg::write_svg_scaled(&sc, 2.0);
    assert!(s.contains(&format!("width=\"{}\"", sc.w * 2.0)) && s.contains(&format!("viewBox=\"0 0 {} {}\"", sc.w, sc.h)), "the viewBox keeps the drawing");
}

#[test]
fn the_command_line_takes_ring_sides_and_scale() {
    let pinout = format!("{}/examples/tiny-pinout.csv", env!("CARGO_MANIFEST_DIR"));
    let dir = env!("CARGO_TARGET_TMPDIR");
    let o = run(&["--pinout", &pinout, "--package", "TINYRECT", "--ring-sides", "6,4", "--formats", "svg", "--scale", "0.5", "--out", &format!("{dir}/cli-rect")]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("20 pins, 6 across and 4 down"));
    let svg = std::fs::read_to_string(format!("{dir}/cli-rect.svg")).unwrap();
    assert!(svg.contains("viewBox=\"0 0 ") && !svg.contains("width=\"0\""));
    for (args, want) in [
        (vec!["--ring-sides", "6"], "expected ACROSS,DOWN"),
        (vec!["--ring-sides", "a,4"], "is not a number"),
        (vec!["--ring-sides", "7,4"], "do not fit"),
        (vec!["--scale", "0"], "outside 0.1 to 4"),
        (vec!["--scale", "5"], "outside 0.1 to 4"),
    ] {
        let mut a = vec!["--pinout", pinout.as_str(), "--package", "TINYRECT"];
        a.extend(args);
        let o = run(&a);
        assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains(want), "{a:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    let l = run(&["--pinout", &pinout, "--list-packages"]);
    let t = String::from_utf8_lossy(&l.stdout).to_string();
    assert!(t.contains("TINYQFNEP: 17 balls, leaded, pin ring of 4 per side"), "{t}");
}
