//! The shell completion scripts and the manual page.
use std::process::Command;

fn out(args: &[&str]) -> String {
    let o = Command::new(env!("CARGO_BIN_EXE_ballmap")).args(args).output().unwrap();
    assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).to_string()
}

#[test]
fn completions_are_written_for_the_usual_shells() {
    assert!(out(&["completions", "bash"]).contains("_ballmap"));
    assert!(out(&["completions", "zsh"]).starts_with("#compdef ballmap"));
    assert!(out(&["completions", "fish"]).contains("complete -c ballmap"));
    // They know the subcommands and the long options.
    let bash = out(&["completions", "bash"]);
    assert!(bash.contains("constraints") && bash.contains("--ring-sides") && bash.contains("--scale") && bash.contains("--font"));
    let bad = Command::new(env!("CARGO_BIN_EXE_ballmap")).args(["completions", "cmd.exe"]).output().unwrap();
    assert!(!bad.status.success());
}

#[test]
fn the_manual_page_is_roff_and_names_the_commands() {
    let m = out(&["man"]);
    assert!(m.contains(".TH ballmap 1") && m.contains(".SH NAME") && m.contains(".SH SYNOPSIS"));
    // roff writes a hyphen as `\-`.
    for word in ["constraints", "netlist", "--constraints", "--pinout", "--ring-sides"] {
        let roff = word.replace('-', "\\-");
        assert!(m.contains(&roff), "{word} ({roff})");
    }
}
