use crate::{Outcome, VERSION, engine, signing};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, File},
    io::{self, ErrorKind},
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

#[cfg(feature = "desktop")]
mod shares;
#[cfg(test)]
mod tests;
mod wine;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Check,
    Install,
    Repair,
    Open,
    Uninstall,
    Purge,
    ClearUnusedProfile,
    Force,
}

#[derive(Debug)]
pub struct Report {
    pub display: &'static str,
    pub installed: bool,
    pub has_profile: bool,
}

struct Runtime {
    command: fn(&str) -> Command,
    fetch: fn(&Path, Option<&Path>) -> Outcome<PathBuf>,
    check_hash: fn(&Path) -> Outcome<()>,
    sign: signing::Sign,
    client_hash: &'static str,
}

const WINE: Runtime = Runtime {
    command: engine::wine_command,
    fetch: engine::fetch_verified,
    check_hash: engine::check_hash,
    sign: signing::prepare,
    client_hash: "a4110992bdd7199005c5e4ded02202f1a1279b82680163efa9c8ccc344bb6ac7",
};

fn entries(path: &Path) -> Outcome<Vec<PathBuf>> {
    match fs::read_dir(path) {
        Ok(items) => items
            .map(|item| item.map(|e| e.path()).map_err(|_| "IO"))
            .collect(),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(Vec::new())
        }
        Err(_) => Err("IO"),
    }
}

pub(crate) fn client_running(proc: &Path) -> io::Result<bool> {
    if fs::read(proc.join("1/comm"))?.trim_ascii() != b"bwrap" {
        return Err(ErrorKind::Unsupported.into());
    }
    for entry in fs::read_dir(proc)? {
        let entry = entry?;
        if !entry
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
        {
            continue;
        }
        match fs::read(entry.path().join("comm")) {
            Ok(name) if name.trim_ascii().eq_ignore_ascii_case(b"line.exe") => return Ok(true),
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => (),
        }
    }
    Ok(false)
}

fn client_files(prefix: &Path) -> Outcome<Vec<PathBuf>> {
    let mut clients = Vec::new();
    for user in entries(&prefix.join("drive_c/users"))? {
        for version in entries(&user.join("AppData/Local/LINE/bin"))? {
            let client = version.join("LINE.exe");
            let meta = match client.symlink_metadata() {
                Ok(meta) => meta,
                Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                    continue;
                }
                Err(_) => return Err("IO"),
            };
            let expected = prefix
                .canonicalize()
                .map_err(|_| "PROFILE")?
                .join(client.strip_prefix(prefix).unwrap());
            if client.canonicalize().map_err(|_| "PROFILE")? != expected {
                return Err("PROFILE");
            }
            if !meta.is_file() {
                return Err("CLIENT");
            }
            clients.push(client);
        }
    }
    Ok(clients)
}

impl Runtime {
    fn installed_client(&self, prefix: &Path) -> Outcome<Option<PathBuf>> {
        let mut files = client_files(prefix)?;
        let Some(client) = files.pop() else {
            return Ok(None);
        };
        if !files.is_empty() || client.parent().unwrap().file_name().unwrap() != VERSION {
            return Err("CLIENT");
        }
        let mut hash = Sha256::new();
        let mut file = File::open(&client).map_err(|_| "IO")?;
        io::copy(&mut file, &mut hash).map_err(|_| "IO")?;
        if format!("{:x}", hash.finalize()) != self.client_hash {
            return Err("CLIENT");
        }
        Ok(Some(client))
    }

    fn operate(
        &self,
        root: &Path,
        mode: Mode,
        progress: &dyn Fn(&'static str),
        source: Option<&Path>,
        stop: &AtomicBool,
    ) -> Outcome<bool> {
        if !root.is_absolute() {
            return Err("PROFILE");
        }
        engine::exclusive(root, || {
            self.operate_locked(root, mode, progress, source, stop)
        })
    }

    fn operate_locked(
        &self,
        root: &Path,
        mode: Mode,
        progress: &dyn Fn(&'static str),
        source: Option<&Path>,
        stop: &AtomicBool,
    ) -> Outcome<bool> {
        use Mode::*;
        let prefix = root.join("standard-wine");
        let session = wine::Session {
            prefix: &prefix,
            runtime: self,
            stop,
        };
        let exists = match prefix.symlink_metadata() {
            Ok(meta) => {
                // SAFETY: getuid has no parameters or preconditions.
                if !meta.is_dir() || meta.uid() != unsafe { libc::getuid() } {
                    return Err("PROFILE");
                }
                if mode == Force {
                    progress("forcing");
                    // -k fails for an already idle server. Only -w confirms exit.
                    let _ = session.control("wineserver", "-k", wine::STOP_TIMEOUT);
                }
                session.control("wineserver", "-w", Duration::from_secs(5))?;
                true
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if matches!(mode, Uninstall | Purge | ClearUnusedProfile | Force) {
                    return Err("PROFILE");
                }
                false
            }
            Err(_) => return Err("IO"),
        };
        if matches!(mode, Uninstall | Purge | ClearUnusedProfile) {
            progress("removing");
        }
        let client = if mode == Repair {
            client_files(&prefix)?;
            None
        } else {
            self.installed_client(&prefix)?
        };
        match mode {
            Check | Force => Ok(client.is_some()),
            ClearUnusedProfile => {
                if client.is_some() {
                    return Err("PROFILE");
                }
                fs::remove_dir_all(&prefix).map_err(|_| "REMOVE")?;
                Ok(false)
            }
            Uninstall | Purge => {
                let client = client.ok_or("INCOMPLETE")?;
                let target = if mode == Purge {
                    &prefix
                } else {
                    client.parent().unwrap().parent().unwrap()
                };
                fs::remove_dir_all(target).map_err(|_| "REMOVE")?;
                Ok(false)
            }
            Open => {
                let client = client.ok_or("INCOMPLETE")?;
                (self.sign)(&prefix, progress, stop)?;
                session.run(&client, false, progress)?;
                Ok(self.installed_client(&prefix)?.is_some())
            }
            Install if client.is_some() => Ok(true),
            Install | Repair => {
                engine::check_space(root)?;
                let dir = tempfile::Builder::new()
                    .prefix("ploywingo-installer-")
                    .permissions(fs::Permissions::from_mode(0o700))
                    .tempdir_in("/tmp")
                    .map_err(|_| "IO")?;
                progress(if source.is_some() {
                    "verifying-local"
                } else {
                    "verifying"
                });
                let installer = (self.fetch)(dir.path(), source)?;
                if stop.load(Ordering::Relaxed) {
                    return Err("stopped");
                }
                if !exists {
                    fs::DirBuilder::new()
                        .mode(0o700)
                        .create(&prefix)
                        .map_err(|_| "IO")?;
                }
                let result = session.run(&installer, true, progress);
                if result == Err("WINE_BUSY") {
                    let _ = dir.keep();
                }
                result?;
                self.installed_client(&prefix)?.ok_or("INCOMPLETE")?;
                Ok(true)
            }
        }
    }
}

pub fn perform(
    mode: Mode,
    progress: impl Fn(&'static str),
    source: Option<&Path>,
    stop: &AtomicBool,
) -> Outcome<Report> {
    progress("checking");
    let display = engine::check_local()?;
    let root = env::var_os("XDG_DATA_HOME").ok_or("PROFILE")?;
    let installed = WINE.operate(Path::new(&root), mode, &progress, source, stop)?;
    let has_profile = Path::new(&root).join("standard-wine").is_dir();
    Ok(Report {
        display,
        installed,
        has_profile,
    })
}
