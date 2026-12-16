//! KiCad XML netlist (`kicad-cli sch export netlist --format kicadxml`) -> `ball,net` CSV.
use anyhow::{bail, Result};

/// Net name without the sheet path (`/sheet/NET` -> `NET`).
pub fn short_net(n: &str) -> &str {
    n.rsplit('/').next().unwrap_or(n)
}

pub fn netlist_to_pins(xml: &str, reference: &str) -> Result<String> {
    let doc = roxmltree::Document::parse(xml)?;
    let mut rows: Vec<(String, String)> = vec![];
    for net in doc.descendants().filter(|n| n.has_tag_name("net")) {
        let name = net.attribute("name").unwrap_or("");
        for node in net.children().filter(|n| n.has_tag_name("node")) {
            if node.attribute("ref") == Some(reference) {
                let ball = node.attribute("pin").unwrap_or("").to_string();
                let net = if name.starts_with("unconnected-") { "-" } else { short_net(name) };
                rows.push((ball, net.to_string()));
            }
        }
    }
    if rows.is_empty() {
        bail!("netlist has no pins for reference {reference}");
    }
    rows.sort();
    let mut out = String::from("ball,net\n");
    for (b, n) in rows {
        // Netlist nets may hold a comma in rare cases; quote then.
        if n.contains(',') {
            out += &format!("{b},\"{n}\"\n");
        } else {
            out += &format!("{b},{n}\n");
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    const X: &str = r#"<export><nets>
<net code="1" name="/a/SDRAM_D0"><node ref="U301" pin="A2"/><node ref="R1" pin="1"/></net>
<net code="2" name="unconnected-(U301-PT4B-PadA3)"><node ref="U301" pin="A3"/></net>
<net code="3" name="GND"><node ref="U301" pin="B2"/></net></nets></export>"#;
    #[test]
    fn reads_one_reference() {
        let s = netlist_to_pins(X, "U301").unwrap();
        assert_eq!(s, "ball,net\nA2,SDRAM_D0\nA3,-\nB2,GND\n");
        assert!(netlist_to_pins(X, "U9").is_err());
    }
}
