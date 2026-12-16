//! What a package function means, per vendor: supply, no-connect, reserved or signal.

/// The vendors whose pinout files can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Lattice,
    Amd,
    Altera,
    Gowin,
    Efinix,
}

/// The class of a ball, from the vendor's name for its function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// Supply or ground; the string is the category shown (`GND`, `VCC`, `VCCINT`, `VCCO`, ...).
    Power(String),
    Nc,
    Reserved,
    Signal,
}

impl Vendor {
    pub fn name(self) -> &'static str {
        match self {
            Vendor::Lattice => "Lattice",
            Vendor::Amd => "AMD",
            Vendor::Altera => "Altera",
            Vendor::Gowin => "Gowin",
            Vendor::Efinix => "Efinix",
        }
    }

    /// Legend label of the core supply.
    pub fn core_label(self) -> &'static str {
        match self {
            Vendor::Lattice | Vendor::Gowin | Vendor::Efinix => "VCC",
            Vendor::Amd | Vendor::Altera => "VCCINT",
        }
    }

    /// Legend label of the auxiliary supply.
    pub fn aux_label(self) -> &'static str {
        match self {
            Vendor::Gowin => "VCCX",
            _ => "VCCAUX",
        }
    }

    /// Legend label of the I/O supplies (all banks share one colour).
    pub fn io_label(self) -> &'static str {
        match self {
            Vendor::Lattice => "VCCIO",
            Vendor::Amd => "VCCO",
            Vendor::Altera | Vendor::Gowin | Vendor::Efinix => "VCCIO",
        }
    }

    pub fn classify(self, function: &str) -> Class {
        match self {
            Vendor::Lattice => classify_lattice(function),
            Vendor::Amd => classify_amd(function),
            Vendor::Altera => classify_altera(function),
            Vendor::Gowin => classify_gowin(function),
            Vendor::Efinix => classify_efinix(function),
        }
    }
}

fn classify_lattice(f: &str) -> Class {
    if ["GND", "VCC", "VTT", "VSS"].iter().any(|p| f.starts_with(p)) {
        Class::Power(if f.starts_with("VSS") { "GND".into() } else { f.to_string() })
    } else if f == "NC" {
        Class::Nc
    } else if f == "RESERVED" {
        Class::Reserved
    } else {
        Class::Signal
    }
}

/// `VCCADC_0` -> `VCCADC`: the bank or instance suffix is not part of the category.
fn strip_suffix(f: &str) -> &str {
    let t = f.trim_end_matches(|c: char| c.is_ascii_digit());
    t.strip_suffix('_').unwrap_or(f)
}

fn classify_amd(f: &str) -> Class {
    if f == "NC" {
        Class::Nc
    } else if f.starts_with("GND") || f == "RSVDGND" {
        Class::Power("GND".into())
    } else if f.starts_with("VCCO") {
        Class::Power("VCCO".into())
    } else if f.starts_with("VCC") || f == "RSVDVCC" || f.starts_with("MGTAVCC") || f.starts_with("MGTVCCAUX") {
        Class::Power(strip_suffix(f).to_string())
    } else if f.starts_with("MGTAVTT") && !f.starts_with("MGTAVTTRCAL") {
        Class::Power("MGTAVTT".into())
    } else if f.starts_with("RSVD") {
        Class::Reserved
    } else {
        Class::Signal
    }
}

/// Efinix: `GND*` ground (`GNDA_MIPI` too); `VCC` core, `VCCAUX` auxiliary, `VCCIO1A` and `VCCIO_DDR` I/O supplies
/// (one colour), `VCCA_*` other supplies; `NC` no-connect; everything else a signal (`GPIOL_00_SS_N`, `CDONE`,
/// `REF_RES`, `MIPI0_RXDN0`).
fn classify_efinix(f: &str) -> Class {
    if f == "NC" {
        Class::Nc
    } else if f.starts_with("GND") {
        Class::Power("GND".into())
    } else if f.starts_with("VCC") {
        // VCC, VCCAUX, VCCIO1A, VCCIO_DDR, VCCA_BR: the name is the category.
        Class::Power(f.to_string())
    } else {
        Class::Signal
    }
}

/// Gowin: `VSS` ground; `VCC` core, `VCCX` auxiliary, `VCCIO0` ... I/O supplies; `NC` no-connect; everything else
/// (the pad names `IOB10A/GCLKT_5`) a signal.
fn classify_gowin(f: &str) -> Class {
    if f == "NC" {
        Class::Nc
    } else if f.starts_with("VSS") || f.starts_with("GND") {
        Class::Power("GND".into())
    } else if f.starts_with("VCCIO") || f == "VCCX" || f == "VCC" {
        Class::Power(f.to_string())
    } else if f.starts_with("VCC") {
        Class::Power(strip_suffix_alpha(f).to_string())
    } else {
        Class::Signal
    }
}

/// Altera: `GND`, `GNDA1` ground; `VCCINT` core, `VCCIO1` I/O supplies (one colour), other `VCC*` supplies;
/// `NC` no-connect; `RESERVED*` and `DNU` reserved; everything else a signal.
fn classify_altera(f: &str) -> Class {
    if f == "NC" {
        Class::Nc
    } else if f.starts_with("GND") {
        Class::Power("GND".into())
    } else if f.starts_with("VCCIO") {
        Class::Power(f.to_string())
    } else if f.starts_with("VCC") {
        Class::Power(strip_suffix_alpha(f).to_string())
    } else if f.starts_with("RESERVED") || f == "DNU" {
        Class::Reserved
    } else {
        Class::Signal
    }
}

/// `VCCA1` -> `VCCA`, `VCCD_PLL2` -> `VCCD_PLL`: the instance number is not part of the category.
fn strip_suffix_alpha(f: &str) -> &str {
    f.trim_end_matches(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lattice_rules() {
        assert_eq!(Vendor::Lattice.classify("VSSA0"), Class::Power("GND".into()));
        assert_eq!(Vendor::Lattice.classify("VCCIO3"), Class::Power("VCCIO3".into()));
        assert_eq!(Vendor::Lattice.classify("NC"), Class::Nc);
        assert_eq!(Vendor::Lattice.classify("PL11A"), Class::Signal);
    }

    #[test]
    fn altera_rules() {
        let c = |f| Vendor::Altera.classify(f);
        assert_eq!(c("GNDA2"), Class::Power("GND".into()));
        assert_eq!(c("VCCIO3"), Class::Power("VCCIO3".into()));
        assert_eq!(c("VCCINT"), Class::Power("VCCINT".into()));
        assert_eq!(c("VCCD_PLL2"), Class::Power("VCCD_PLL".into()));
        assert_eq!(c("NC"), Class::Nc);
        assert_eq!(c("RESERVED_INPUT"), Class::Reserved);
        assert_eq!(c("nCONFIG"), Class::Signal);
        assert_eq!(c("DIFFIO_L1p"), Class::Signal);
    }

    #[test]
    fn gowin_rules() {
        let c = |f| Vendor::Gowin.classify(f);
        assert_eq!(c("VSS"), Class::Power("GND".into()));
        assert_eq!(c("VCC"), Class::Power("VCC".into()));
        assert_eq!(c("VCCX"), Class::Power("VCCX".into()));
        assert_eq!(c("VCCIO3"), Class::Power("VCCIO3".into()));
        assert_eq!(c("NC"), Class::Nc);
        assert_eq!(c("IOB10A/GCLKT_5"), Class::Signal);
        assert_eq!(c("IOT5A/MODE0"), Class::Signal);
    }

    #[test]
    fn efinix_rules() {
        let c = |f| Vendor::Efinix.classify(f);
        assert_eq!(c("GND"), Class::Power("GND".into()));
        assert_eq!(c("GNDA_MIPI"), Class::Power("GND".into()));
        assert_eq!(c("VCC"), Class::Power("VCC".into()));
        assert_eq!(c("VCCIO1A"), Class::Power("VCCIO1A".into()));
        assert_eq!(c("VCCIO_DDR"), Class::Power("VCCIO_DDR".into()));
        assert_eq!(c("VCCA_BR"), Class::Power("VCCA_BR".into()));
        assert_eq!(c("NC"), Class::Nc);
        assert_eq!(c("GPIOL_00_SS_N"), Class::Signal);
        assert_eq!(c("REF_RES"), Class::Signal);
        assert_eq!(c("CDONE"), Class::Signal);
    }

    #[test]
    fn amd_rules() {
        let c = |f| Vendor::Amd.classify(f);
        assert_eq!(c("GND"), Class::Power("GND".into()));
        assert_eq!(c("GNDADC_0"), Class::Power("GND".into()));
        assert_eq!(c("VCCO_14"), Class::Power("VCCO".into()));
        assert_eq!(c("VCCINT"), Class::Power("VCCINT".into()));
        assert_eq!(c("VCCADC_0"), Class::Power("VCCADC".into()));
        assert_eq!(c("MGTAVTT"), Class::Power("MGTAVTT".into()));
        assert_eq!(c("MGTAVTTRCAL_216"), Class::Signal);
        assert_eq!(c("RSVDGND"), Class::Power("GND".into()));
        assert_eq!(c("NC"), Class::Nc);
        assert_eq!(c("IO_L1P_T0_14"), Class::Signal);
        assert_eq!(c("MGTPRXP0_216"), Class::Signal);
        assert_eq!(c("DONE_0"), Class::Signal);
    }
}
