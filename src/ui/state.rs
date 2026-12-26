use crate::{
    VERSION,
    launcher::{Mode, Report},
};
use std::{
    collections::VecDeque,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) type Outcome = Result<Report, &'static str>;
pub(super) enum Next {
    Display,
    Check,
    Force,
    Quit,
}

pub(super) struct State {
    pub mode: Option<Mode>,
    pub stop: Arc<AtomicBool>,
    pub installed: bool,
    pub has_profile: bool,
    pub stage: &'static str,
    pub display: &'static str,
    pub history: VecDeque<&'static str>,
    pub close_after_stop: bool,
    pub force_after_stop: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            mode: None,
            stop: Arc::default(),
            installed: false,
            has_profile: false,
            stage: "checking",
            display: "Linux x86_64",
            history: VecDeque::new(),
            close_after_stop: false,
            force_after_stop: false,
        }
    }
}

impl State {
    pub fn begin(&mut self, mode: Mode) {
        self.mode = Some(mode);
        self.stop = Arc::default();
        self.set_stage("checking");
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub fn set_stage(&mut self, stage: &'static str) {
        if stage == "preparing" {
            self.has_profile = true;
        }
        self.stage = if message(stage).is_some() {
            stage
        } else {
            "UNKNOWN"
        };
        if self.history.back() != Some(&self.stage) {
            if self.history.len() == 12 {
                self.history.pop_front();
            }
            self.history.push_back(self.stage);
        }
    }

    pub fn finish(&mut self, result: Outcome) -> Next {
        let check = matches!(self.mode.take(), Some(Mode::Check));
        if std::mem::take(&mut self.force_after_stop) && matches!(result, Err("WINE_BUSY")) {
            return Next::Force;
        }
        self.display = result.as_ref().map_or("Linux x86_64", |r| r.display);
        if std::mem::take(&mut self.close_after_stop) && matches!(result, Ok(_) | Err("stopped")) {
            return Next::Quit;
        }
        if !check && self.stopped() && !matches!(result,Err(e) if blocked(e)) {
            return Next::Check;
        }
        match result {
            Ok(report) => {
                self.installed = report.installed;
                self.has_profile = report.has_profile;
                self.set_stage(if self.installed { "ready" } else { "check" });
            }
            Err(error) => {
                if error == "INCOMPLETE" {
                    self.installed = false;
                    self.has_profile = true;
                }
                self.set_stage(error);
            }
        }
        Next::Display
    }

    pub fn can_show(&self) -> bool {
        self.stage == "running" && self.mode.is_some() && !self.stopped()
    }

    pub fn can_force(&self) -> bool {
        match self.mode {
            None => self.stage == "WINE_BUSY",
            Some(Mode::Open | Mode::Install | Mode::Repair) => {
                !self.stopped() && matches!(self.stage, "running" | "session" | "finishing")
            }
            _ => false,
        }
    }

    pub fn can_remove(&self) -> bool {
        self.mode.is_none()
            && self.has_profile
            && (!blocked(self.stage) || self.stage == "INCOMPLETE")
    }

    pub fn action(&self) -> Action {
        match self.stage {
            "running" if self.can_show() => Action::Show,
            "timeout" => Action::Quit,
            "CLIENT" | "INCOMPLETE" => Action::Repair,
            stage if blocked(stage) => Action::Check,
            _ if self.installed => Action::Open,
            _ => Action::Install,
        }
    }

    pub fn stop_label(&self) -> &'static str {
        match self.stage {
            "finishing" | "session" => "Close session",
            "running" => "Close LINE",
            "signing" => "Stop",
            _ if matches!(self.mode, Some(Mode::Open)) => "Close LINE",
            _ => "Stop installation",
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    Show,
    Quit,
    Repair,
    Check,
    Open,
    Install,
}

impl Action {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Show => "Show LINE",
            Self::Quit => "Quit launcher",
            Self::Repair => "Repair LINE…",
            Self::Check => "Check again",
            Self::Open => "Open LINE",
            Self::Install => "Install LINE",
        }
    }
}

pub(super) fn blocked(stage: &str) -> bool {
    matches!(
        stage,
        "CLIENT" | "INCOMPLETE" | "PROFILE" | "BUSY" | "WINE_BUSY" | "IO" | "REMOVE" | "UNKNOWN"
    )
}

pub(super) fn message(stage: &str) -> Option<&'static str> {
    Some(match stage {
        "removing" => "Uninstalling LINE…",
        "REMOVE" => "LINE was only partly removed. Check again.",
        "checking" => "Checking LINE…",
        "verifying" => "Downloading and checking the installer…",
        "verifying-local" => "Checking the installer…",
        "preparing" => "Setting up Wine…",
        "signing" => "Preparing Wine libraries for LINE…",
        "installing" => "Continue in the LINE installer.",
        "starting" => "Starting LINE…",
        "running" => "Running",
        "finishing" => "Waiting for Wine to exit…",
        "session" => "Wine is running.",
        "UNKNOWN" => "Could not determine the current status.",
        "stopping" => "Closing…",
        "forcing" => "Stopping Wine…",
        "timeout" => "Wine may still be running. You can quit the launcher.",
        "stopped" => "Stopped",
        "check" => "LINE isn't installed yet.",
        "CLIENT" => "This copy of LINE doesn't match the supported version.",
        "PROFILE" => "Invalid profile path.",
        "INCOMPLETE" => "Installation incomplete. LINE was not found.",
        "LAUNCH" => "Could not start LINE.",
        "verify" => "Signature, timestamp and revocation checks passed",
        "test-installer" => "Test ended. Temporary profile removed.",
        "DISPLAY" => "Cannot connect to the display. Check X11 or Wayland.",
        "SANDBOX" => "Open the Flatpak application.",
        "RUNTIME" => "Wine version mismatch. Reinstall the package.",
        "SPACE" => "Free at least 1 GiB for LINE and temporary files.",
        "ARCH" => "This build requires x86_64.",
        "SOURCE" => "Cannot read the selected file. Choose LineInst.exe again.",
        "CHANGED" => "The installer doesn't match the expected file. Check for a launcher update.",
        "DOWNLOAD" => "Download failed. Check your connection and retry.",
        "SIGNATURE" => {
            "Couldn't verify the installer’s signature. Check your connection and try again."
        }
        "BUSY" => "Another operation is in progress.",
        "FONTS" => "Font check failed. Reinstall the package.",
        "FOLDERS" => r"Could not update shared folders. Check C:\Linux for a name conflict.",
        "WOW64" => "Wine cannot run 32-bit programs. Check the multiarch permission.",
        "PREFIX" => "Wine initialization failed.",
        "SIGNING" => "Couldn't prepare Wine's libraries for LINE. Try again.",
        "INSTALLER" => "The installer exited with an error or was closed before finishing.",
        "WINE_BUSY" => "Wine may still be running. Check again before forcing it to quit.",
        "IO" => "System error. Check storage and app permissions.",
        "ready" => VERSION,
        _ => return None,
    })
}

pub(super) fn session_status(previous: &'static str, proc: &Path) -> &'static str {
    match crate::launcher::client_running(proc) {
        Ok(true) => "running",
        Ok(false) if previous == "running" => "finishing",
        Ok(false) => previous,
        Err(_) => "session",
    }
}
