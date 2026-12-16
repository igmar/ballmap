//! Pin assignments from a design's constraint file: which port of the design sits on which ball.
//!
//! Formats (the vendors' own, each reduced to its pin assignments; everything else in the file is ignored):
//!
//! [cols="1,3"]
//! |===
//! |LPF  |Lattice (Diamond, nextpnr): `LOCATE COMP "led[0]" SITE "B2";`
//! |XDC  |Xilinx Vivado: `set_property PACKAGE_PIN H16 [get_ports {led[0]}]`, also in a `-dict {...}`
//! |UCF  |Xilinx ISE: `NET "led<0>" LOC = "H16";`
//! |QSF  |Intel Quartus: `set_location_assignment PIN_A2 -to led[0]`
//! |CST  |Gowin: `IO_LOC "led[0]" A2;`
//! |PCF  |Lattice iCE40: `set_io led[0] A2`
//! |===
use anyhow::{bail, Result};
use regex::Regex;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Lpf,
    Xdc,
    Ucf,
    Qsf,
    Cst,
    Pcf,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Lpf => "lpf",
            Format::Xdc => "xdc",
            Format::Ucf => "ucf",
            Format::Qsf => "qsf",
            Format::Cst => "cst",
            Format::Pcf => "pcf",
        }
    }

    pub fn from_name(s: &str) -> Option<Format> {
        [Format::Lpf, Format::Xdc, Format::Ucf, Format::Qsf, Format::Cst, Format::Pcf].into_iter().find(|f| f.name() == s.to_ascii_lowercase())
    }

    /// The format of a file by its extension.
    pub fn of_path(path: &str) -> Option<Format> {
        let ext = path.rsplit('.').next()?;
        Format::from_name(ext)
    }
}

/// One assignment: the design's port or net, the site it is placed on, and the line of the file (1-based).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assign {
    pub net: String,
    pub site: String,
    pub line: usize,
}

/// Comments removed, line numbers kept: `#` to the end of the line (not for CST), `//` to the end of the line
/// (LPF and CST only: in a XDC or QSF a `//` can be part of a path), `/* ... */` blocks (LPF, CST).
fn strip_comments(text: &str, f: Format) -> String {
    let hash = !matches!(f, Format::Cst);
    let slashes = matches!(f, Format::Lpf | Format::Cst);
    let mut out = String::with_capacity(text.len());
    let (mut in_block, mut in_str) = (false, false);
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if in_block {
            if c == '*' && next == Some('/') {
                in_block = false;
                i += 1;
            } else if c == '\n' {
                out.push('\n');
            }
        } else if c == '"' {
            in_str = !in_str;
            out.push(c);
        } else if !in_str && slashes && c == '/' && next == Some('*') {
            in_block = true;
            i += 1;
        } else if !in_str && ((hash && c == '#') || (slashes && c == '/' && next == Some('/'))) {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

/// The statements of the file with the line they start on. `;`-terminated formats split at `;`; line formats
/// (XDC, QSF, PCF) at the end of a line, a trailing backslash continuing it.
fn statements(text: &str, f: Format) -> Vec<(usize, String)> {
    let clean = strip_comments(text, f);
    let mut out = vec![];
    if matches!(f, Format::Lpf | Format::Ucf | Format::Cst) {
        let (mut cur, mut start) = (String::new(), 0);
        let mut line = 1;
        for c in clean.chars() {
            if cur.trim().is_empty() && !c.is_whitespace() {
                start = line;
            }
            if c == ';' {
                out.push((start, cur.trim().to_string()));
                cur.clear();
            } else {
                cur.push(c);
            }
            if c == '\n' {
                line += 1;
            }
        }
        if !cur.trim().is_empty() {
            out.push((start, cur.trim().to_string()));
        }
    } else {
        let (mut cur, mut start) = (String::new(), 0);
        for (n, l) in clean.lines().enumerate() {
            if cur.is_empty() {
                start = n + 1;
            }
            if let Some(head) = l.trim_end().strip_suffix('\\') {
                cur.push_str(head);
                cur.push(' ');
            } else {
                cur.push_str(l);
                if !cur.trim().is_empty() {
                    out.push((start, cur.trim().to_string()));
                }
                cur.clear();
            }
        }
    }
    out
}

fn unquote(s: &str) -> &str {
    let t = s.trim();
    let t = t.strip_prefix('{').and_then(|x| x.strip_suffix('}')).unwrap_or(t);
    t.trim().trim_matches('"')
}

/// The pin assignments of a constraint file.
pub fn parse(text: &str, f: Format) -> Result<Vec<Assign>> {
    let mut out = vec![];
    let lpf = Regex::new(r#"(?i)^LOCATE\s+(?:COMP|PORT)\s+"([^"]+)"\s+SITE\s+"([^"]+)"$"#)?;
    let xdc_pin = Regex::new(r"PACKAGE_PIN\s+([A-Za-z0-9_]+)")?;
    let xdc_port = Regex::new(r#"get_ports\s+(\{[^}]*\}|"[^"]*"|[^\s\]]+)"#)?;
    let ucf = Regex::new(r#"(?i)^NET\s+"?([^"\s]+)"?\s+LOC\s*=\s*"?([^"\s|;]+)"?"#)?;
    let qsf = Regex::new(r#"^set_location_assignment\s+PIN_(\S+)\s+-to\s+("[^"]+"|\{[^}]*\}|\S+)"#)?;
    let cst = Regex::new(r#"(?i)^IO_LOC\s+"([^"]+)"\s+(.+)$"#)?;
    for (line, st) in statements(text, f) {
        match f {
            Format::Lpf => {
                if let Some(c) = lpf.captures(&st) {
                    out.push(Assign { net: c[1].to_string(), site: c[2].to_string(), line });
                }
            }
            Format::Xdc => {
                if st.starts_with("set_property") {
                    if let (Some(p), Some(n)) = (xdc_pin.captures(&st), xdc_port.captures(&st)) {
                        let net = unquote(&n[1]).to_string();
                        if net.split_whitespace().count() != 1 {
                            bail!("line {line}: PACKAGE_PIN {} for several ports ({net:?}); one port per command", &p[1]);
                        }
                        out.push(Assign { net, site: p[1].to_string(), line });
                    }
                }
            }
            Format::Ucf => {
                if let Some(c) = ucf.captures(&st) {
                    out.push(Assign { net: c[1].to_string(), site: c[2].to_string(), line });
                }
            }
            Format::Qsf => {
                if let Some(c) = qsf.captures(&st) {
                    out.push(Assign { net: unquote(&c[2]).to_string(), site: c[1].to_string(), line });
                }
            }
            Format::Cst => {
                if let Some(c) = cst.captures(&st) {
                    let pins: Vec<&str> = c[2].split(|ch: char| ch == ',' || ch.is_whitespace()).filter(|p| !p.is_empty() && !p.contains('=')).collect();
                    match pins.as_slice() {
                        [pin] => out.push(Assign { net: c[1].to_string(), site: (*pin).to_string(), line }),
                        [] => {} // an IO_LOC with only attributes
                        many => bail!("line {line}: IO_LOC {:?} names several pins ({}); one pin per port is read", &c[1], many.join(", ")),
                    }
                }
            }
            Format::Pcf => {
                let t: Vec<&str> = st.split_whitespace().collect();
                if t.first() == Some(&"set_io") {
                    let args: Vec<&str> = t[1..].iter().copied().filter(|a| !a.starts_with('-')).collect();
                    if let [net, site] = args.as_slice() {
                        out.push(Assign { net: (*net).to_string(), site: (*site).to_string(), line });
                    }
                }
            }
        }
    }
    Ok(out)
}
