use anyhow::{Context, Result};
use ballmap::{cells, font, groups, netlist, packages, pdf, pinout, pins, png, scene, svg};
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
    /// List the packages whose ball layout is built in, or print one layout as a grid
    Packages {
        /// Package name, e.g. CABGA554; without it the packages are listed
        name: Option<String>,
    },
}

#[derive(clap::Args)]
struct Args {
    /// Vendor package file (Lattice pinout CSV)
    #[arg(long)]
    pinout: String,
    /// Package column name, e.g. CABGA554
    #[arg(long)]
    package: String,
    /// Pin list CSV `ball,net`
    #[arg(long)]
    pins: String,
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
    if let Some(Cmd::Packages { name }) = cli.cmd {
        match name {
            Some(n) => match packages::find(&n) {
                Some(k) => print!("{}", packages::grid_text(k)),
                None => anyhow::bail!("no built-in layout for package {n:?}; known: {}", known_names()),
            },
            None => {
                for k in ballmap::known::KNOWN {
                    println!(
                        "{} {}: {} balls, {} empty positions, from {} device file(s)",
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
    let pkg = pinout::read_pinout(&fs::read_to_string(&a.pinout).with_context(|| a.pinout.clone())?, &a.package)?;
    if let Some(w) = packages::compare(&pkg) {
        eprintln!("warning: {w}");
    }
    let p = pins::read_pins(&fs::read_to_string(&a.pins).with_context(|| a.pins.clone())?, &pkg)?;
    let (cs, cell_warnings) = cells::build_cells(&pkg, &p);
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
    let col = groups::colourise(&cs, &ov)?;
    for w in &col.warnings {
        eprintln!("warning: {w}");
    }
    if let Some(base) = &a.out {
        for f in &a.formats {
            if !["svg", "png", "pdf"].contains(&f.as_str()) {
                anyhow::bail!("unknown format {f:?} (svg, png, pdf)");
            }
        }
        let sc = scene::build_scene(&cs, &col, &a.title, &a.package, &font::Font::system()?)?;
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
    eprintln!("{} balls, {} without ball", cs.len(), cells::no_ball_count(&cs));
    Ok(())
}

fn known_names() -> String {
    ballmap::known::KNOWN.iter().map(|k| k.package).collect::<Vec<_>>().join(", ")
}
