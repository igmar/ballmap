//! One font choice for all writers, and text measuring for the layout.
use anyhow::{bail, Result};

/// Preferred families, first present wins.
pub const FAMILIES: [&str; 4] = ["Helvetica", "Arial", "Liberation Sans", "DejaVu Sans"];

/// The first preferred family among `present`; none present is an error.
pub fn pick<'a>(present: impl IntoIterator<Item = &'a str>) -> Result<String> {
    let present: Vec<&str> = present.into_iter().collect();
    if present.is_empty() {
        bail!("no system fonts found: the text would be missing; install one of {FAMILIES:?}");
    }
    match FAMILIES.iter().find(|f| present.contains(*f)) {
        Some(f) => Ok(f.to_string()),
        None => bail!("none of the fonts {FAMILIES:?} is installed; install one of them"),
    }
}

pub struct Font {
    pub family: String,
    db: fontdb::Database,
}

impl Font {
    pub fn system() -> Result<Font> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let family = pick(db.faces().flat_map(|f| f.families.iter().map(|(n, _)| n.as_str())))?;
        Ok(Font { family, db })
    }

    /// Width of `s` in px at `size`, from the font's advance widths (2 % added for rounding and kerning).
    pub fn width(&self, s: &str, size: f64, bold: bool) -> f64 {
        let q = fontdb::Query {
            families: &[fontdb::Family::Name(&self.family)],
            weight: if bold { fontdb::Weight::BOLD } else { fontdb::Weight::NORMAL },
            ..Default::default()
        };
        let Some(id) = self.db.query(&q) else { return f64::INFINITY };
        self.db
            .with_face_data(id, |data, idx| {
                let Ok(face) = ttf_parser::Face::parse(data, idx) else { return f64::INFINITY };
                let upm = face.units_per_em() as f64;
                let units: f64 = s
                    .chars()
                    .map(|c| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)).unwrap_or(face.units_per_em() / 2) as f64)
                    .sum();
                units * size / upm * 1.02
            })
            .unwrap_or(f64::INFINITY)
    }
}
