//! What a package function means, per vendor: supply, no-connect, reserved or signal.

/// The vendors whose pinout files can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vendor {
    Lattice,
    Amd,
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
        }
    }

    /// Legend label of the core supply.
    pub fn core_label(self) -> &'static str {
        match self {
            Vendor::Lattice => "VCC",
            Vendor::Amd => "VCCINT",
        }
    }

    /// Legend label of the I/O supplies (all banks share one colour).
    pub fn io_label(self) -> &'static str {
        match self {
            Vendor::Lattice => "VCCIO",
            Vendor::Amd => "VCCO",
        }
    }

    pub fn classify(self, function: &str) -> Class {
        match self {
            Vendor::Lattice => classify_lattice(function),
            Vendor::Amd => classify_amd(function),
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
