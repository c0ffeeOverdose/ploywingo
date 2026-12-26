use crate::{APP_ID, Outcome, signing};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::env;
use std::fs::{File, OpenOptions, Permissions};
use std::io::{self, Read, Seek, Write};
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

const WINE: &str = "wine-11.23";
const URL: &str = "https://desktop.line-scdn.net/win/new/LineInst.exe";
const DIGEST: &str = "5dbceadb14d130b76f8d16c3519f0e41ac0cbb5b4c6bdae302a850a7cf0a2462";
const SIZE: u64 = 903088;
const DEFAULT: Option<u64> = Some(30);

pub fn exclusive<T>(root: &Path, operation: impl FnOnce() -> Outcome<T>) -> Outcome<T> {
    let lock = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(root)
        .map_err(|_| "IO")?;
    lock.try_lock().map_err(|error| match error {
        std::fs::TryLockError::WouldBlock => "BUSY",
        std::fs::TryLockError::Error(_) => "IO",
    })?;
    let result = operation();
    // A concurrent fork can hold a copy of the descriptor until exec.
    lock.unlock().map_err(|_| "IO")?;
    result
}

pub fn check_space(path: &Path) -> Outcome<()> {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).map_err(|_| "IO")?;
    let mut info = std::mem::MaybeUninit::uninit();
    // SAFETY: path is NUL-terminated and statvfs initializes info on success.
    let info = unsafe {
        if libc::statvfs(path.as_ptr(), info.as_mut_ptr()) != 0 {
            return Err("IO");
        }
        info.assume_init()
    };
    if info.f_bavail.saturating_mul(info.f_frsize) < 1 << 30 {
        return Err("SPACE");
    }
    Ok(())
}

fn has_display(key: &str) -> bool {
    env::var_os(key).is_some_and(|v| !v.is_empty())
}

fn wine_env(cmd: &mut Command) -> &mut Command {
    cmd.env("FONTCONFIG_FILE", "/app/share/ploywingo/fonts.conf")
        .env("WINEDEBUG", "-all")
        .env("WINEDLLOVERRIDES", "winemenubuilder.exe,mscoree,mshtml=");
    if has_display("DISPLAY") {
        cmd.env_remove("WAYLAND_DISPLAY");
    }
    cmd
}

pub fn wine_command(program: &str) -> Command {
    let mut cmd = Command::new(format!("/app/bin/{program}"));
    wine_env(&mut cmd);
    cmd
}

fn run(cmd: &mut Command, issue: &'static str, seconds: Option<u64>) -> Outcome<String> {
    execute(cmd, seconds.map(Duration::from_secs)).map_err(|_| issue)
}

fn execute(cmd: &mut Command, timeout: Option<Duration>) -> io::Result<String> {
    cmd.current_dir("/").stdin(Stdio::null());
    let Some(timeout) = timeout else {
        let status = cmd.stdout(Stdio::null()).stderr(Stdio::null()).status()?;
        return if status.success() {
            Ok(String::new())
        } else {
            Err(io::ErrorKind::Other.into())
        };
    };
    // Merge both streams without waiting for Wine descendants to close their handles.
    let mut output = tempfile::tempfile()?;
    let mut child = cmd
        .stdout(output.try_clone()?)
        .stderr(output.try_clone()?)
        .spawn()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(io::ErrorKind::Other.into()),
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
    }
    output.rewind()?;
    let mut data = Vec::new();
    output.take(1024 * 1024 + 1).read_to_end(&mut data)?;
    if data.len() > 1024 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}

#[cfg(feature = "desktop")]
pub fn show_line() -> bool {
    let Some(root) = env::var_os("XDG_DATA_HOME") else {
        return false;
    };
    let prefix = Path::new(&root).join("standard-wine");
    let mut cmd = wine_command("wine");
    cmd.env("WINEPREFIX", &prefix)
        .arg("/app/libexec/show-line.exe.so");
    prefix.join("user.reg").is_file() && execute(&mut cmd, Some(Duration::from_secs(5))).is_ok()
}

pub fn check_local() -> Outcome<&'static str> {
    if env::var("FLATPAK_ID").as_deref() != Ok(APP_ID) || !Path::new("/.flatpak-info").is_file() {
        return Err("SANDBOX");
    }
    if env::consts::ARCH != "x86_64" {
        return Err("ARCH");
    }
    if run(wine_command("wine").arg("--version"), "RUNTIME", DEFAULT)?.trim() != WINE {
        return Err("RUNTIME");
    }
    let route = if has_display("DISPLAY") {
        "X11 / XWayland"
    } else if has_display("WAYLAND_DISPLAY") {
        "Wayland (experimental)"
    } else {
        return Err("DISPLAY");
    };
    let mut probe = Command::new("/app/bin/ploywingo");
    run(
        wine_env(&mut probe).arg("--probe-display"),
        "DISPLAY",
        Some(6),
    )?;
    for (name, family) in [
        ("Segoe UI", "LINE Seed Sans TH"),
        ("Segoe UI Emoji", "Noto Emoji"),
        ("Meiryo", "Noto Sans CJK JP"),
    ] {
        let matched = run(
            wine_env(&mut Command::new("fc-match")).args(["-f", "%{family}", name]),
            "FONTS",
            DEFAULT,
        )?;
        if !matched.contains(family) {
            return Err("FONTS");
        }
    }
    if !run(
        wine_env(&mut Command::new("fc-list")).arg(":color=true"),
        "FONTS",
        DEFAULT,
    )?
    .trim()
    .is_empty()
    {
        return Err("FONTS");
    }
    Ok(route)
}

fn read_regular(file: File) -> Outcome<Vec<u8>> {
    let meta = file.metadata().map_err(|_| "SOURCE")?;
    if !meta.is_file() {
        return Err("SOURCE");
    }
    if meta.len() != SIZE {
        return Err("CHANGED");
    }
    let mut data = Vec::with_capacity(SIZE as usize + 1);
    file.take(SIZE + 1)
        .read_to_end(&mut data)
        .map_err(|_| "SOURCE")?;
    if data.len() as u64 != SIZE {
        return Err("CHANGED");
    }
    Ok(data)
}

fn open_source(path: &Path) -> io::Result<File> {
    File::options()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
}

fn copy_selected(source: &Path, target: &Path) -> Outcome<()> {
    let file = if source == Path::new("-") {
        io::stdin().as_fd().try_clone_to_owned().map(File::from)
    } else {
        open_source(source)
    }
    .map_err(|_| "SOURCE")?;
    let data = read_regular(file)?;
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(target)
        .and_then(|mut out| out.write_all(&data))
        .map_err(|_| "IO")
}

pub fn check_hash(path: &Path) -> Outcome<()> {
    verify_hash(path, DIGEST)
}

fn verify_hash(path: &Path, digest: &str) -> Outcome<()> {
    let data = read_regular(open_source(path).map_err(|_| "IO")?)?;
    if format!("{:x}", Sha256::digest(data)) != digest {
        return Err("CHANGED");
    }
    Ok(())
}

const EVIDENCE: [&str; 6] = [
    "Subject: CN=LY Corporation,O=LY Corporation,",
    "Message digest algorithm  : SHA256",
    "Timestamp Server Signature verification: ok",
    "Timestamp Server Signature CRL verification: ok",
    "\nSignature CRL verification: ok",
    "\nSignature verification: ok",
];

pub fn fetch_verified(dir: &Path, source: Option<&Path>) -> Outcome<PathBuf> {
    Engine::new(&mut run).fetch(dir, source)
}

pub fn perform(mode: &str, source: Option<&Path>) -> Outcome<Value> {
    let route = check_local()?;
    let report = json!({"runtime": WINE, "display": route, "fonts": "ok", "supported": false});
    if mode == "check" {
        return Ok(report);
    }
    let root = env::var_os("XDG_DATA_HOME").ok_or("IO")?;
    exclusive(Path::new(&root), || {
        if matches!(mode, "test-wine" | "test-installer") {
            cleanup_probes(&env::temp_dir(), &mut run)?;
            check_space(&env::temp_dir())?;
        }
        Engine::new(&mut run).probe(mode, source, report)
    })
}

type Runner<'a> = dyn FnMut(&mut Command, &'static str, Option<u64>) -> Outcome<String> + 'a;

const PROBE_PREFIX: &str = "ploywingo-probe-";

fn cleanup_probes(parent: &Path, runner: &mut Runner<'_>) -> Outcome<()> {
    for entry in std::fs::read_dir(parent).map_err(|_| "IO")? {
        let entry = entry.map_err(|_| "IO")?;
        if !entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(PROBE_PREFIX.as_bytes())
            || !entry.file_type().map_err(|_| "IO")?.is_dir()
        {
            continue;
        }
        let dir = entry.path();
        let prefix = dir.join("prefix");
        if !dir
            .join(".pending-cleanup")
            .symlink_metadata()
            .is_ok_and(|m| m.is_file())
            || !prefix.symlink_metadata().is_ok_and(|m| m.is_dir())
        {
            continue;
        }
        invoke_wine(
            runner,
            &prefix,
            wine_command("wineserver").arg("-w"),
            "WINE_BUSY",
            Some(5),
        )?;
        std::fs::remove_dir_all(dir).map_err(|_| "REMOVE")?;
    }
    Ok(())
}
struct Engine<'a> {
    run: &'a mut Runner<'a>,
    digest: &'a str,
    sign: signing::Sign,
}

impl<'a> Engine<'a> {
    fn new(run: &'a mut Runner<'a>) -> Self {
        Self {
            run,
            digest: DIGEST,
            sign: signing::prepare,
        }
    }

    fn fetch(&mut self, dir: &Path, source: Option<&Path>) -> Outcome<PathBuf> {
        let target = dir.join("LineInst.exe");
        if let Some(path) = source {
            copy_selected(path, &target)?;
        } else {
            (self.run)(
                Command::new("/usr/bin/curl")
                    .args([
                        "-q",
                        "--fail",
                        "--silent",
                        "--show-error",
                        "--proto",
                        "=https",
                        "--connect-timeout",
                        "10",
                        "--max-time",
                        "35",
                        "--max-filesize",
                        &(SIZE + 1).to_string(),
                        "--output",
                    ])
                    .arg(&target)
                    .arg(URL),
                "DOWNLOAD",
                Some(40),
            )?;
        }
        verify_hash(&target, self.digest)?;
        let result = (self.run)(
            Command::new("/app/bin/osslsigncode")
                .args([
                    "verify",
                    "-index",
                    "1",
                    "-CAfile",
                    "/app/share/ploywingo/codesigningrootr45.pem",
                    "-TSA-CAfile",
                    "/app/share/ploywingo/timestamprootr45.pem",
                    "-in",
                ])
                .arg(&target),
            "SIGNATURE",
            Some(55),
        )?;
        if !EVIDENCE.iter().all(|item| result.contains(item)) {
            return Err("SIGNATURE");
        }
        Ok(target)
    }

    fn probe(&mut self, mode: &str, source: Option<&Path>, mut report: Value) -> Outcome<Value> {
        let dir = tempfile::Builder::new()
            .prefix(PROBE_PREFIX)
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
            .map_err(|_| "IO")?;
        let installer = if matches!(mode, "verify" | "test-installer") {
            let target = self.fetch(dir.path(), source)?;
            report["installer_source"] = if source.is_some() {
                "local"
            } else {
                "download"
            }
            .into();
            report["authenticode"] = "ok".into();
            Some(target)
        } else {
            None
        };
        if matches!(mode, "test-wine" | "test-installer") {
            match self.probe_wine(dir.path(), installer.as_deref()) {
                Err("WINE_BUSY") => {
                    let path = dir.keep();
                    let _ = File::create_new(path.join(".pending-cleanup"));
                    return Err("WINE_BUSY");
                }
                Err(issue) => report["error"] = issue.into(),
                Ok(()) => {
                    report["wine_prefix"] = "ok".into();
                    report["signatures"] = "ok".into();
                    if installer.is_some() {
                        report["installer_test"] = "ended".into();
                    }
                }
            }
        }
        dir.close().map_err(|_| "IO")?;
        Ok(report)
    }

    fn probe_wine(&mut self, directory: &Path, installer: Option<&Path>) -> Outcome<()> {
        let prefix = directory.join("prefix");
        let result = (|| {
            invoke_wine(
                self.run,
                &prefix,
                wine_command("wineboot").arg("-i"),
                "PREFIX",
                Some(100),
            )?;
            invoke_wine(
                self.run,
                &prefix,
                wine_command("wine").args(["reg", "import", "/app/share/ploywingo/fonts.reg"]),
                "FONTS",
                DEFAULT,
            )?;
            let fonts = invoke_wine(
                self.run,
                &prefix,
                wine_command("wine").args([
                    "reg",
                    "query",
                    r"HKCU\Software\Wine\Fonts\Replacements",
                    "/v",
                    "Segoe UI",
                ]),
                "FONTS",
                DEFAULT,
            )?;
            if !fonts.contains("LINE Seed Sans TH") {
                return Err("FONTS");
            }
            let marker = invoke_wine(
                self.run,
                &prefix,
                wine_command("wine").args([
                    r"C:\windows\syswow64\cmd.exe",
                    "/c",
                    "echo",
                    "WOW64_READY",
                ]),
                "WOW64",
                DEFAULT,
            )?;
            if !marker.lines().any(|line| line == "WOW64_READY") {
                return Err("WOW64");
            }
            (self.sign)(&prefix, &|_| (), &AtomicBool::new(false))?;
            if let Some(path) = installer {
                verify_hash(path, self.digest)?;
                invoke_wine(
                    self.run,
                    &prefix,
                    wine_command("wine").arg(path),
                    "INSTALLER",
                    None,
                )?;
            }
            Ok(())
        })();
        if invoke_wine(
            self.run,
            &prefix,
            wine_command("wineserver").arg("-w"),
            "WINE_BUSY",
            Some(120),
        )
        .is_err()
        {
            invoke_wine(
                self.run,
                &prefix,
                wine_command("wineboot").arg("-e"),
                "WINE_BUSY",
                Some(8),
            )?;
            invoke_wine(
                self.run,
                &prefix,
                wine_command("wineserver").arg("-w"),
                "WINE_BUSY",
                Some(8),
            )?;
        }
        result
    }
}

fn invoke_wine(
    run: &mut Runner<'_>,
    prefix: &Path,
    command: &mut Command,
    issue: &'static str,
    timeout: Option<u64>,
) -> Outcome<String> {
    run(command.env("WINEPREFIX", prefix), issue, timeout)
}
