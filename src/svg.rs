//! SVG writer for a scene.
use crate::scene::*;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn col((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

pub fn write_svg(sc: &Scene) -> String {
    write_svg_scaled(sc, 1.0)
}

/// The SVG with its width and height multiplied by `scale`; the drawing (the viewBox) is the same, so the PNG and the PDF
/// made from it are as much larger or smaller.
pub fn write_svg_scaled(sc: &Scene, scale: f64) -> String {
    let (vw, vh) = (sc.w, sc.h);
    let (w, h) = ((vw * scale * 100.0).round() / 100.0, (vh * scale * 100.0).round() / 100.0);
    let mut o = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {vw} {vh}\" font-family=\"{f}\">\n<title>{t}</title>\n<rect width=\"{vw}\" height=\"{vh}\" fill=\"#ffffff\"/>\n",
        t = esc(&sc.title), f = esc(&sc.font_family)
    );
    let mut nh = 0;
    for it in &sc.items {
        match it {
            Item::Rect { x, y, w, h, fill, stroke, sw } => o += &format!(
                "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"{sw}\"/>\n",
                col(*fill), col(*stroke)
            ),
            Item::Circle { cx, cy, r, fill } => o += &format!("<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{r}\" fill=\"{}\"/>\n", col(*fill)),
            Item::Hatch { x, y, w, h, color } => {
                nh += 1;
                let mut d = String::new();
                let mut k = -*h;
                while k < *w {
                    d += &format!("M{:.2} {:.2}L{:.2} {:.2}", x + k, y + h, x + k + h, y);
                    k += 5.0;
                }
                o += &format!(
                    "<clipPath id=\"h{nh}\"><rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\"/></clipPath><path clip-path=\"url(#h{nh})\" d=\"{d}\" stroke=\"{}\" stroke-width=\"0.6\" fill=\"none\"/>\n",
                    col(*color)
                );
            }
            Item::Text { x, y, s, size, bold, color, center } => o += &format!(
                "<text x=\"{x:.2}\" y=\"{y:.2}\" font-size=\"{size}\"{}{} fill=\"{}\">{}</text>\n",
                if *bold { " font-weight=\"bold\"" } else { "" },
                if *center { " text-anchor=\"middle\"" } else { "" },
                col(*color), esc(s)
            ),
        }
    }
    o + "</svg>\n"
}
