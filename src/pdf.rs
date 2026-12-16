//! PDF writer: the SVG text through svg2pdf (text stays text, fonts embedded).
use anyhow::{bail, Result};
use svg2pdf::usvg;

fn options(wanted: Option<&str>) -> Result<(usvg::Options<'static>, String)> {
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let installed: Vec<&str> = opt.fontdb.faces().flat_map(|f| f.families.iter().map(|(n, _)| n.as_str())).collect();
    let family = match wanted {
        Some(w) => crate::font::check_installed(w, &installed)?,
        None => crate::font::pick(installed.iter().copied())?,
    };
    opt.font_family = family.clone();
    Ok((opt, family))
}

/// The family this writer uses.
pub fn family() -> Result<String> {
    Ok(options(None)?.1)
}

pub fn svg_to_pdf(svg: &str) -> Result<Vec<u8>> {
    svg_to_pdf_with(svg, None)
}

/// The same with the font family named (it must be the one the SVG names); `None` is the default choice.
pub fn svg_to_pdf_with(svg: &str, family: Option<&str>) -> Result<Vec<u8>> {
    let (opt, family) = options(family)?;
    if !svg.contains(&format!("font-family=\"{family}\"")) {
        bail!("the SVG does not name the font {family} that the PDF writer uses");
    }
    let tree = usvg::Tree::from_str(svg, &opt)?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions::default())
        .map_err(|e| anyhow::anyhow!("pdf: {e:?}"))
}
