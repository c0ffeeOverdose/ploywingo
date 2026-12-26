use super::{Mode::*, *};
use std::{os::unix::fs::symlink, thread, time::Instant};

const FAKE_WINE: &str = r#"
set -eu
start_dir=$PWD
cd "$WINEPREFIX"
printf '%s %s\n' "$0" "$*" >> ../calls
case "$0 $1" in
    'wineserver -w')
        while test -e ../background; do sleep .05; done
        test ! -e ../busy ;;
    'wineserver -k') test ! -e ../kill-fails ;;
    'wineboot -e') exit 1 ;;
    'wine reg') ;;
    'wineboot -i') mkdir -p drive_c ;;
    'wine '*/installer)
        test "${WINEQT_QPA_PLATFORM:-}" = windows:dialogs=none || exit 1
        test -f signed || exit 1
        test ! -e ../empty || exit 0
        bin="drive_c/users/test/AppData/Local/LINE/bin/$VERSION"
        mkdir -p "$bin"
        printf client > "$bin/LINE.exe" ;;
    'wine '*/LINE.exe)
        test "$start_dir" = "$WINEPREFIX/drive_c" || exit 1
        test "${WINEQT_QPA_PLATFORM:-}" = windows:dialogs=none || exit 1
        test -f signed || exit 1
        test -f "$1"
        if test -e ../wait; then
            touch ../running
            sleep 0.6
            touch ../exited
        fi ;;
    *) exit 1 ;;
esac
"#;

struct Fixture {
    root: tempfile::TempDir,
    prefix: PathBuf,
    client: PathBuf,
    runtime: Runtime,
    stop: AtomicBool,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let prefix = root.path().join("standard-wine");
        let client = prefix
            .join("drive_c/users/test/AppData/Local/LINE/bin")
            .join(VERSION)
            .join("LINE.exe");
        let runtime = Runtime {
            command: |program| {
                let mut cmd = Command::new("/bin/sh");
                cmd.args(["-ec", FAKE_WINE, program])
                    .env("VERSION", VERSION);
                cmd
            },
            fetch: |dir, _| {
                let file = dir.join("installer");
                fs::write(&file, "verified").unwrap();
                Ok(file)
            },
            check_hash: |file| {
                assert_eq!(fs::read(file).unwrap(), b"verified");
                Ok(())
            },
            sign: |prefix, _, _| fs::write(prefix.join("signed"), b"signed").map_err(|_| "SIGNING"),
            client_hash: "948fe603f61dc036b5c596dc09fe3ce3f3d30dc90f024c85f3c82db2ccab679d",
        };
        Self {
            root,
            prefix,
            client,
            runtime,
            stop: AtomicBool::new(false),
        }
    }

    fn installed() -> Self {
        let f = Self::new();
        fs::create_dir_all(f.client.parent().unwrap()).unwrap();
        fs::write(&f.client, "client").unwrap();
        f
    }

    fn run(&self, mode: Mode) -> Outcome<bool> {
        self.runtime
            .operate(self.root.path(), mode, &|_| (), None, &self.stop)
    }

    fn mark(&self, flag: &str) {
        fs::write(self.root.path().join(flag), "").unwrap();
    }
    fn calls(&self) -> String {
        fs::read_to_string(self.root.path().join("calls")).unwrap()
    }
}

#[test]
fn check_and_open_do_not_install() {
    let f = Fixture::new();
    assert_eq!(f.run(Check), Ok(false));
    assert_eq!(f.run(Open), Err("INCOMPLETE"));
    for mode in [Uninstall, Purge, ClearUnusedProfile, Force] {
        assert_eq!(f.run(mode), Err("PROFILE"));
    }
    assert!(!f.prefix.exists());
}

#[test]
fn install_persists_and_open_uses_only_installed_client() {
    let mut f = Fixture::new();
    assert_eq!(f.run(Install), Ok(true));
    assert!(f.prefix.join("signed").is_file());
    assert!(
        f.calls()
            .starts_with("wineboot -i\nwine reg import /app/share/ploywingo/fonts.reg\nwine ")
    );
    assert!(f.calls().ends_with("/installer\nwineserver -w\n"));
    f.runtime.fetch = |_, _| panic!("unexpected download");
    fs::remove_file(f.prefix.join("signed")).unwrap();
    for mode in [Check, Install, Open] {
        assert_eq!(f.run(mode), Ok(true));
    }
    assert!(f.prefix.join("signed").is_file());
    assert!(
        f.calls()
            .ends_with(&format!("wine {}\nwineserver -w\n", f.client.display()))
    );
}

#[test]
fn signing_failure_stops_before_installer_or_line() {
    let mut f = Fixture::new();
    f.runtime.sign = |_, _, _| Err("SIGNING");
    assert_eq!(f.run(Install), Err("SIGNING"));
    assert!(!f.calls().contains("/installer"));
    let mut f = Fixture::installed();
    f.runtime.sign = |_, _, _| Err("SIGNING");
    assert_eq!(f.run(Open), Err("SIGNING"));
    assert!(!f.calls().contains("LINE.exe"));
    assert_eq!(f.run(Check), Ok(true));
}

#[test]
fn install_requires_verification_and_a_resulting_client() {
    let mut f = Fixture::new();
    let fetch = f.runtime.fetch;
    f.runtime.fetch = |_, _| Err("SIGNATURE");
    assert_eq!(f.run(Install), Err("SIGNATURE"));
    assert!(!f.prefix.exists());
    f.runtime.fetch = fetch;
    f.runtime.check_hash = |_| Err("HASH");
    assert_eq!(f.run(Install), Err("HASH"));
    assert!(!f.calls().contains("/installer"));
    f.runtime.check_hash = |_| Ok(());
    f.mark("empty");
    assert_eq!(f.run(Install), Err("INCOMPLETE"));
    assert_eq!(f.run(Check), Ok(false));
    assert_eq!(f.run(Uninstall), Err("INCOMPLETE"));
    assert_eq!(f.run(ClearUnusedProfile), Ok(false));
    assert!(!f.prefix.exists());
}

#[test]
fn cleanup_rechecks_that_no_client_was_installed_after_confirmation() {
    let f = Fixture::installed();
    assert_eq!(f.run(ClearUnusedProfile), Err("PROFILE"));
    assert!(f.client.exists());
}

#[test]
fn removal_retains_external_files_and_uninstall_keeps_settings() {
    for mode in [Uninstall, Purge] {
        let mut f = Fixture::installed();
        let bin = f.client.parent().unwrap().parent().unwrap();
        let settings = bin.parent().unwrap().join("Data/settings");
        fs::create_dir(settings.parent().unwrap()).unwrap();
        fs::write(&settings, "keep").unwrap();
        f.mark("outside");
        symlink(f.root.path(), bin.join("link")).unwrap();
        assert_eq!(f.run(mode), Ok(false));
        assert!(f.root.path().join("outside").exists());
        assert!(!bin.exists());
        assert_eq!(f.run(Check), Ok(false));
        if mode == Purge {
            assert!(!f.prefix.exists());
        } else {
            assert_eq!(fs::read(settings).unwrap(), b"keep");
            f.runtime.fetch = |_, _| Err("DOWNLOAD");
            assert_eq!(f.run(Install), Err("DOWNLOAD"));
        }
    }
}

#[test]
fn lock_or_busy_session_blocks_all_work() {
    let mut f = Fixture::installed();
    f.runtime.fetch = |_, _| panic!("unexpected download");
    f.mark("busy");
    for mode in [
        Check,
        Open,
        Install,
        Repair,
        Uninstall,
        Purge,
        ClearUnusedProfile,
    ] {
        assert_eq!(
            engine::exclusive(f.root.path(), || f.run(mode)),
            Err("BUSY")
        );
        assert_eq!(f.run(mode), Err("WINE_BUSY"));
    }
    assert!(f.client.exists());
    assert!(f.calls().lines().all(|line| line == "wineserver -w"));
}

#[test]
fn linked_prefix_or_client_is_rejected() {
    let f = Fixture::installed();
    let other = f.root.path().join("other");
    fs::rename(&f.prefix, &other).unwrap();
    symlink(&other, &f.prefix).unwrap();
    assert_eq!(f.run(Open), Err("PROFILE"));
    assert!(!f.root.path().join("calls").exists());
    fs::remove_file(&f.prefix).unwrap();
    fs::rename(&other, &f.prefix).unwrap();
    fs::rename(&f.client, &other).unwrap();
    symlink(&other, &f.client).unwrap();
    for mode in [Open, Repair, Purge, ClearUnusedProfile] {
        assert_eq!(f.run(mode), Err("PROFILE"));
    }
    assert!(other.exists());
}

#[test]
fn changed_client_blocks_launch_and_removal_until_repaired() {
    let f = Fixture::installed();
    fs::write(&f.client, "unreviewed").unwrap();
    for mode in [Open, Install, Purge, Uninstall] {
        assert_eq!(f.run(mode), Err("CLIENT"));
    }
    f.mark("empty");
    assert_eq!(f.run(Repair), Err("CLIENT"));
    fs::remove_file(f.root.path().join("empty")).unwrap();
    assert_eq!(f.run(Repair), Ok(true));
    fs::remove_file(&f.client).unwrap();
    assert_eq!(f.run(Repair), Ok(true));
    assert!(!f.calls().contains("LINE.exe"));
}

#[test]
fn unknown_or_duplicate_version_never_launches() {
    let f = Fixture::installed();
    let version = f.client.parent().unwrap();
    fs::rename(version, version.with_file_name("unknown")).unwrap();
    assert_eq!(f.run(Open), Err("CLIENT"));
    assert_eq!(f.run(Repair), Err("CLIENT"));
    assert_eq!(f.run(Open), Err("CLIENT"));
    assert!(f.calls().contains("/installer"));
    assert!(!f.calls().contains("LINE.exe"));
}

#[test]
fn force_confirms_idle_even_if_kill_failed() {
    for (failed, busy) in [(true, false), (false, true), (true, true)] {
        let f = Fixture::installed();
        if failed {
            f.mark("kill-fails");
        }
        if busy {
            f.mark("busy");
        }
        assert_eq!(f.run(Force), if busy { Err("WINE_BUSY") } else { Ok(true) });
        assert_eq!(f.calls(), "wineserver -k\nwineserver -w\n");
        assert!(f.client.exists());
    }
}

fn wait_for(timeout: Duration, check: impl Fn() -> bool) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if check() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}

#[test]
fn background_line_keeps_the_session_until_stopped() {
    let f = Fixture::installed();
    let proc = f.root.path().join("proc");
    fs::create_dir_all(proc.join("1")).unwrap();
    fs::create_dir_all(proc.join("249")).unwrap();
    fs::write(proc.join("1/comm"), "bwrap\n").unwrap();
    fs::write(proc.join("249/comm"), "LINE.exe\n").unwrap();
    f.mark("background");
    let session = wine::Session {
        prefix: &f.prefix,
        runtime: &f.runtime,
        stop: &f.stop,
    };
    thread::scope(|scope| {
        let waiter = scope.spawn(|| session.wait_for_client(&proc));
        thread::sleep(wine::STOP_TIMEOUT + Duration::from_millis(500));
        let alive = !waiter.is_finished();
        fs::remove_file(f.root.path().join("background")).unwrap();
        assert!(alive);
        assert_eq!(waiter.join().unwrap(), Ok(()));
    });
    assert_eq!(f.calls(), "wineserver -w\n");
}

#[test]
fn failed_graceful_stop_leaves_application_alive() {
    let f = Fixture::installed();
    f.mark("wait");
    thread::scope(|scope| {
        scope.spawn(|| {
            let started = wait_for(Duration::from_secs(3), || {
                f.root.path().join("running").exists()
            });
            f.stop.store(true, Ordering::Relaxed);
            assert!(started);
        });
        assert_eq!(f.run(Open), Err("WINE_BUSY"));
    });
    assert!(f.calls().ends_with("wineboot -e\n"));
    assert!(wait_for(Duration::from_secs(3), || f
        .root
        .path()
        .join("exited")
        .exists()));
}

fn session_prefix() -> PathBuf {
    let root = PathBuf::from(env::var_os("XDG_DATA_HOME").unwrap());
    assert!(
        root.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("session-test-")
    );
    let prefix = root.join("standard-wine");
    assert_eq!(prefix, PathBuf::from(env::var_os("WINEPREFIX").unwrap()));
    prefix
}

#[test]
#[cfg(feature = "desktop")]
#[ignore = "requires a disposable Flatpak profile and XDG test folders"]
fn shared_folders() {
    let prefix = session_prefix();
    shares::sync(&prefix).unwrap();
    let linux = prefix.join("drive_c/Linux");
    let query = Command::new("wine")
        .args([
            "reg",
            "query",
            r"HKCU\Software\QtProject\OrganizationDefaults\FileDialog",
            "/v",
            "shortcuts",
        ])
        .output()
        .unwrap();
    assert!(query.status.success());
    let shortcuts = String::from_utf8(query.stdout).unwrap();
    if env::var_os("EXPECT_DISABLED").is_some() {
        assert!(!shortcuts.contains("file:///C:/Linux"));
        assert!(!linux.join("Downloads").is_symlink());
        assert!(!linux.join("Documents").is_symlink());
        return;
    }
    assert!(shortcuts.contains(r"file:///C:/Linux/Downloads\0file:///C:/Linux\0file:"));
    assert_eq!(
        fs::read_to_string(linux.join("Documents/input")).unwrap(),
        "sample"
    );
    assert!(fs::write(linux.join("Documents/input"), "replaced").is_err());
    let status = Command::new("wine")
        .args([
            "cmd",
            "/c",
            r"type C:\Linux\Documents\input > C:\Linux\Downloads\result",
        ])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(
        fs::read_to_string(linux.join("Downloads/result")).unwrap(),
        "sample"
    );
}

#[test]
#[ignore = "requires the disposable profile from tests/session-flatpak.sh"]
fn windows_file_dialog_setting() {
    let session = wine::Session {
        prefix: &session_prefix(),
        runtime: &WINE,
        stop: &AtomicBool::new(false),
    };
    let output = session
        .app_command(Path::new("cmd.exe"))
        .args(["/c", "echo", "%CD%", "%QT_QPA_PLATFORM%"])
        .stdout(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        r"C:\ windows:dialogs=none"
    );
    session
        .control("wineserver", "-w", wine::STOP_TIMEOUT)
        .unwrap();
}

#[test]
#[ignore = "tests/session-flatpak.sh starts Notepad in another sandbox first"]
fn session_busy() {
    session_prefix();
    assert_eq!(
        perform(Check, |_| (), None, &AtomicBool::new(false)).unwrap_err(),
        "WINE_BUSY"
    );
}

fn notepad_running() -> bool {
    fs::read_dir("/proc").unwrap().flatten().any(|entry| {
        entry.file_name().to_string_lossy().parse::<u32>().is_ok()
            && fs::read_to_string(entry.path().join("comm"))
                .is_ok_and(|comm| comm.trim().eq_ignore_ascii_case("notepad.exe"))
    })
}

#[test]
#[ignore = "requires the disposable profile from tests/session-flatpak.sh"]
fn session_shutdown() {
    let prefix = session_prefix();
    let report = perform(Check, |_| (), None, &AtomicBool::new(false)).unwrap();
    assert!(!report.installed);
    assert!(!report.display.is_empty());
    for cycle in 0..=20 {
        let stop = AtomicBool::new(false);
        let session = wine::Session {
            prefix: &prefix,
            runtime: &WINE,
            stop: &stop,
        };
        let (result, observed) = thread::scope(|scope| {
            let watcher = scope.spawn(|| {
                let observed = wait_for(Duration::from_secs(10), notepad_running);
                if observed && cycle != 0 {
                    thread::sleep(Duration::from_secs(2));
                }
                stop.store(true, Ordering::Relaxed);
                observed
            });
            let result = session.run(Path::new("notepad.exe"), false, &|_| ());
            (result, watcher.join().unwrap())
        });
        match result {
            Err("WINE_BUSY") if cycle == 0 => {
                perform(Force, |_| (), None, &AtomicBool::new(false)).unwrap();
            }
            Err("stopped") | Ok(()) => (),
            Err(error) => {
                let _ = session.control("wineserver", "-k", Duration::from_secs(5));
                panic!("Notepad cycle {cycle}: {error}");
            }
        }
        assert!(observed, "Notepad did not start");
        session
            .control("wineserver", "-w", Duration::from_secs(3))
            .unwrap();
        println!("Closed Notepad, cycle {cycle}");
    }
}
