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

/// The installed spelling of a family the user asked for (case-insensitive), or an error that lists what is installed
/// of the preferred families.
pub fn check_installed(family: &str, installed: &[&str]) -> Result<String> {
    if let Some(f) = installed.iter().find(|n| n.eq_ignore_ascii_case(family)) {
        return Ok((*f).to_string());
    }
    let preferred: Vec<&str> = FAMILIES.iter().copied().filter(|f| installed.contains(f)).collect();
    bail!("the font {family:?} is not installed; of the usual choices these are: {}", if preferred.is_empty() { "none".to_string() } else { preferred.join(", ") })
}

pub struct Font {
    pub family: String,
    db: fontdb::Database,
}

impl Font {
    /// The first installed of the preferred families.
    pub fn system() -> Result<Font> {
        Font::system_with(None)
    }

    /// The family named (it must be installed), or the first installed of the preferred ones.
    pub fn system_with(family: Option<&str>) -> Result<Font> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let installed: Vec<&str> = db.faces().flat_map(|f| f.families.iter().map(|(n, _)| n.as_str())).collect();
        let family = match family {
            Some(f) => check_installed(f, &installed)?,
            None => pick(installed.iter().copied())?,
        };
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
