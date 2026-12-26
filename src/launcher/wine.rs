use super::{Outcome, Runtime};
use std::{
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

pub(super) const STOP_TIMEOUT: Duration = Duration::from_secs(8);

pub(super) struct Session<'a> {
    pub prefix: &'a Path,
    pub runtime: &'a Runtime,
    pub stop: &'a AtomicBool,
}

fn wait_until(child: &mut Child, deadline: Instant) -> Outcome<Option<ExitStatus>> {
    loop {
        if let Some(status) = child.try_wait().map_err(|_| "WINE_BUSY")? {
            return Ok(Some(status));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(None);
        }
        thread::sleep(left.min(Duration::from_millis(25)));
    }
}

fn reap_helper(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

impl Session<'_> {
    pub(super) fn app_command(&self, executable: &Path) -> Command {
        let mut app = self.command("wine");
        // Wine filters Unix QT_* variables and strips WINE from WINEQT_*.
        app.env("WINEQT_QPA_PLATFORM", "windows:dialogs=none")
            // From Z:\ Qt detects /.flatpak-info and ignores Windows theme colors.
            .current_dir(self.prefix.join("drive_c"))
            .arg(executable);
        app
    }

    fn command(&self, name: &str) -> Command {
        let mut cmd = (self.runtime.command)(name);
        cmd.env("WINEPREFIX", self.prefix)
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        cmd
    }

    pub fn control(&self, name: &str, flag: &str, timeout: Duration) -> Outcome<()> {
        let mut child = self
            .command(name)
            .arg(flag)
            .spawn()
            .map_err(|_| "WINE_BUSY")?;
        match wait_until(&mut child, Instant::now() + timeout) {
            Ok(Some(status)) if status.success() => Ok(()),
            Ok(Some(_)) => Err("WINE_BUSY"),
            _ => {
                reap_helper(&mut child);
                Err("WINE_BUSY")
            }
        }
    }

    fn request_shutdown(&self, child: &mut Child) -> Outcome<()> {
        let deadline = Instant::now() + STOP_TIMEOUT;
        for wait in [Duration::from_secs(2), STOP_TIMEOUT] {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                break;
            }
            self.control("wineboot", "-e", remaining)?;
            if wait_until(child, deadline.min(Instant::now() + wait))?.is_some() {
                return Err("stopped");
            }
        }
        Err("WINE_BUSY")
    }

    fn supervise(
        &self,
        command: &mut Command,
        issue: &'static str,
        timeout: Option<Duration>,
    ) -> Outcome<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err("stopped");
        }
        let mut child = command.spawn().map_err(|_| issue)?;
        let deadline = timeout.map(|limit| Instant::now() + limit);
        let result = loop {
            match child.try_wait() {
                Ok(Some(status)) => return if status.success() { Ok(()) } else { Err(issue) },
                Ok(None) => (),
                Err(_) => break Err(issue),
            }
            thread::sleep(Duration::from_millis(150));
            if self.stop.load(Ordering::Relaxed) {
                break self.request_shutdown(&mut child);
            }
            if deadline.is_some_and(|limit| Instant::now() >= limit) {
                break Err(issue);
            }
        };
        if !matches!(child.try_wait(), Ok(Some(_))) {
            if timeout.is_some() {
                reap_helper(&mut child);
            } else {
                // A failed graceful stop must not kill LINE or its installer.
                thread::spawn(move || {
                    let _ = child.wait();
                });
            }
        }
        result
    }

    pub(super) fn wait_for_client(&self, proc: &Path) -> Outcome<()> {
        // The process started by Wine can hand off to a background LINE.exe.
        let mut server = self
            .command("wineserver")
            .arg("-w")
            .spawn()
            .map_err(|_| "WINE_BUSY")?;
        let mut idle_since = None;
        let result = loop {
            if self.stop.load(Ordering::Relaxed) {
                break self.request_shutdown(&mut server);
            }
            if super::client_running(proc).unwrap_or(false) {
                idle_since = None;
            } else if idle_since.get_or_insert_with(Instant::now).elapsed() >= STOP_TIMEOUT {
                break Err("WINE_BUSY");
            }
            match wait_until(&mut server, Instant::now() + Duration::from_millis(300)) {
                Ok(Some(status)) => return status.success().then_some(()).ok_or("WINE_BUSY"),
                Err(e) => break Err(e),
                Ok(None) => (),
            }
        };
        reap_helper(&mut server);
        result
    }

    pub fn run(
        &self,
        executable: &Path,
        installing: bool,
        progress: &dyn Fn(&'static str),
    ) -> Outcome<()> {
        let result = (|| {
            if installing {
                progress("preparing");
                self.supervise(
                    self.command("wineboot").arg("-i"),
                    "PREFIX",
                    Some(Duration::from_secs(100)),
                )?;
                self.supervise(
                    self.command("wine")
                        .args(["reg", "import", "/app/share/ploywingo/fonts.reg"]),
                    "FONTS",
                    Some(Duration::from_secs(30)),
                )?;
                (self.runtime.sign)(self.prefix, progress, self.stop)?;
                (self.runtime.check_hash)(executable)?;
            }
            #[cfg(feature = "desktop")]
            super::shares::sync(self.prefix).map_err(|_| "FOLDERS")?;
            let (stage, issue) = if installing {
                ("installing", "INSTALLER")
            } else {
                ("running", "LAUNCH")
            };
            progress(stage);
            self.supervise(&mut self.app_command(executable), issue, None)?;
            if installing {
                // The bootstrapper can exit before its installer or LINE does.
                self.supervise(self.command("wineserver").arg("-w"), "WINE_BUSY", None)?;
            }
            Ok(())
        })();
        if !installing && matches!(result, Ok(()) | Err("LAUNCH")) {
            let proc = Path::new("/proc");
            let handed_off = super::client_running(proc).unwrap_or(false);
            self.wait_for_client(proc)?;
            return if handed_off { Ok(()) } else { result };
        }
        if result != Err("WINE_BUSY") && !(installing && result.is_ok()) {
            self.control("wineserver", "-w", STOP_TIMEOUT)?;
        }
        result
    }
}
