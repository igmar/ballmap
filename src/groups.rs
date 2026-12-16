//! Signal groups: nets with one colour. Default grouping by name prefix; `--same` overrides.
use crate::cells::*;
use crate::scene::Rgb;
use anyhow::{bail, Result};
use std::collections::BTreeMap;

/// One override group: a name, net patterns (`*` and `?`), an optional colour.
#[derive(Debug, Clone)]
pub struct Override {
    pub name: String,
    pub patterns: Vec<String>,
    pub color: Option<Rgb>,
}

pub fn parse_color(s: &str) -> Result<Rgb> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("colour {s:?} is not RRGGBB");
    }
    let v = u32::from_str_radix(h, 16)?;
    Ok(((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

/// `name: net, net, ... [@RRGGBB]` (also the body of `--group name=net,net`, via `sep`).
fn parse_one(line: &str, sep: char) -> Result<Override> {
    let Some((name, rest)) = line.split_once(sep) else {
        bail!("group {line:?}: expected `name{sep} net, net`");
    };
    let name = name.trim();
    if name.is_empty() {
        bail!("group {line:?}: empty name");
    }
    let (list, color) = match rest.rsplit_once('@') {
        Some((l, c)) => (l, Some(parse_color(c)?)),
        None => (rest, None),
    };
    let patterns: Vec<String> = list.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if patterns.is_empty() {
        bail!("group {name}: no nets");
    }
    Ok(Override { name: name.to_string(), patterns, color })
}

/// Parse a `--same` file: one group per line, `#` comments and blank lines ignored.
pub fn parse_same(text: &str) -> Result<Vec<Override>> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| parse_one(l, ':'))
        .collect()
}

pub fn parse_group_arg(s: &str) -> Result<Override> {
    parse_one(s, '=')
}

pub fn glob(pat: &str, s: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') => (0..=s.len()).any(|i| go(&p[1..], &s[i..])),
            Some(b'?') => !s.is_empty() && go(&p[1..], &s[1..]),
            Some(c) => s.first() == Some(c) && go(&p[1..], &s[1..]),
        }
    }
    go(pat.as_bytes(), s.as_bytes())
}

/// Default group of a signal ball: letters of the net name before the first `_` or digit.
/// A net with no such prefix (GND, +3V3, VBUS...) falls back to the package function's prefix.
pub fn prefix_group(net: &str, function: &str) -> String {
    let lead = |s: &str| s.chars().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_uppercase();
    let p = lead(net);
    if p.is_empty() || p == "GND" || p.starts_with("VBUS") {
        let f = lead(function);
        if f.is_empty() { "OTHER".into() } else { f }
    } else {
        p
    }
}

pub const PALETTE: [Rgb; 24] = [
    (102, 166, 242), (115, 204, 128), (242, 204, 77), (128, 217, 217), (230, 140, 191), (179, 179, 89),
    (153, 140, 230), (242, 179, 140), (128, 191, 166), (191, 153, 115), (140, 166, 204), (217, 217, 128),
    (204, 140, 89), (115, 140, 230), (230, 115, 115), (170, 170, 170),
    (255, 153, 153), (153, 204, 255), (204, 255, 153), (255, 204, 229), (204, 153, 255), (153, 255, 204), (255, 229, 153), (204, 204, 255),
];

#[derive(Debug, Clone)]
pub struct GroupInfo {
    pub name: String,
    pub color: Rgb,
    pub count: usize,
}

#[derive(Debug, Default)]
pub struct Colouring {
    /// Index into `groups` for every Used cell (None for the other kinds), same order as the cells.
    pub group_of: Vec<Option<usize>>,
    pub groups: Vec<GroupInfo>,
    pub warnings: Vec<String>,
}

pub fn colourise(cells: &[Cell], overrides: &[Override]) -> Result<Colouring> {
    let mut out = Colouring::default();
    // Which override owns which net; a net in two groups is an error.
    let mut owner: BTreeMap<&str, usize> = BTreeMap::new();
    for (gi, o) in overrides.iter().enumerate() {
        for pat in &o.patterns {
            let mut hit = false;
            for c in cells.iter().filter(|c| c.kind == Kind::Used) {
                if glob(pat, &c.net) {
                    hit = true;
                    match owner.insert(c.net.as_str(), gi) {
                        Some(prev) if prev != gi => bail!(
                            "net {} is in two --same groups: {} and {}",
                            c.net, overrides[prev].name, o.name
                        ),
                        _ => {}
                    }
                }
            }
            if !hit {
                out.warnings.push(format!("group {}: pattern {pat:?} matches no net", o.name));
            }
        }
    }
    // Reading order: rows top to bottom, columns left to right.
    let rows = row_labels(cells);
    let mut order: Vec<usize> = (0..cells.len()).collect();
    order.sort_by_key(|&i| {
        let (r, c) = split_ball(&cells[i].ball).unwrap_or_default();
        (rows.iter().position(|x| *x == r), c)
    });
    let mut idx: BTreeMap<String, usize> = BTreeMap::new();
    out.group_of = vec![None; cells.len()];
    let mut next_pal = 0;
    for i in order {
        let c = &cells[i];
        if c.kind != Kind::Used {
            continue;
        }
        let (name, color) = match owner.get(c.net.as_str()) {
            Some(&gi) => (overrides[gi].name.clone(), overrides[gi].color),
            None => (prefix_group(&c.net, &c.function), None),
        };
        let gi = *idx.entry(name.clone()).or_insert_with(|| {
            let col = color.unwrap_or_else(|| {
                if next_pal == PALETTE.len() {
                    out.warnings.push(format!(
                        "more than {} signal groups: from group {} on, colours repeat (give colours with --same ... @RRGGBB)",
                        PALETTE.len(), name
                    ));
                }
                let p = PALETTE[next_pal % PALETTE.len()];
                next_pal += 1;
                p
            });
            out.groups.push(GroupInfo { name, color: col, count: 0 });
            out.groups.len() - 1
        });
        out.groups[gi].count += 1;
        out.group_of[i] = Some(gi);
    }
    Ok(out)
}

/// The package view's colouring: one group per bank (the cell's function text), in numeric order of the
/// bank; balls without a bank form the group `no bank`.
pub fn colourise_banks(cells: &[Cell]) -> Colouring {
    let name_of = |c: &Cell| if c.function.is_empty() { "no bank".to_string() } else { c.function.clone() };
    let mut names: Vec<String> = cells.iter().filter(|c| c.kind == Kind::Used).map(name_of).collect();
    names.sort_by_key(|n| {
        // `bank 2` before `bank 10`, `bank 1A` before `bank 1B`: the number first, then the rest.
        let b = n.trim_start_matches("bank ");
        let digits = b.chars().take_while(|c| c.is_ascii_digit()).count();
        (n == "no bank", b[..digits].parse::<u32>().unwrap_or(u32::MAX), b[digits..].to_string())
    });
    names.dedup();
    let mut out = Colouring::default();
    for (i, n) in names.iter().enumerate() {
        if i == PALETTE.len() {
            out.warnings.push(format!("more than {} banks: colours repeat", PALETTE.len()));
        }
        out.groups.push(GroupInfo { name: n.clone(), color: PALETTE[i % PALETTE.len()], count: 0 });
    }
    out.group_of = vec![None; cells.len()];
    for (i, c) in cells.iter().enumerate() {
        if c.kind == Kind::Used {
            let gi = names.iter().position(|n| *n == name_of(c)).unwrap();
            out.groups[gi].count += 1;
            out.group_of[i] = Some(gi);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn globbing() {
        assert!(glob("ADV_D*", "ADV_D12"));
        assert!(glob("A?V", "ADV"));
        assert!(!glob("ADV", "ADV_D0"));
    }
    #[test]
    fn prefixes() {
        assert_eq!(prefix_group("SDRAM_RAS_N", "PT4A"), "SDRAM");
        assert_eq!(prefix_group("GND", "CFG_1"), "CFG");
        assert_eq!(prefix_group("D0", "PL2A"), "D");
    }
    #[test]
    fn parse() {
        let o = parse_same("# c\nvid: ADV_D0, ADV_D*  @ff8000\n").unwrap();
        assert_eq!(o[0].patterns, vec!["ADV_D0", "ADV_D*"]);
        assert_eq!(o[0].color, Some((255, 128, 0)));
        assert!(parse_same("x:").is_err());
        assert_eq!(parse_group_arg("vid=A,B").unwrap().name, "vid");
    }
}
