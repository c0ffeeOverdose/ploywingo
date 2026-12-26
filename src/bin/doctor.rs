//! Host preflight only. No Wine or LINE processes are started.
use serde_json::{Value, json};
use std::process::{Command, ExitCode, Stdio};

fn probe(program: &str, args: &[&str]) -> &'static str {
    let status = Command::new("timeout")
        .args(["3", program])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match status.ok().and_then(|s| s.code()) {
        Some(0) => "ok",
        Some(127) => "missing-tool",
        Some(124..=126) | None => "unknown",
        _ => "unavailable",
    }
}

fn check_x11(display: &str) -> &'static str {
    if display.is_empty() {
        return "unset";
    }
    let Some(address) = display
        .strip_prefix("unix:")
        .or_else(|| display.strip_prefix(':'))
    else {
        return "skipped-nonlocal";
    };
    let numeric = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let mut fields = address.split('.');
    if !numeric(fields.next().unwrap())
        || !fields.next().is_none_or(numeric)
        || fields.next().is_some()
    {
        return "skipped-nonlocal";
    }
    probe("xprop", &["-root", "_NET_SUPPORTED"])
}

fn collect() -> Value {
    let var = |key| std::env::var(key).unwrap_or_default();
    let session = match var("XDG_SESSION_TYPE").to_lowercase().as_str() {
        "x11" => "x11",
        "wayland" => "wayland",
        _ if !var("WAYLAND_DISPLAY").is_empty() => "wayland",
        _ => "unknown",
    };
    let portal = probe(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.DBus.Properties.Get",
            "org.freedesktop.portal.FileChooser",
            "version",
        ],
    );
    json!({
        "linux": cfg!(target_os = "linux"),
        "x86_64": cfg!(target_arch = "x86_64"),
        "flatpak_cli": probe("flatpak", &["--version"]),
        "session_hint": session,
        "x11": check_x11(&var("DISPLAY")),
        "file_chooser": portal,
    })
}

fn plan(host: Value) -> Value {
    let mut issues = Vec::new();
    if host["linux"] != true || host["x86_64"] != true {
        issues.push("unsupported-platform");
    }
    if host["flatpak_cli"] != "ok" {
        issues.push("check-flatpak");
    }
    let wayland = host["session_hint"] == "wayland";
    match host["x11"].as_str() {
        Some("ok") => (),
        Some("missing-tool") => issues.push("missing-xprop"),
        Some("skipped-nonlocal") => issues.push("local-display-required"),
        _ if wayland => issues.push("check-xwayland"),
        _ => issues.push("check-x11"),
    }
    let route = issues.is_empty().then_some(if wayland {
        "xwayland-candidate"
    } else {
        "x11-candidate"
    });
    let warnings: Vec<_> = (host["file_chooser"] != "ok")
        .then_some("check-file-portal")
        .into_iter()
        .collect();
    json!({"host": host, "issues": issues, "warnings": warnings, "route": route})
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !args.is_empty() && args != ["--json"] {
        eprintln!("Usage: doctor [--json]");
        return if args == ["--help"] {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(2)
        };
    }
    let report = plan(collect());
    if args.is_empty() {
        println!("Host checks only. This command does not start Flatpak apps, Wine, or LINE.");
        for (key, value) in report["host"].as_object().unwrap() {
            println!("  {key:<16} {value}");
        }
        if let Some(route) = report["route"].as_str() {
            println!("Suggested display for testing: {route}");
        }
        for code in ["issues", "warnings"]
            .iter()
            .flat_map(|k| report[*k].as_array().unwrap())
        {
            let message = match code.as_str().unwrap() {
                "unsupported-platform" => "Use x86_64 Linux.",
                "check-flatpak" => "Check that Flatpak is installed and available on PATH.",
                "missing-xprop" => "Install xprop to check the X11 connection.",
                "local-display-required" => "Run this check on a local display.",
                "check-xwayland" => "Check that XWayland is enabled and accessible.",
                "check-x11" => "Check the X11 connection in a desktop terminal.",
                "check-file-portal" => "Check gdbus and the desktop file chooser portal.",
                _ => unreachable!(),
            };
            println!("  [{code}] {message}");
        }
    } else {
        println!("{report:#}");
    }
    if report["route"].is_null() {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> Value {
        json!({"linux":true,"x86_64":true,"flatpak_cli":"ok","session_hint":"wayland","x11":"ok","file_chooser":"ok"})
    }

    #[test]
    fn routes_and_optional_portal() {
        let mut host = facts();
        assert_eq!(plan(host.clone())["route"], "xwayland-candidate");
        host["session_hint"] = "x11".into();
        host["file_chooser"] = "unavailable".into();
        let report = plan(host);
        assert_eq!(report["route"], "x11-candidate");
        assert_eq!(report["warnings"], json!(["check-file-portal"]));
    }

    #[test]
    fn unavailable_hosts_have_no_route() {
        for field in ["linux", "x86_64", "flatpak_cli", "x11"] {
            let mut host = facts();
            host[field] = false.into();
            assert!(plan(host)["route"].is_null());
        }
        for status in ["unset", "unavailable", "unknown", "missing-tool"] {
            let mut host = facts();
            host["x11"] = status.into();
            let expected = if status == "missing-tool" {
                "missing-xprop"
            } else {
                "check-xwayland"
            };
            assert_eq!(plan(host)["issues"], json!([expected]));
        }
    }

    #[test]
    fn skip_remote_or_missing_displays() {
        assert_eq!(check_x11(""), "unset");
        for address in ["localhost:10.0", ":0.1.2", "unix:", ":1.", ":a"] {
            assert_eq!(check_x11(address), "skipped-nonlocal");
        }
    }
}
