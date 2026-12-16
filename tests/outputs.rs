//! The SVG, PNG and PDF writers and the text fit, on the made-up example: no vendor data and no poppler needed.
//! (The same checks on the real Lattice CABGA554, with pdftotext, are in `golden.rs`.)
use ballmap::{cells, font, groups, pinout, pins, png, scene, svg};

const TINY: &str = include_str!("../examples/tiny-pinout.csv");

fn font() -> font::Font {
    font::Font::system().expect("a sans-serif font (see font::FAMILIES)")
}

/// The 15 balls of TINY15, each with a net of its own; some names are long, to make the text fit work.
fn cells_with(nets: impl Fn(usize, &str) -> String) -> Vec<cells::Cell> {
    let pkg = pinout::read_pinout(TINY, "TINY15").unwrap();
    let csv = format!("ball,net\n{}", pkg.balls.keys().enumerate().map(|(i, b)| format!("{b},{}\n", nets(i, b))).collect::<String>());
    let p = pins::read_pins(&csv, &pkg).unwrap();
    cells::build_cells(&pkg, &p).0
}

fn long_nets(i: usize, _b: &str) -> String {
    match i % 3 {
        0 => format!("SDRAM_DATA_BUS_LANE_{i}_N"),
        1 => format!("VIDEO_PIXEL_CLOCK_{i}"),
        _ => format!("N{i}"),
    }
}

fn scene_of(cs: &[cells::Cell]) -> scene::Scene {
    scene::build_scene(cs, &groups::colourise(cs, &[]).unwrap(), "t", "TINY15", &font()).unwrap()
}

#[test]
fn svg_is_wellformed_and_has_every_ball_and_the_empty_position() {
    let cs = cells_with(long_nets);
    let s = svg::write_svg(&scene_of(&cs));
    assert!(s.starts_with("<svg") && s.trim_end().ends_with("</svg>"));
    assert_eq!(s.matches("NO BALL</text>").count(), 1, "TINY15 has one empty position (D4)");
    for c in &cs {
        assert!(s.contains(&format!(">{}</text>", c.ball)), "{}", c.ball);
    }
}

#[test]
fn png_is_as_large_as_the_scene_and_pdf_is_one_page() {
    let sc = scene_of(&cells_with(long_nets));
    let svg_text = svg::write_svg(&sc);
    let (bytes, w, h) = png::svg_to_png(&svg_text).unwrap();
    assert_eq!((w, h), (sc.w as u32, sc.h as u32));
    assert_eq!(&bytes[1..4], b"PNG");
    let pdf = ballmap::pdf::svg_to_pdf(&svg_text).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // The page tree says one page (a PDF without poppler: the writer's own object text).
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Type /Pages") && text.contains("/Count 1"), "a one-page PDF");
}

#[test]
fn all_three_writers_use_the_same_font_and_refuse_another() {
    let fam = font().family;
    assert_eq!(png::family().unwrap(), fam);
    assert_eq!(ballmap::pdf::family().unwrap(), fam);
    let s = svg::write_svg(&scene_of(&cells_with(long_nets)));
    assert!(s.contains(&format!("font-family=\"{fam}\"")));
    let other = s.replacen(&format!("font-family=\"{fam}\""), "font-family=\"Nonesuch\"", 1);
    assert!(png::svg_to_png(&other).is_err() && ballmap::pdf::svg_to_pdf(&other).is_err());
}

#[test]
fn every_text_is_on_the_page_and_left_of_the_legend() {
    let sc = scene_of(&cells_with(long_nets));
    let lx = sc.items.iter().find_map(|i| match i {
        scene::Item::Text { x, s, .. } if s == "Legend" => Some(*x),
        _ => None,
    });
    let lx = lx.expect("legend title");
    let f = font();
    for it in &sc.items {
        let (l, r, b, x0) = match it {
            scene::Item::Rect { x, y, w, h, .. } | scene::Item::Hatch { x, y, w, h, .. } => (*x, x + w, y + h, *x),
            scene::Item::Text { x, y, s, size, bold, center, .. } => {
                let w = f.width(s, *size, *bold);
                if *center { (x - w / 2.0, x + w / 2.0, *y, *x) } else { (*x, x + w, *y, *x) }
            }
            scene::Item::Circle { cx, cy, r, .. } => (cx - r, cx + r, cy + r, *cx),
        };
        assert!(l >= 0.0 && r <= sc.w && b <= sc.h, "{it:?} outside the {} x {} page", sc.w, sc.h);
        assert!(x0 >= lx || r <= lx, "{it:?} runs under the legend (x = {lx})");
    }
}

#[test]
fn a_net_is_wrapped_by_measured_width_and_no_piece_is_lost() {
    let cs = cells_with(long_nets);
    let s = svg::write_svg(&scene_of(&cs));
    for c in cs.iter().filter(|c| !c.net.is_empty()) {
        let (lines, _) = scene::fit_net(&c.net, &font(), 6.6, scene::MAX_W).unwrap();
        for l in &lines {
            assert!(s.contains(&format!(">{l}</text>")), "line {l} of net {} of ball {} is not in the SVG", c.net, c.ball);
        }
        // The lines, joined, give the net back (a break at an underscore keeps its underscore).
        assert_eq!(lines.concat(), c.net);
    }
}

#[test]
fn a_planted_truncated_net_is_caught_by_the_same_check() {
    let cs = cells_with(long_nets);
    let mut cut = cs.clone();
    let i = cut.iter().position(|c| c.net.starts_with("SDRAM_DATA")).unwrap();
    let ball = cut[i].ball.clone();
    cut[i].net.truncate(5); // SDRAM_DATA_BUS_LANE_0_N -> SDRAM
    let s = svg::write_svg(&scene_of(&cut));
    let (lines, _) = scene::fit_net(&cs[i].net, &font(), 6.6, scene::MAX_W).unwrap();
    assert!(lines.iter().any(|l| !s.contains(&format!(">{l}</text>"))), "the truncation of ball {ball} must be visible");
}
