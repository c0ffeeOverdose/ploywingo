use crate::folders::FOLDERS;
use gtk::glib;
use std::{fs, io, os::unix::fs::symlink, path::Path, process::Stdio};

pub(super) fn sync(prefix: &Path) -> io::Result<()> {
    let info = glib::KeyFile::new();
    if !Path::new("/.flatpak-info").exists() {
        return Ok(());
    }
    info.load_from_file("/.flatpak-info", glib::KeyFileFlags::NONE)
        .map_err(io::Error::other)?;
    let grants = info
        .string_list("Context", "filesystems")
        .unwrap_or_default();
    let home = glib::home_dir();
    let mut shared = false;
    let mut downloads = false;
    for (label, grant, directory) in FOLDERS {
        let target = glib::user_special_dir(directory).filter(|path| {
            grants.iter().any(|entry| entry.as_str() == grant)
                && path.is_absolute()
                && !home.starts_with(path)
                && path.is_dir()
        });
        update(prefix, label, target.as_deref())?;
        shared |= target.is_some();
        downloads |= label == "Downloads" && target.is_some();
    }
    let dir = prefix.join(".ploywingo-folders");
    let marker = dir.join(".sidebar");
    let layout = if downloads {
        "downloads"
    } else if shared {
        "linux"
    } else {
        "off"
    };
    if dir.is_dir()
        && !marker.is_symlink()
        && fs::read_to_string(&marker).as_deref().ok() != Some(layout)
    {
        update_sidebar(prefix, shared, downloads)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        io::Write::write_all(&mut file, layout.as_bytes())?;
        file.persist(marker)?;
    }
    Ok(())
}

fn update_sidebar(prefix: &Path, shared: bool, downloads: bool) -> io::Result<()> {
    const KEY: &str = r"HKCU\Software\QtProject\OrganizationDefaults\FileDialog";
    let reg = || {
        let mut command = crate::engine::wine_command("wine");
        command
            .env("WINEPREFIX", prefix)
            .arg("reg")
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        command
    };
    let mut data = tempfile::tempfile()?;
    let query = reg()
        .args(["query", KEY, "/v", "shortcuts"])
        .stdout(data.try_clone()?)
        .status()?;
    io::Seek::rewind(&mut data)?;
    let mut bytes = Vec::new();
    io::Read::read_to_end(&mut data, &mut bytes)?;
    let output = String::from_utf8_lossy(&bytes);
    let current = if query.success() {
        let Some((_, list)) = output.split_once("REG_MULTI_SZ") else {
            return Ok(());
        };
        list.trim()
    } else if query.code() == Some(1) {
        ""
    } else {
        return Err(io::Error::other("Cannot read file picker settings"));
    };
    let user = glib::user_name();
    let Some(user) = user.to_str() else {
        return Ok(());
    };
    let Some(list) = sidebar(current, user, shared, downloads) else {
        return Ok(());
    };
    for (name, kind, value) in [
        ("sidebarWidth", "REG_DWORD", "160"),
        ("shortcuts", "REG_MULTI_SZ", list.as_str()),
    ] {
        let result = reg()
            .args(["add", KEY, "/v", name, "/t", kind, "/d", value, "/f"])
            .stdout(Stdio::null())
            .status()?;
        if !result.success() {
            return Err(io::Error::other("Cannot update file picker settings"));
        }
    }
    Ok(())
}

fn sidebar(current: &str, user: &str, shared: bool, downloads: bool) -> Option<String> {
    let defaults = format!(r"file:\0file:///C:/users/{user}");
    let linux = format!(r"file:///C:/Linux\0{defaults}");
    let with_downloads = format!(r"file:///C:/Linux/Downloads\0{linux}");
    if current != defaults && current != linux && current != with_downloads && !current.is_empty() {
        return None;
    }
    let next = if downloads {
        with_downloads
    } else if shared {
        linux
    } else {
        defaults
    };
    (current != next && (shared || !current.is_empty())).then_some(next)
}

fn update(prefix: &Path, label: &str, target: Option<&Path>) -> io::Result<()> {
    let drive = prefix.join("drive_c");
    let shortcut = drive.join("Linux");
    let relative = Path::new("../.ploywingo-folders");
    let dir = prefix.join(".ploywingo-folders");
    if target.is_none() && !dir.try_exists()? {
        return Ok(());
    }
    if !drive.symlink_metadata()?.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    if !dir.symlink_metadata()?.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    if target.is_some() && fs::read_link(&shortcut).as_deref().ok() != Some(relative) {
        symlink(relative, &shortcut)?;
    }
    let link = dir.join(label);
    if let Ok(old) = fs::read_link(&link) {
        if Some(old.as_path()) == target {
            return Ok(());
        }
        fs::remove_file(&link)?;
    }
    if let Some(path) = target {
        symlink(path, link)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_updates_only_the_default_and_managed_shortcuts() {
        let defaults = r"file:\0file:///C:/users/test";
        let linux = sidebar("", "test", true, false).unwrap();
        let downloads = sidebar(defaults, "test", true, true).unwrap();
        assert!(downloads.starts_with(r"file:///C:/Linux/Downloads\0"));
        assert_eq!(sidebar(&downloads, "test", true, true), None);
        assert_eq!(
            sidebar(&downloads, "test", true, false),
            Some(linux.clone())
        );
        assert_eq!(
            sidebar(&linux, "test", false, false).as_deref(),
            Some(defaults)
        );
        assert_eq!(sidebar("file:///C:/custom", "test", true, true), None);
    }

    #[test]
    fn disconnect_keeps_both_originals() {
        let tmp = tempfile::tempdir().unwrap();
        let prefix = tmp.path();
        let local = prefix.join("drive_c/users/test/Downloads");
        let host = prefix.join("host");
        fs::create_dir_all(&local).unwrap();
        fs::create_dir(&host).unwrap();
        fs::write(local.join("old"), "private").unwrap();
        let shared = prefix.join("drive_c/Linux/Downloads");
        for _ in 0..2 {
            update(prefix, "Downloads", Some(&host)).unwrap();
        }
        fs::write(shared.join("new"), "saved").unwrap();
        update(prefix, "Downloads", None).unwrap();
        assert!(!shared.is_symlink());
        assert_eq!(fs::read_to_string(host.join("new")).unwrap(), "saved");
        assert_eq!(fs::read_to_string(local.join("old")).unwrap(), "private");
    }

    #[test]
    fn never_writes_through_an_existing_linux_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let existing = tmp.path().join("drive_c/Linux");
        fs::create_dir_all(&existing).unwrap();
        assert!(update(tmp.path(), "Pictures", Some(tmp.path())).is_err());
        assert!(existing.read_dir().unwrap().next().is_none());
    }
}
