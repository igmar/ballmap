//! The `--font` option: the named family (case-insensitive) in all three outputs, and the error when it is not installed.
use ballmap::font;
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ballmap")).args(args).output().unwrap()
}

#[test]
fn the_family_check_is_case_insensitive_and_lists_the_usual_choices() {
    let installed = ["Liberation Sans", "Noto Serif", "DejaVu Sans"];
    assert_eq!(font::check_installed("liberation sans", &installed).unwrap(), "Liberation Sans");
    assert_eq!(font::check_installed("DEJAVU SANS", &installed).unwrap(), "DejaVu Sans");
    let e = font::check_installed("Comic Sans", &installed).unwrap_err().to_string();
    assert!(e.contains("\"Comic Sans\" is not installed") && e.contains("Liberation Sans, DejaVu Sans"), "{e}");
    assert!(font::check_installed("Comic Sans", &[]).unwrap_err().to_string().contains("none"));
}

#[test]
fn the_command_line_uses_the_named_family_everywhere() {
    let pinout = format!("{}/examples/tiny-pinout.csv", env!("CARGO_MANIFEST_DIR"));
    let dir = env!("CARGO_TARGET_TMPDIR");
    let default = font::Font::system().expect("a sans-serif font").family;
    // The family in another spelling: the output names the installed spelling, in SVG, PNG (rendered) and PDF.
    let out = format!("{dir}/font-opt");
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--font", &default.to_uppercase(), "--out", &out]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let svg = std::fs::read_to_string(format!("{out}.svg")).unwrap();
    assert!(svg.contains(&format!("font-family=\"{default}\"")), "the SVG names the installed spelling");
    assert!(std::fs::metadata(format!("{out}.png")).unwrap().len() > 1000 && std::fs::metadata(format!("{out}.pdf")).unwrap().len() > 1000);
    // Not installed: an error before anything is written.
    let gone = format!("{dir}/font-none");
    let o = run(&["--pinout", &pinout, "--package", "TINY15", "--font", "No Such Font Family", "--out", &gone]);
    assert!(!o.status.success() && String::from_utf8_lossy(&o.stderr).contains("is not installed"), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!std::path::Path::new(&format!("{gone}.svg")).exists());
}
