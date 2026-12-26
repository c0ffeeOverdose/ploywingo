use super::*;
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::tempdir;

fn skip_sign(_: &Path, _: &dyn Fn(&'static str), _: &AtomicBool) -> Outcome<()> {
    Ok(())
}

fn mark_sign(prefix: &Path, _: &dyn Fn(&'static str), _: &AtomicBool) -> Outcome<()> {
    fs::create_dir_all(prefix).map_err(|_| "SIGNING")?;
    fs::write(prefix.join("signed"), b"signed").map_err(|_| "SIGNING")
}

fn fail_sign(_: &Path, _: &dyn Fn(&'static str), _: &AtomicBool) -> Outcome<()> {
    Err("SIGNING")
}

const SIGNED: &str = "Subject: CN=LY Corporation,O=LY Corporation,\nMessage digest algorithm  : SHA256\nTimestamp Server Signature verification: ok\nTimestamp Server Signature CRL verification: ok\nSignature CRL verification: ok\nSignature verification: ok\n";

fn fixture() -> (Vec<u8>, String) {
    let data = vec![b'x'; SIZE as usize];
    let digest = format!("{:x}", Sha256::digest(&data));
    (data, digest)
}

fn prefix(cmd: &Command) -> PathBuf {
    let env = cmd.get_envs().collect::<std::collections::HashMap<_, _>>();
    PathBuf::from(env[std::ffi::OsStr::new("WINEPREFIX")].unwrap())
}

#[test]
fn isolated_environment_and_regular_stdin() {
    if let Some(target) = env::var_os("LINE_TEST_STDIN_COPY") {
        assert_eq!(check_local(), Err("SANDBOX"));
        copy_selected(Path::new("-"), Path::new(&target)).unwrap();
        let mut check = |cmd: &mut Command, _, _| {
            assert_eq!(prefix(cmd), Path::new("/private/prefix"));
            assert!(
                cmd.get_envs()
                    .any(|(name, value)| name == "WAYLAND_DISPLAY" && value.is_none())
            );
            Ok("LINE Seed Sans TH\nWOW64_READY\r\n".into())
        };
        let mut engine = Engine::new(&mut check);
        engine.sign = skip_sign;
        engine.probe_wine(Path::new("/private"), None).unwrap();
        assert_eq!(env::var("WINEPREFIX").unwrap(), "/do-not-use");
        return;
    }
    let dir = tempdir().unwrap();
    let file = dir.path().join("input");
    let target = dir.path().join("copy");
    let data = vec![b'a'; SIZE as usize];
    fs::write(&file, &data).unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .arg("isolated_environment_and_regular_stdin")
        .env_remove("FLATPAK_ID")
        .env("DISPLAY", ":84")
        .env("WAYLAND_DISPLAY", "wayland-1")
        .env("WINEPREFIX", "/do-not-use")
        .env("LINE_TEST_STDIN_COPY", &target)
        .stdin(File::open(file).unwrap())
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert_eq!(fs::read(target).unwrap(), data);
}

#[test]
fn directory_lock_is_exclusive_released_and_no_follow() {
    let dir = tempdir().unwrap();
    let attempt = || exclusive(dir.path(), || Ok(()));
    assert_eq!(exclusive(dir.path(), attempt), Err("BUSY"));
    assert_eq!(attempt(), Ok(()));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    let link = dir.path().join("link");
    symlink(dir.path(), &link).unwrap();
    assert_eq!(exclusive(&link, || Ok(())), Err("IO"));
}

#[test]
fn timeout_hides_private_output_and_both_streams_are_checked() {
    assert_eq!(
        run(
            Command::new("sh").args(["-c", "echo private; exec sleep 10"]),
            "DOWNLOAD",
            Some(0)
        ),
        Err("DOWNLOAD")
    );
    assert_eq!(
        run(
            Command::new("sh").args(["-c", "printf a; printf b >&2"]),
            "SIGNATURE",
            Some(2)
        )
        .unwrap(),
        "ab"
    );
}

#[test]
fn changed_downloads_never_reach_signature_or_wine() {
    for len in [0, SIZE, SIZE + 1] {
        let dir = tempdir().unwrap();
        let mut download = |cmd: &mut Command, issue, timeout| {
            assert_eq!(cmd.get_program(), "/usr/bin/curl");
            assert_eq!((issue, timeout), ("DOWNLOAD", Some(40)));
            fs::write(dir.path().join("LineInst.exe"), vec![0; len as usize]).unwrap();
            Ok(String::new())
        };
        assert_eq!(
            Engine::new(&mut download).fetch(dir.path(), None),
            Err("CHANGED")
        );
    }
}

#[test]
fn local_input_never_falls_back_to_a_download() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("input");
    let link = dir.path().join("link");
    symlink(&file, &link).unwrap();
    let fifo = dir.path().join("pipe");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let mut reject = |_: &mut Command, _, _| panic!("unexpected command");
    let mut engine = Engine::new(&mut reject);
    for path in [&file, &fifo, dir.path()] {
        assert_eq!(engine.fetch(dir.path(), Some(path)), Err("SOURCE"));
    }
    for len in [0, SIZE + 1, SIZE] {
        fs::write(&file, vec![0; len as usize]).unwrap();
        assert_eq!(engine.fetch(dir.path(), Some(&file)), Err("CHANGED"));
    }
    assert_eq!(engine.fetch(dir.path(), Some(&link)), Err("SOURCE"));
}

#[test]
fn verifies_private_copy_and_requires_each_signature_check() {
    let (data, digest) = fixture();
    let dir = tempdir().unwrap();
    let source = dir.path().join("ไฟล์ ติดตั้ง.exe");
    for missing in SIGNED.lines() {
        fs::write(&source, &data).unwrap();
        let mut verify = |cmd: &mut Command, _, _| {
            assert_eq!(cmd.get_program(), "/app/bin/osslsigncode");
            let copy = Path::new(cmd.get_args().last().unwrap());
            assert_ne!(copy, source);
            fs::write(&source, b"changed").unwrap();
            assert_eq!(fs::read(copy).unwrap(), data);
            Ok(SIGNED
                .lines()
                .filter(|&line| line != missing)
                .collect::<Vec<_>>()
                .join("\n"))
        };
        let mut engine = Engine {
            run: &mut verify,
            digest: &digest,
            sign: skip_sign,
        };
        assert_eq!(
            engine.probe("test-installer", Some(&source), json!({})),
            Err("SIGNATURE")
        );
    }
}

#[test]
fn verify_only_does_not_launch_wine_and_discards_copy() {
    let (data, digest) = fixture();
    let mut target = PathBuf::new();
    let mut verify = |cmd: &mut Command, issue, _| match issue {
        "DOWNLOAD" => {
            target = cmd
                .get_args()
                .skip_while(|arg| *arg != "--output")
                .nth(1)
                .unwrap()
                .into();
            fs::write(&target, &data).unwrap();
            Ok(String::new())
        }
        "SIGNATURE" => Ok(SIGNED.into()),
        _ => panic!("unexpected command"),
    };
    let report = Engine {
        run: &mut verify,
        digest: &digest,
        sign: skip_sign,
    }
    .probe("verify", None, json!({"supported":false}))
    .unwrap();
    assert_eq!(
        report,
        json!({"supported":false,"installer_source":"download","authenticode":"ok"})
    );
    assert!(!target.parent().unwrap().exists());
}

#[test]
fn installer_report_is_private_and_preserves_verification_on_failure() {
    let (data, digest) = fixture();
    let dir = tempdir().unwrap();
    let source = dir.path().join("private.exe");
    fs::write(&source, data).unwrap();
    for outcome in ["INSTALLER", "WOW64", "CHANGED", "ok"] {
        let mut waited = false;
        let mut invoke = |cmd: &mut Command, issue, timeout| match issue {
            "SIGNATURE" => Ok(SIGNED.into()),
            "PREFIX" => Ok(String::new()),
            "FONTS" => Ok("LINE Seed Sans TH".into()),
            "WOW64" => {
                if outcome == "CHANGED" {
                    fs::write(
                        prefix(cmd).parent().unwrap().join("LineInst.exe"),
                        b"changed",
                    )
                    .unwrap();
                }
                Ok(if outcome == "WOW64" {
                    "echo WOW64_READY"
                } else {
                    "WOW64_READY\r\n"
                }
                .into())
            }
            "INSTALLER" => {
                assert_eq!(timeout, None);
                assert_ne!(Path::new(cmd.get_args().next().unwrap()), source);
                assert!(prefix(cmd).join("signed").is_file());
                if outcome == "ok" {
                    Ok(String::new())
                } else {
                    Err("INSTALLER")
                }
            }
            "WINE_BUSY" => {
                assert_eq!(cmd.get_program(), "/app/bin/wineserver");
                waited = true;
                Ok(String::new())
            }
            _ => panic!("unexpected command"),
        };
        let report = Engine {
            run: &mut invoke,
            digest: &digest,
            sign: mark_sign,
        }
        .probe("test-installer", Some(&source), json!({"supported":false}))
        .unwrap();
        assert!(waited);
        assert_eq!(report["installer_source"], "local");
        assert_eq!(report["authenticode"], "ok");
        assert_eq!(report["supported"], false);
        assert!(!report.to_string().contains("private.exe"));
        if outcome == "ok" {
            assert_eq!(report["installer_test"], "ended");
            assert_eq!(report["wine_prefix"], "ok");
            assert_eq!(report["signatures"], "ok");
        } else {
            assert_eq!(report["error"], outcome);
        }
    }
}

#[test]
fn signing_failure_stops_before_the_installer() {
    let (data, digest) = fixture();
    let dir = tempdir().unwrap();
    let source = dir.path().join("private.exe");
    fs::write(&source, data).unwrap();
    let mut run = |_cmd: &mut Command, issue: &'static str, _timeout| match issue {
        "SIGNATURE" => Ok(SIGNED.into()),
        "PREFIX" => Ok(String::new()),
        "FONTS" => Ok("LINE Seed Sans TH".into()),
        "WOW64" => Ok("WOW64_READY\r\n".into()),
        "WINE_BUSY" => Ok(String::new()),
        _ => panic!("unexpected command {issue}"),
    };
    let report = Engine {
        run: &mut run,
        digest: &digest,
        sign: fail_sign,
    }
    .probe("test-installer", Some(&source), json!({"supported":false}))
    .unwrap();
    assert_eq!(report["error"], "SIGNING");
    assert_eq!(report["authenticode"], "ok");
    assert!(report.get("wine_prefix").is_none());
    assert!(report.get("installer_test").is_none());
}

#[test]
fn cleanup_waits_for_wine_and_only_removes_marked_probes() {
    let parent = tempdir().unwrap();
    let pending = parent.path().join("ploywingo-probe-old");
    let unrelated = parent.path().join("ploywingo-probe-other");
    fs::create_dir_all(pending.join("prefix")).unwrap();
    fs::create_dir_all(unrelated.join("prefix")).unwrap();
    fs::write(pending.join(".pending-cleanup"), "").unwrap();
    assert_eq!(
        cleanup_probes(parent.path(), &mut |_, _, _| Err("WINE_BUSY")),
        Err("WINE_BUSY")
    );
    assert!(pending.exists());
    cleanup_probes(parent.path(), &mut |cmd, _, _| {
        assert_eq!(prefix(cmd), pending.join("prefix"));
        assert_eq!(cmd.get_args().next().unwrap(), "-w");
        Ok(String::new())
    })
    .unwrap();
    assert!(!pending.exists());
    assert!(unrelated.exists());
}

#[test]
fn only_busy_wine_retains_the_probe_after_retry() {
    for busy in [true, false] {
        let mut folder = PathBuf::new();
        let mut shutdown = Vec::new();
        let mut invoke = |cmd: &mut Command, issue, timeout| {
            if issue == "PREFIX" {
                folder = prefix(cmd).parent().unwrap().to_owned();
                fs::write(folder.join("active"), b"active").unwrap();
                return Err("PREFIX");
            }
            shutdown.push((cmd.get_args().next().unwrap().to_owned(), timeout));
            if shutdown.len() == 1 || busy && shutdown.len() == 3 {
                Err("WINE_BUSY")
            } else {
                Ok(String::new())
            }
        };
        let result = Engine::new(&mut invoke).probe("test-wine", None, json!({}));
        assert_eq!(
            shutdown,
            [
                ("-w".into(), Some(120)),
                ("-e".into(), Some(8)),
                ("-w".into(), Some(8))
            ]
        );
        if busy {
            assert_eq!(result, Err("WINE_BUSY"));
            assert!(folder.join("active").is_file());
            fs::remove_dir_all(folder).unwrap();
        } else {
            assert_eq!(result.unwrap()["error"], "PREFIX");
            assert!(!folder.exists());
        }
    }
}
