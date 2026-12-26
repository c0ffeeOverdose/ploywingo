use crate::{Outcome, engine};
use serde_json::json;
use std::{ffi::OsString, path::PathBuf};

const HELP: &str = "Ploywingo — unofficial launcher for LINE
Usage: ploywingo [MODE] [--installer FILE]

  --check           Check local prerequisites
  --verify          Verify the installer without running it
  --test-wine       Test Wine in a disposable profile
  --test-installer  Verify and run the installer in a disposable profile. Do not sign in.
  --installer FILE  Use with --verify or --test-installer. Use - for a redirected regular file.

With no arguments, open the launcher.";

#[derive(Debug, PartialEq)]
enum Action {
    Launch,
    Help,
    ProbeDisplay,
    Check(&'static str, Option<PathBuf>),
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Outcome<Action> {
    let mut mode = None;
    let mut source = None;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => return Ok(Action::Help),
            Some("--probe-display")
                if mode.is_none() && source.is_none() && args.next().is_none() =>
            {
                return Ok(Action::ProbeDisplay);
            }
            Some("--installer") if source.is_none() => {
                let path = args.next().ok_or("Missing installer file")?;
                if path.is_empty() || path.as_encoded_bytes().starts_with(b"--") {
                    return Err("Invalid installer file");
                }
                source = Some(PathBuf::from(path));
            }
            Some(option) if option.starts_with("--installer=") && source.is_none() => {
                let path = &option["--installer=".len()..];
                if path.is_empty() {
                    return Err("Missing installer file");
                }
                source = Some(path.into());
            }
            Some(option) if mode.is_none() => {
                mode = Some(match option {
                    "--check" => "check",
                    "--verify" => "verify",
                    "--test-wine" => "test-wine",
                    "--test-installer" => "test-installer",
                    _ => return Err("Unknown option"),
                });
            }
            _ => return Err("Unexpected argument or conflicting modes"),
        }
    }
    if source.is_some() && !matches!(mode, Some("verify" | "test-installer")) {
        return Err("--installer requires --verify or --test-installer");
    }
    Ok(match mode {
        Some(mode) => Action::Check(mode, source),
        None => Action::Launch,
    })
}

#[cfg(feature = "desktop")]
fn probe_display() -> i32 {
    use gtk::prelude::DisplayExt;
    if gtk::init().is_ok()
        && let Some(display) = gtk::gdk::Display::default()
    {
        display.sync();
        return 0;
    }
    2
}

pub fn run() -> i32 {
    match parse(std::env::args_os().skip(1)) {
        Ok(Action::Help) => {
            println!("{HELP}");
            0
        }
        #[cfg(feature = "desktop")]
        Ok(Action::Launch) => crate::ui::run(),
        #[cfg(feature = "desktop")]
        Ok(Action::ProbeDisplay) => probe_display(),
        #[cfg(not(feature = "desktop"))]
        Ok(Action::Launch | Action::ProbeDisplay) => {
            eprintln!("Desktop support is disabled");
            2
        }
        Ok(Action::Check(mode, source)) => {
            let report = engine::perform(mode, source.as_deref())
                .unwrap_or_else(|code| json!({"error": code, "supported": false}));
            println!("{report:#}");
            if report.get("error").is_some() { 2 } else { 0 }
        }
        Err(message) => {
            eprintln!("{message}\n{HELP}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(input: &[&str]) -> Outcome<Action> {
        parse(input.iter().map(OsString::from))
    }

    #[test]
    fn only_launch_without_options() {
        assert_eq!(args(&[]), Ok(Action::Launch));
        assert_eq!(args(&["--check"]), Ok(Action::Check("check", None)));
        assert!(args(&["--check", "--test-wine"]).is_err());
        assert!(args(&["--unknown"]).is_err());
    }

    #[test]
    fn local_sources_require_verification() {
        assert!(args(&["--installer", "-"]).is_err());
        assert!(args(&["--test-wine", "--installer=x"]).is_err());
        assert!(args(&["--verify", "--installer"]).is_err());
        assert_eq!(
            args(&["--installer", "-", "--verify"]),
            Ok(Action::Check("verify", Some("-".into())))
        );
        assert_eq!(
            args(&["--test-installer", "--installer=ไฟล์ ติดตั้ง.exe"]),
            Ok(Action::Check("test-installer", Some("ไฟล์ ติดตั้ง.exe".into())))
        );
    }
}
