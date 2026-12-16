use anyhow::{Context, Result};
use ballmap::{cells, constraints, font, groups, netlist, packages, pdf, pinout, pins, png, scene, svg};
use clap::{Parser, Subcommand};
use std::{fs, io::Read};

/// Draw an FPGA ball map (top view) from a vendor pinout and a pin list.
#[derive(Parser)]
#[command(version, args_conflicts_with_subcommands = true)]
struct Cli {
    #[command(subcommand)]
    cmd: Option<Cmd>,
    #[command(flatten)]
    draw: Option<Args>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Read a KiCad XML netlist and write the `ball,net` pin list of one reference
    Netlist {
        /// The XML netlist (kicad-cli sch export netlist --format kicadxml)
        file: String,
        /// Reference designator of the FPGA, e.g. U301
        #[arg(long = "ref")]
        reference: String,
        /// Output CSV (default: stdout)
        #[arg(long)]
        out: Option<String>,
    },
    /// Read a design's constraint file and write the `ball,net` pin list of a package (every ball; `-` when unused)
    Constraints {
        /// The constraint file (.lpf, .xdc, .ucf, .qsf, .cst, .pcf)
        file: String,
        /// Format when the extension does not say: lpf, xdc, ucf, qsf, cst, pcf
        #[arg(long)]
        format: Option<String>,
        /// The vendor pinout file of the device
        #[arg(long)]
        pinout: String,
        /// The package (as for drawing)
        #[arg(long)]
        package: Option<String>,
        /// Output CSV (default: stdout)
        #[arg(long)]
        out: Option<String>,
    },
    /// List the packages whose ball layout is built in, or print one layout as a grid
    Packages {
        /// Package name, e.g. CABGA554; without it the packages are listed
        name: Option<String>,
    },
}

#[derive(clap::Args)]
struct Args {
    /// Vendor pinout file: a Lattice pinout CSV, an AMD package .txt or an Altera pin-out .txt, .xls or .xlsx (detected from the content)
    #[arg(long)]
    pinout: String,
    /// Package name, e.g. CABGA554 (Lattice, Altera: a column of the file; an AMD file holds one package and needs none)
    #[arg(long)]
    package: Option<String>,
    /// Pin list CSV `ball,net`. Without it (and without --constraints) the package view is drawn from the pinout file alone
    #[arg(long)]
    pins: Option<String>,
    /// A design's constraint file instead of a pin list: the ports of the design are drawn on the balls they are placed on
    #[arg(long)]
    constraints: Option<String>,
    /// Format of the constraint file when the extension does not say: lpf, xdc, ucf, qsf, cst, pcf
    #[arg(long)]
    constraints_format: Option<String>,
    /// List the packages of the pinout file (name, balls, whether a ball grid) and stop
    #[arg(long)]
    list_packages: bool,
    /// Override file: `name: net, net [@RRGGBB]` per line, `*` and `?` allowed; `-` = stdin. Repeatable.
    #[arg(long)]
    same: Vec<String>,
    /// One override group on the command line: `name=net,net`. Repeatable.
    #[arg(long)]
    group: Vec<String>,
    /// Output formats, comma separated: svg, png, pdf
    #[arg(long, default_value = "svg,png,pdf", value_delimiter = ',')]
    formats: Vec<String>,
    /// Output base name: writes BASE.svg, BASE.png, BASE.pdf
    #[arg(long)]
    out: Option<String>,
    #[arg(long, default_value = "Ball map")]
    title: String,
    /// Also write the cell data (ball,net,function,kind) to this file
    #[arg(long)]
    cells: Option<String>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    if let Some(Cmd::Netlist { file, reference, out }) = cli.cmd {
        let csv = netlist::netlist_to_pins(&fs::read_to_string(&file).with_context(|| file.clone())?, &reference)?;
        match out {
            Some(o) => fs::write(o, csv)?,
            None => print!("{csv}"),
        }
        return Ok(());
    }
    if let Some(Cmd::Constraints { file, format, pinout: pinout_file, package, out }) = cli.cmd {
        let pkg = pinout::read_source(&pinout::load(&pinout_file)?, package.as_deref())?;
        let (map, warnings) = pins_from_constraints(&pkg, &file, format.as_deref())?;
        for w in &warnings {
            eprintln!("warning: {w}");
        }
        let mut csv = String::from("ball,net\n");
        for (ball, net) in &map {
            csv += &format!("{ball},{}\n", if net.is_empty() { "-".to_string() } else if net.contains(',') { format!("\"{net}\"") } else { net.clone() });
        }
        match out {
            Some(o) => fs::write(o, csv)?,
            None => print!("{csv}"),
        }
        return Ok(());
    }
    if let Some(Cmd::Packages { name }) = cli.cmd {
        match name {
            Some(n) => {
                let found = packages::find_named(&n);
                if found.is_empty() {
                    anyhow::bail!("no built-in layout for package {n:?}; known: {}", known_names());
                }
                for k in found {
                    print!("{}", packages::grid_text(k));
                }
            }
            None => {
                for k in ballmap::known::KNOWN {
                    println!(
                        "{} {} {}: {} balls, {} empty positions, from {} device file(s)",
                        k.vendor.name(),
                        k.family,
                        k.package,
                        packages::balls(k).len(),
                        packages::empty_positions(k),
                        k.devices
                    );
                }
            }
        }
        return Ok(());
    }
    let a = cli.draw.context("missing arguments; see --help")?;
    let source = pinout::load(&a.pinout)?;
    if a.list_packages {
        let vendor = pinout::detect_source(&source);
        for p in pinout::list_source(&source)? {
            let built_in = if packages::find(vendor, &p.name).is_some() { ", layout built in" } else { "" };
            let grid = if p.grid {
                "ball grid".to_string()
            } else if p.ring {
                format!("leaded, pin ring of {} per side", p.balls / 4)
            } else {
                "not drawable (neither a ball grid nor pins 1 to N)".to_string()
            };
            println!("{}: {} balls, {grid}{built_in}", p.name, p.balls);
        }
        return Ok(());
    }
    let pkg = pinout::read_source(&source, a.package.as_deref())?;
    let package = pkg.name.clone();
    if let Some(e) = cells::layout_error(&pkg) {
        anyhow::bail!("{e}");
    }
    if let Some(w) = packages::compare(&pkg) {
        eprintln!("warning: {w}");
    }
    if a.pins.is_some() && a.constraints.is_some() {
        anyhow::bail!("--pins and --constraints are two ways to say which net is on which ball: give one");
    }
    let (cs, cell_warnings, view) = match (&a.pins, &a.constraints) {
        (None, Some(file)) => {
            let (map, mut w) = pins_from_constraints(&pkg, file, a.constraints_format.as_deref())?;
            let (cs, cw) = cells::build_cells(&pkg, &map);
            // A constraint file never names the supply balls: not a warning here.
            w.extend(cw.into_iter().filter(|m| !m.contains("has no net")));
            (cs, w, scene::View::board(&package).for_vendor(pkg.vendor))
        }
        (Some(pins_file), _) => {
            let p = pins::read_pins(&fs::read_to_string(pins_file).with_context(|| pins_file.clone())?, &pkg)?;
            let (cs, w) = cells::build_cells(&pkg, &p);
            (cs, w, scene::View::board(&package).for_vendor(pkg.vendor))
        }
        (None, None) => {
            if !a.same.is_empty() || !a.group.is_empty() {
                anyhow::bail!("--same and --group colour board nets; without --pins the package view is coloured by bank");
            }
            (cells::package_cells(&pkg), vec![], scene::View::package(&package).for_vendor(pkg.vendor))
        }
    };
    for w in &cell_warnings {
        eprintln!("warning: {w}");
    }
    if let Some(f) = &a.cells {
        fs::write(f, cells::cells_csv(&cs))?;
    }
    let mut ov = vec![];
    for f in &a.same {
        let text = if f == "-" {
            let mut t = String::new();
            std::io::stdin().read_to_string(&mut t)?;
            t
        } else {
            fs::read_to_string(f).with_context(|| f.clone())?
        };
        ov.extend(groups::parse_same(&text)?);
    }
    for g in &a.group {
        ov.push(groups::parse_group_arg(g)?);
    }
    let col = if a.pins.is_some() || a.constraints.is_some() { groups::colourise(&cs, &ov)? } else { groups::colourise_banks(&cs) };
    for w in &col.warnings {
        eprintln!("warning: {w}");
    }
    if let Some(base) = &a.out {
        for f in &a.formats {
            if !["svg", "png", "pdf"].contains(&f.as_str()) {
                anyhow::bail!("unknown format {f:?} (svg, png, pdf)");
            }
        }
        let sc = scene::build_scene_with(&cs, &col, &a.title, &package, &font::Font::system()?, &view)?;
        let svg_text = svg::write_svg(&sc);
        if a.formats.iter().any(|f| f == "svg") {
            fs::write(format!("{base}.svg"), &svg_text)?;
        }
        if a.formats.iter().any(|f| f == "png") {
            fs::write(format!("{base}.png"), png::svg_to_png(&svg_text)?.0)?;
        }
        if a.formats.iter().any(|f| f == "pdf") {
            fs::write(format!("{base}.pdf"), pdf::svg_to_pdf(&svg_text)?)?;
        }
    }
    match cells::layout_of_cells(&cs) {
        cells::Layout::Grid => eprintln!("{} balls, {} without ball", cs.len(), cells::no_ball_count(&cs)),
        cells::Layout::Ring { per_side } => eprintln!("{} pins, {per_side} per side", cs.len()),
    }
    Ok(())
}

fn known_names() -> String {
    ballmap::known::KNOWN.iter().map(|k| k.package).collect::<Vec<_>>().join(", ")
}

/// The net per ball of a package from a design's constraint file (the format by extension or `--format`).
fn pins_from_constraints(pkg: &pinout::Package, file: &str, format: Option<&str>) -> Result<(std::collections::BTreeMap<String, String>, Vec<String>)> {
    let fmt = match format {
        Some(f) => constraints::Format::from_name(f).with_context(|| format!("unknown constraint format {f:?} (lpf, xdc, ucf, qsf, cst, pcf)"))?,
        None => constraints::Format::of_path(file).with_context(|| format!("{file}: the extension does not name a constraint format; give it with --format (lpf, xdc, ucf, qsf, cst, pcf)"))?,
    };
    let text = pinout::read_file(file)?;
    let assigns = constraints::parse(&text, fmt).with_context(|| file.to_string())?;
    if assigns.is_empty() {
        anyhow::bail!("{file}: no pin assignments found as {} constraints", fmt.name());
    }
    pins::from_assignments(pkg, &assigns).with_context(|| file.to_string())
}
