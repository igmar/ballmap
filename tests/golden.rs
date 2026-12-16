mod common;
use ballmap::{cells, font, groups, pinout, pins, png, scene, svg};
use std::collections::BTreeMap;

/// The Lattice ECP5U-85 pinout (needs the data folder, see `tests/common/mod.rs`).
fn lattice() -> Option<String> {
    Some(common::read("lattice/ecp5/ecp5u85pinout.csv"))
}

fn run(pins_csv: &str) -> anyhow::Result<Vec<cells::Cell>> {
    let pkg = pinout::read_pinout(&lattice().expect("lattice file"), "CABGA554")?;
    let p = pins::read_pins(pins_csv, &pkg)?;
    Ok(cells::build_cells(&pkg, &p).0)
}

fn font() -> font::Font {
    font::Font::system().expect("a sans-serif font (see font::FAMILIES)")
}

fn scene_of(cs: &[cells::Cell], col: &groups::Colouring) -> scene::Scene {
    scene::build_scene(cs, col, "t", "CABGA554", &font()).unwrap()
}

fn diff(got: &str, want: &str) -> Vec<String> {
    let g: BTreeMap<&str, &str> = got.lines().skip(1).map(|l| (l.split(',').next().unwrap(), l)).collect();
    let w: BTreeMap<&str, &str> = want.lines().skip(1).map(|l| (l.split(',').next().unwrap(), l)).collect();
    let mut d = vec![];
    for (b, l) in &w {
        if g.get(b) != Some(l) {
            d.push(format!("ball {b}: want {l}, got {}", g.get(b).unwrap_or(&"<none>")));
        }
    }
    for b in g.keys() {
        if !w.contains_key(b) {
            d.push(format!("ball {b}: not in golden"));
        }
    }
    d
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn golden_cells_match_v4() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let d = diff(&cells::cells_csv(&cs), include_str!("golden/v4_cells.csv"));
    assert!(d.is_empty(), "{d:#?}");
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn planted_swap_is_named() {
    let pins = include_str!("golden/v4_pins.csv");
    let swapped = pins
        .replace("A2,SDRAM_RAS_N", "A2,@@")
        .replace("A4,CART_SLTSL1_N", "A4,SDRAM_RAS_N")
        .replace("A2,@@", "A2,CART_SLTSL1_N");
    let cs = run(&swapped).unwrap();
    let d = diff(&cells::cells_csv(&cs), include_str!("golden/v4_cells.csv"));
    assert_eq!(d.len(), 2, "{d:#?}");
    assert!(d[0].contains("A2") && d[1].contains("A4"));
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn counts_and_grid() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    assert_eq!(cs.len(), 554);
    assert_eq!(cells::no_ball_count(&cs), 122);
    let rows = cells::row_labels(&cs);
    assert_eq!(rows.len(), 26);
    assert_eq!(rows.join(","), "A,B,C,D,E,F,G,H,J,K,L,M,N,P,R,T,U,V,W,Y,AA,AB,AC,AD,AE,AF");
    assert_eq!(cells::max_col(&cs), 26);
    let n = |k: cells::Kind| cs.iter().filter(|c| c.kind == k).count();
    assert_eq!(n(cells::Kind::Power), 255);
    assert_eq!(n(cells::Kind::Used), 246);
    assert_eq!(n(cells::Kind::Unused), 24);
    assert_eq!(n(cells::Kind::Reserved), 12);
    assert_eq!(n(cells::Kind::Nc), 17);
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn svg_is_wellformed_and_has_every_ball() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let s = svg::write_svg(&scene_of(&cs, &groups::colourise(&cs, &[]).unwrap()));
    assert!(s.starts_with("<svg") && s.trim_end().ends_with("</svg>"));
    assert_eq!(s.matches("NO BALL</text>").count(), 122);
    for c in &cs {
        assert!(s.contains(&format!(">{}</text>", c.ball)), "{}", c.ball);
    }
}

fn legend_of(ov: &[groups::Override]) -> (String, Vec<String>) {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let col = groups::colourise(&cs, ov).unwrap();
    (svg::write_svg(&scene_of(&cs, &col)), col.warnings)
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn override_makes_one_group() {
    let ov = [groups::parse_group_arg("vid=ADV_D0,ADV_D1").unwrap()];
    let (s, w) = legend_of(&ov);
    assert!(s.contains(">vid: 2 balls</text>"), "legend lacks vid: 2");
    assert!(w.is_empty());
    let (s0, _) = legend_of(&[]);
    assert!(!s0.contains(">vid: 2"));
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn override_unmatched_warns() {
    let (_, w) = legend_of(&[groups::parse_group_arg("x=NO_SUCH_NET").unwrap()]);
    assert_eq!(w.len(), 1);
    assert!(w[0].contains("NO_SUCH_NET"));
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn net_in_two_groups_is_error() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let ov = [groups::parse_group_arg("a=ADV_D0").unwrap(), groups::parse_group_arg("b=ADV_D*").unwrap()];
    let e = groups::colourise(&cs, &ov).unwrap_err().to_string();
    assert!(e.contains("ADV_D0") && e.contains('a') && e.contains('b'), "{e}");
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn png_size_equals_svg_size() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let sc = scene_of(&cs, &groups::colourise(&cs, &[]).unwrap());
    let (bytes, w, h) = png::svg_to_png(&svg::write_svg(&sc)).unwrap();
    assert_eq!((w, h), (sc.w as u32, sc.h as u32));
    assert_eq!((w, h), (2448, 2010));
    assert_eq!(&bytes[1..4], b"PNG");
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn input_errors_name_the_item() {
    let l = lattice().unwrap();
    let e = pinout::read_pinout(&l, "CABGA999").unwrap_err().to_string();
    assert!(e.contains("CABGA999"));
    let pkg = pinout::read_pinout(&l, "CABGA554").unwrap();
    let p = include_str!("golden/v4_pins.csv");
    let e = pins::read_pins(&format!("{p}ZZ99,X\n"), &pkg).unwrap_err().to_string();
    assert!(e.contains("ZZ99"), "{e}");
    let e = pins::read_pins(&format!("{p}A2,X\n"), &pkg).unwrap_err().to_string();
    assert!(e.contains("A2") && e.contains("twice"), "{e}");
    let dropped: String = p.lines().filter(|l| !l.starts_with("B5,")).collect::<Vec<_>>().join("\n");
    let e = pins::read_pins(&dropped, &pkg).unwrap_err().to_string();
    assert!(e.contains("B5"), "{e}");
}

fn pdf_text(sc: &scene::Scene, name: &str) -> (String, String) {
    let bytes = ballmap::pdf::svg_to_pdf(&svg::write_svg(sc)).unwrap();
    let path = format!("{}/{name}.pdf", env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(&path, bytes).unwrap();
    let run = |cmd: &str, args: &[&str]| {
        let o = std::process::Command::new(cmd).args(args).output().unwrap_or_else(|e| panic!("{cmd} needed: {e}"));
        String::from_utf8_lossy(&o.stdout).to_string()
    };
    (run("pdfinfo", &[&path]), run("pdftotext", &["-raw", &path, "-"]))
}

/// Cell data that pdftotext must show: every ball and every wrapped net line.
fn missing_in(text: &str, cs: &[cells::Cell]) -> Vec<String> {
    let lines: std::collections::HashSet<&str> = text.split_whitespace().collect();
    let mut m = vec![];
    for c in cs {
        if !lines.contains(c.ball.as_str()) {
            m.push(format!("ball {}", c.ball));
        }
        if !c.net.is_empty() {
            for l in scene::fit_net(&c.net, &font(), 6.6, scene::MAX_W).unwrap().0 {
                if !lines.contains(l.as_str()) {
                    m.push(format!("net {} of {} (line {l})", c.net, c.ball));
                }
            }
        }
    }
    m
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn pdf_has_one_page_and_all_cell_text() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let sc = scene_of(&cs, &groups::colourise(&cs, &[]).unwrap());
    let (info, text) = pdf_text(&sc, "ok");
    assert!(info.contains("Pages:           1"), "{info}");
    let m = missing_in(&text, &cs);
    assert!(m.is_empty(), "{} missing, first {:?}", m.len(), &m[..m.len().min(5)]);
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn planted_truncated_net_is_caught() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let mut cut = cs.clone();
    let i = cut.iter().position(|c| c.ball == "A2").unwrap();
    cut[i].net.truncate(5); // SDRAM_RAS_N -> SDRAM
    let sc = scene_of(&cut, &groups::colourise(&cut, &[]).unwrap());
    let (_, text) = pdf_text(&sc, "cut");
    let m = missing_in(&text, &cs);
    assert!(m.iter().any(|x| x.contains("A2")), "{m:?}");
}

// ---- N1: the page follows the grid ----

/// Every drawn item lies on the page; no grid item reaches the legend's column.
fn assert_layout(sc: &scene::Scene) {
    let lx = sc.items.iter().find_map(|i| match i {
        scene::Item::Text { x, s, .. } if s == "Legend" => Some(*x),
        _ => None,
    }).expect("legend title");
    let f = font();
    for it in &sc.items {
        let (l, r, b) = match it {
            scene::Item::Rect { x, y, w, h, .. } | scene::Item::Hatch { x, y, w, h, .. } => (*x, x + w, y + h),
            scene::Item::Text { x, y, s, size, bold, center, .. } => {
                let w = f.width(s, *size, *bold);
                if *center { (x - w / 2.0, x + w / 2.0, *y) } else { (*x, x + w, *y) }
            }
            scene::Item::Circle { cx, cy, r, .. } => (cx - r, cx + r, cy + r),
        };
        assert!(l >= 0.0 && r <= sc.w && b <= sc.h, "{it:?} outside the {} x {} page", sc.w, sc.h);
        // A grid item starts left of the legend column; it must also end left of it (the legend's own items start at lx).
        let in_legend = match it {
            scene::Item::Rect { x, .. } | scene::Item::Hatch { x, .. } | scene::Item::Text { x, .. } => *x >= lx,
            scene::Item::Circle { cx, .. } => *cx >= lx,
        };
        assert!(in_legend || r <= lx, "{it:?} runs under the legend (x = {lx})");
    }
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn big_grid_cabga756_fits_the_page() {
    let pkg = pinout::read_pinout(&lattice().unwrap(), "CABGA756").unwrap();
    let csv = format!("ball,net\n{}", pkg.balls.keys().map(|b| format!("{b},\n")).collect::<String>());
    let p = pins::read_pins(&csv, &pkg).unwrap();
    let (cs, _) = cells::build_cells(&pkg, &p);
    let sc = scene::build_scene(&cs, &groups::colourise(&cs, &[]).unwrap(), "t", "CABGA756", &font()).unwrap();
    assert!(cells::row_labels(&cs).len() >= 30 && cells::max_col(&cs) >= 30);
    assert!(sc.w > 2448.0 && sc.h > 2010.0, "{} x {}", sc.w, sc.h);
    assert_layout(&sc);
    // the last ball's cell is drawn
    let last = cs.last().unwrap();
    let s = svg::write_svg(&sc);
    assert!(s.contains(&format!(">{}</text>", last.ball)));
}

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn cabga554_page_and_layout() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let sc = scene_of(&cs, &groups::colourise(&cs, &[]).unwrap());
    assert_eq!((sc.w, sc.h), (2448.0, 2010.0));
    assert_layout(&sc);
}

// ---- N2: text fits its cell ----

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn every_cell_text_fits_its_cell() {
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let sc = scene_of(&cs, &groups::colourise(&cs, &[]).unwrap());
    let f = font();
    let ncol = cells::max_col(&cs) as f64;
    let mut n = 0;
    for it in &sc.items {
        let scene::Item::Text { x, y, s, size, bold, center, .. } = it else { continue };
        if *y < scene::Y0 || *x < scene::X0 || *x >= scene::X0 + ncol * scene::PITCH {
            continue; // title, headers, row labels, legend
        }
        let col = ((x - scene::X0) / scene::PITCH).floor();
        let row = ((y - scene::Y0) / scene::PITCH).floor();
        let (cl, cr) = (scene::X0 + col * scene::PITCH, scene::X0 + col * scene::PITCH + scene::CW);
        let cb = scene::Y0 + row * scene::PITCH + scene::CW;
        let w = f.width(s, *size, *bold);
        let (l, r) = if *center { (x - w / 2.0, x + w / 2.0) } else { (*x, x + w) };
        assert!(l >= cl && r <= cr - 1.0 && *y <= cb, "{s:?} ({size} px) leaves its cell: {l:.1}..{r:.1} of {cl:.1}..{cr:.1}, y {y} of {cb}");
        n += 1;
    }
    assert!(n > 1500, "only {n} cell texts checked");
}

#[test]
fn fit_shrinks_last_and_errors_when_hopeless() {
    let f = font();
    let (lines, sz) = scene::fit_net("LED_BOARD_ERROR", &f, 6.6, scene::MAX_W).unwrap();
    assert!(lines.len() >= 2 && sz == 6.6, "{lines:?} {sz}");
    let (lines, sz) = scene::fit_net("AAAAAAAAAAAAAAAAAA_B", &f, 6.6, scene::MAX_W).unwrap();
    assert!(sz < 6.6 && lines.iter().all(|l| f.width(l, sz, false) <= scene::MAX_W), "{lines:?} {sz}");
    assert!(scene::fit_net(&"W".repeat(60), &f, 6.6, scene::MAX_W).is_err());
}

// ---- N3: one font for SVG, PNG and PDF ----

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn svg_png_pdf_use_the_same_font() {
    let fam = font().family;
    assert_eq!(png::family().unwrap(), fam);
    assert_eq!(ballmap::pdf::family().unwrap(), fam);
    let cs = run(include_str!("golden/v4_pins.csv")).unwrap();
    let sc = scene_of(&cs, &groups::colourise(&cs, &[]).unwrap());
    assert!(svg::write_svg(&sc).contains(&format!("font-family=\"{fam}\"")));
    // the PDF embeds that family
    let path = format!("{}/font.pdf", env!("CARGO_TARGET_TMPDIR"));
    std::fs::write(&path, ballmap::pdf::svg_to_pdf(&svg::write_svg(&sc)).unwrap()).unwrap();
    let o = std::process::Command::new("pdffonts").arg(&path).output().expect("pdffonts needed");
    let out = String::from_utf8_lossy(&o.stdout).replace(' ', "");
    assert!(out.contains(&fam.replace(' ', "")), "{out}");
    // an SVG naming another font is refused by both writers
    let other = svg::write_svg(&sc).replacen(&format!("font-family=\"{fam}\""), "font-family=\"Nonesuch\"", 1);
    assert!(png::svg_to_png(&other).is_err() && ballmap::pdf::svg_to_pdf(&other).is_err());
}

#[test]
fn no_font_is_an_error() {
    assert!(font::pick([]).is_err());
    assert!(font::pick(["Comic Sans"]).is_err());
    assert_eq!(font::pick(["DejaVu Sans", "Arial"]).unwrap(), "Arial");
}

// ---- small ones ----

#[test]
#[ignore = "needs the vendors' pinout files: set BALLMAP_DATA (doc/testing.adoc)"]
fn net_on_nc_ball_and_bare_supply_ball_warn() {
    let pkg = pinout::read_pinout(&lattice().unwrap(), "CABGA554").unwrap();
    let mut p = pins::read_pins(include_str!("golden/v4_pins.csv"), &pkg).unwrap();
    let (cs, w) = cells::build_cells(&pkg, &p);
    assert!(w.is_empty(), "{w:?}");
    let nc = cs.iter().find(|c| c.kind == cells::Kind::Nc).unwrap().ball.clone();
    let pw = cs.iter().find(|c| c.kind == cells::Kind::Power).unwrap().ball.clone();
    p.insert(nc.clone(), "SOME_NET".into());
    p.insert(pw.clone(), String::new());
    let (_, w) = cells::build_cells(&pkg, &p);
    assert_eq!(w.len(), 2, "{w:?}");
    assert!(w.iter().any(|x| x.contains(&nc) && x.contains("SOME_NET")));
    assert!(w.iter().any(|x| x.contains(&pw)));
}

#[test]
fn palette_wrap_warns() {
    let mk = |n: usize| -> Vec<cells::Cell> {
        (0..n)
            .map(|i| {
                let (a, b) = ((b'A' + (i / 26) as u8) as char, (b'A' + (i % 26) as u8) as char);
                cells::Cell { ball: format!("A{}", i + 1), net: format!("{a}{b}_X"), function: "PT1A".into(), kind: cells::Kind::Used }
            })
            .collect()
    };
    let cs = mk(24);
    assert!(groups::colourise(&cs, &[]).unwrap().warnings.is_empty());
    let cs = mk(25);
    let w = groups::colourise(&cs, &[]).unwrap().warnings;
    assert_eq!(w.len(), 1, "{w:?}");
}
