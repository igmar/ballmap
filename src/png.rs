//! PNG writer: renders the SVG text with resvg.
use anyhow::{anyhow, bail, Result};
use resvg::{tiny_skia, usvg};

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

/// Returns (png bytes, width, height).
pub fn svg_to_png(svg: &str) -> Result<(Vec<u8>, u32, u32)> {
    svg_to_png_with(svg, None)
}

/// The same with the font family named (it must be the one the SVG names); `None` is the default choice.
pub fn svg_to_png_with(svg: &str, family: Option<&str>) -> Result<(Vec<u8>, u32, u32)> {
    let (opt, family) = options(family)?;
    if !svg.contains(&format!("font-family=\"{family}\"")) {
        bail!("the SVG does not name the font {family} that the PNG writer uses");
    }
    let tree = usvg::Tree::from_str(svg, &opt)?;
    let size = tree.size().to_int_size();
    let mut pm = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or_else(|| anyhow!("empty image"))?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pm.as_mut());
    Ok((pm.encode_png()?, size.width(), size.height()))
}
