use crate::Outcome;
use std::{
    fs::{self, File},
    io::{self, Read, Seek, SeekFrom},
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

pub(crate) type Runner<'a> =
    dyn FnMut(&mut Command, &'static str, Option<u64>) -> Outcome<String> + 'a;
pub(crate) type Sign = fn(&Path, &dyn Fn(&'static str), &AtomicBool) -> Outcome<()>;

const DIR: &str = ".ploywingo-signing";
const MARKER: &str = "complete";
const PROFILE: &str = "1";
const OPENSSL: &str = "/usr/bin/openssl";
const OSSLSIGNCODE: &str = "/app/bin/osslsigncode";
const SUBJECT: &str = "/C=US/ST=Washington/L=Redmond/O=Microsoft Corporation/CN=Microsoft Windows";
const SIGNER: &str = "Microsoft Windows";
const CRITICAL: [&str; 7] = [
    "crypt32.dll",
    "winhttp.dll",
    "version.dll",
    "gdiplus.dll",
    "gdi32.dll",
    "dwmapi.dll",
    "msimg32.dll",
];

pub(crate) fn prepare(
    prefix: &Path,
    progress: &dyn Fn(&'static str),
    stop: &AtomicBool,
) -> Outcome<()> {
    let mut run =
        |cmd: &mut Command, issue: &'static str, timeout: Option<u64>| execute(cmd, issue, timeout);
    prepare_with_runner(prefix, &mut run, progress, stop)
}

fn prepare_with_runner(
    prefix: &Path,
    run: &mut Runner<'_>,
    progress: &dyn Fn(&'static str),
    stop: &AtomicBool,
) -> Outcome<()> {
    if is_current(prefix, run)? {
        return Ok(());
    }
    let dir = ensure_dir(prefix)?;
    if stop.load(Ordering::Relaxed) {
        return Err("stopped");
    }
    let (cert, key) = ensure_certificate(prefix, run)?;
    progress("signing");
    for file in dll_files(prefix)? {
        if stop.load(Ordering::Relaxed) {
            return Err("stopped");
        }
        if !is_pe(&file)? {
            continue;
        }
        sign_file(&file, &cert, &key, run)?;
    }
    if stop.load(Ordering::Relaxed) {
        return Err("stopped");
    }
    if !verify_critical(prefix, &cert, run)? {
        return Err("SIGNING");
    }
    fs::write(dir.join(MARKER), PROFILE).map_err(|_| "SIGNING")?;
    Ok(())
}

fn is_current(prefix: &Path, run: &mut Runner<'_>) -> Outcome<bool> {
    let dir = prefix.join(DIR);
    let meta = match fs::symlink_metadata(&dir) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err("SIGNING"),
    };
    if !meta.file_type().is_dir() || meta.uid() != unsafe { libc::getuid() } {
        return Err("SIGNING");
    }
    let cert = dir.join("cert.pem");
    let marker = dir.join(MARKER);
    if !is_regular(&cert)? || !is_regular(&dir.join("key.pem"))? {
        return Ok(false);
    }
    if fs::read_to_string(&marker).ok().as_deref() != Some(PROFILE) {
        return Ok(false);
    }
    let marker_time = match fs::metadata(&marker).and_then(|meta| meta.modified()) {
        Ok(time) => time,
        Err(_) => return Ok(false),
    };
    if !verify_critical(prefix, &cert, run)? {
        return Ok(false);
    }
    for file in dll_files(prefix)? {
        let modified = fs::metadata(&file)
            .and_then(|meta| meta.modified())
            .map_err(|_| "SIGNING")?;
        if modified > marker_time {
            return Ok(false);
        }
    }
    Ok(true)
}

fn ensure_dir(prefix: &Path) -> Outcome<PathBuf> {
    let dir = prefix.join(DIR);
    match fs::symlink_metadata(&dir) {
        Ok(meta) if meta.file_type().is_dir() && meta.uid() == unsafe { libc::getuid() } => (),
        Ok(_) => return Err("SIGNING"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::DirBuilder::new()
                .mode(0o700)
                .create(&dir)
                .map_err(|_| "SIGNING")?;
        }
        Err(_) => return Err("SIGNING"),
    }
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|_| "SIGNING")?;
    Ok(dir)
}

fn is_regular(path: &Path) -> Outcome<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(meta.file_type().is_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("SIGNING"),
    }
}

fn ensure_certificate(prefix: &Path, run: &mut Runner<'_>) -> Outcome<(PathBuf, PathBuf)> {
    let dir = ensure_dir(prefix)?;
    let cert = dir.join("cert.pem");
    let key = dir.join("key.pem");
    if is_regular(&cert)? && is_regular(&key)? {
        return Ok((cert, key));
    }
    let cert_tmp = dir.join(".cert.pem.tmp");
    let key_tmp = dir.join(".key.pem.tmp");
    let _ = fs::remove_file(&cert_tmp);
    let _ = fs::remove_file(&key_tmp);
    let result = (run)(
        Command::new(OPENSSL)
            .args([
                "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "3650", "-sha256",
                "-keyout",
            ])
            .arg(&key_tmp)
            .arg("-out")
            .arg(&cert_tmp)
            .args([
                "-subj",
                SUBJECT,
                "-addext",
                "subjectAltName=DNS:microsoft.com",
            ]),
        "SIGNING",
        Some(20),
    );
    if result.is_err()
        || fs::set_permissions(&key_tmp, fs::Permissions::from_mode(0o600)).is_err()
        || fs::set_permissions(&cert_tmp, fs::Permissions::from_mode(0o600)).is_err()
        || fs::rename(&key_tmp, &key).is_err()
        || fs::rename(&cert_tmp, &cert).is_err()
    {
        let _ = fs::remove_file(&cert_tmp);
        let _ = fs::remove_file(&key_tmp);
        return Err("SIGNING");
    }
    Ok((cert, key))
}

fn dll_files(prefix: &Path) -> Outcome<Vec<PathBuf>> {
    let mut files = Vec::new();
    for arch in ["system32", "syswow64"] {
        let entries =
            fs::read_dir(prefix.join("drive_c/windows").join(arch)).map_err(|_| "SIGNING")?;
        for entry in entries {
            let entry = entry.map_err(|_| "SIGNING")?;
            if !entry.file_type().map_err(|_| "SIGNING")?.is_file() {
                continue;
            }
            let path = entry.path();
            if path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
            {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

fn is_pe(path: &Path) -> Outcome<bool> {
    let mut file = File::open(path).map_err(|_| "SIGNING")?;
    let mut header = [0u8; 64];
    if file.read_exact(&mut header).is_err() {
        return Ok(false);
    }
    if &header[..2] != b"MZ" {
        return Ok(false);
    }
    let offset = u32::from_le_bytes(header[0x3c..0x40].try_into().unwrap()) as u64;
    if file.seek(SeekFrom::Start(offset)).is_err() {
        return Ok(false);
    }
    let mut signature = [0u8; 4];
    if file.read_exact(&mut signature).is_err() {
        return Ok(false);
    }
    Ok(&signature == b"PE\0\0")
}

fn sign_file(file: &Path, cert: &Path, key: &Path, run: &mut Runner<'_>) -> Outcome<()> {
    let original = fs::symlink_metadata(file).map_err(|_| "SIGNING")?;
    if !original.file_type().is_file() {
        return Err("SIGNING");
    }
    let mut name = file.file_name().ok_or("SIGNING")?.to_os_string();
    name.push(".ploywingo-tmp");
    let tmp = file.with_file_name(name);
    let _ = fs::remove_file(&tmp);
    let result = (run)(
        Command::new(OSSLSIGNCODE)
            .args(["sign", "-certs"])
            .arg(cert)
            .arg("-key")
            .arg(key)
            .args(["-h", "sha256", "-n", SIGNER, "-in"])
            .arg(file)
            .arg("-out")
            .arg(&tmp),
        "SIGNING",
        Some(15),
    );
    if result.is_err()
        || fs::set_permissions(&tmp, original.permissions()).is_err()
        || fs::rename(&tmp, file).is_err()
    {
        let _ = fs::remove_file(&tmp);
        return Err("SIGNING");
    }
    Ok(())
}

fn verify_one(file: &Path, cert: &Path, run: &mut Runner<'_>) -> bool {
    match (run)(
        Command::new(OSSLSIGNCODE)
            .args(["verify", "-CAfile"])
            .arg(cert)
            .arg("-in")
            .arg(file),
        "SIGNING",
        Some(10),
    ) {
        Ok(output) => {
            output.contains("Subject: CN=Microsoft Windows")
                && output.contains("Signature verification: ok")
        }
        Err(_) => false,
    }
}

fn verify_critical(prefix: &Path, cert: &Path, run: &mut Runner<'_>) -> Outcome<bool> {
    for arch in ["system32", "syswow64"] {
        for name in CRITICAL {
            let file = prefix.join("drive_c/windows").join(arch).join(name);
            if !is_regular(&file)? {
                return Ok(false);
            }
            if !verify_one(&file, cert, run) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

fn execute(cmd: &mut Command, issue: &'static str, timeout: Option<u64>) -> Outcome<String> {
    cmd.current_dir("/").stdin(Stdio::null());
    let Some(seconds) = timeout else {
        let status = cmd
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|_| issue)?;
        return if status.success() {
            Ok(String::new())
        } else {
            Err(issue)
        };
    };
    let mut output = tempfile::tempfile().map_err(|_| issue)?;
    let mut child = cmd
        .stdout(output.try_clone().map_err(|_| issue)?)
        .stderr(output.try_clone().map_err(|_| issue)?)
        .spawn()
        .map_err(|_| issue)?;
    let start = Instant::now();
    let limit = Duration::from_secs(seconds);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(issue),
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(issue);
            }
        }
    }
    output.rewind().map_err(|_| issue)?;
    let mut data = Vec::new();
    output
        .take(1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(|_| issue)?;
    if data.len() > 1024 * 1024 {
        return Err(issue);
    }
    Ok(String::from_utf8_lossy(&data).into_owned())
}

#[cfg(test)]
mod tests;
