//! PDF writer: the SVG text through svg2pdf (text stays text, fonts embedded).
use anyhow::{bail, Result};
use svg2pdf::usvg;

fn options() -> Result<(usvg::Options<'static>, String)> {
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let family = crate::font::pick(opt.fontdb.faces().flat_map(|f| f.families.iter().map(|(n, _)| n.as_str())))?;
    opt.font_family = family.clone();
    Ok((opt, family))
}

/// The family this writer uses.
pub fn family() -> Result<String> {
    Ok(options()?.1)
}

pub fn svg_to_pdf(svg: &str) -> Result<Vec<u8>> {
    let (opt, family) = options()?;
    if !svg.contains(&format!("font-family=\"{family}\"")) {
        bail!("the SVG does not name the font {family} that the PDF writer uses");
    }
    let tree = usvg::Tree::from_str(svg, &opt)?;
    svg2pdf::to_pdf(&tree, svg2pdf::ConversionOptions::default(), svg2pdf::PageOptions::default())
        .map_err(|e| anyhow::anyhow!("pdf: {e:?}"))
}
