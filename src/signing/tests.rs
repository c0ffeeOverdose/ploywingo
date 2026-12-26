use super::*;
use std::{cell::RefCell, os::unix::fs::PermissionsExt, process::Command, rc::Rc};
use tempfile::TempDir;

fn pe() -> Vec<u8> {
    let mut data = vec![0u8; 0x60];
    data[..2].copy_from_slice(b"MZ");
    data[0x3c..0x40].copy_from_slice(&0x40u32.to_le_bytes());
    data[0x40..0x44].copy_from_slice(b"PE\0\0");
    data
}

fn make_prefix() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let prefix = dir.path().join("prefix");
    for arch in ["system32", "syswow64"] {
        let dlls = prefix.join("drive_c/windows").join(arch);
        fs::create_dir_all(&dlls).unwrap();
        for name in CRITICAL {
            fs::write(dlls.join(name), pe()).unwrap();
        }
        fs::write(dlls.join("legacy.dll"), b"MZ").unwrap();
        fs::write(dlls.join("notes.txt"), b"text").unwrap();
    }
    (dir, prefix)
}

fn arg(command: &Command, flag: &str) -> PathBuf {
    let mut args = command.get_args();
    while let Some(item) = args.next() {
        if item == flag {
            return PathBuf::from(args.next().unwrap());
        }
    }
    panic!("missing {flag}");
}

fn fake_runner<'a>(
    signs: &'a Rc<RefCell<usize>>,
    reqs: &'a Rc<RefCell<usize>>,
) -> impl FnMut(&mut Command, &'static str, Option<u64>) -> Outcome<String> + 'a {
    move |command, _, _| match command.get_program().to_str() {
        Some("/usr/bin/openssl") => {
            *reqs.borrow_mut() += 1;
            let args: Vec<_> = command.get_args().collect();
            assert!(args.contains(&std::ffi::OsStr::new("req")));
            assert!(args.contains(&std::ffi::OsStr::new("-subj")));
            fs::write(arg(command, "-keyout"), b"key").unwrap();
            fs::write(arg(command, "-out"), b"cert").unwrap();
            Ok(String::new())
        }
        Some("/app/bin/osslsigncode") => {
            let first = command.get_args().next().unwrap();
            if first == "sign" {
                assert!(arg(command, "-certs").is_file());
                assert!(arg(command, "-key").is_file());
                let mut signed = fs::read(arg(command, "-in")).unwrap();
                signed.extend_from_slice(b"SIGNED\n");
                fs::write(arg(command, "-out"), signed).unwrap();
                *signs.borrow_mut() += 1;
                Ok(String::new())
            } else if first == "verify" {
                let data = fs::read(arg(command, "-in")).unwrap();
                if data.ends_with(b"SIGNED\n") {
                    Ok("Subject: CN=Microsoft Windows\nSignature verification: ok\n".into())
                } else {
                    Err("SIGNING")
                }
            } else {
                panic!("unexpected osslsigncode command")
            }
        }
        _ => panic!("unexpected command"),
    }
}

#[test]
fn prepares_and_skips_signed_prefixes() {
    let (_dir, prefix) = make_prefix();
    let signs = Rc::new(RefCell::new(0));
    let reqs = Rc::new(RefCell::new(0));
    let mut run = fake_runner(&signs, &reqs);
    let stops = AtomicBool::new(false);
    let stages = RefCell::new(Vec::new());
    let progress = |stage| stages.borrow_mut().push(stage);

    prepare_with_runner(&prefix, &mut run, &progress, &stops).unwrap();
    assert_eq!(*signs.borrow(), CRITICAL.len() * 2);
    assert_eq!(*reqs.borrow(), 1);
    assert_eq!(&*stages.borrow(), &["signing"]);
    assert!(
        fs::read(prefix.join("drive_c/windows/system32/gdiplus.dll"))
            .unwrap()
            .ends_with(b"SIGNED\n")
    );
    assert_eq!(
        fs::read(prefix.join("drive_c/windows/syswow64/legacy.dll")).unwrap(),
        b"MZ"
    );
    assert_eq!(
        fs::read(prefix.join("drive_c/windows/syswow64/notes.txt")).unwrap(),
        b"text"
    );
    let signing_dir = prefix.join(DIR);
    assert_eq!(
        fs::metadata(&signing_dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    let key = signing_dir.join("key.pem");
    assert_eq!(
        fs::metadata(&key).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::read(signing_dir.join(MARKER)).unwrap(),
        PROFILE.as_bytes()
    );

    stages.borrow_mut().clear();
    prepare_with_runner(&prefix, &mut run, &progress, &stops).unwrap();
    assert_eq!(*signs.borrow(), CRITICAL.len() * 2);
    assert_eq!(*reqs.borrow(), 1);
    assert!(stages.borrow().is_empty());

    let gdiplus = prefix.join("drive_c/windows/system32/gdiplus.dll");
    fs::write(&gdiplus, pe()).unwrap();
    prepare_with_runner(&prefix, &mut run, &progress, &stops).unwrap();
    assert_eq!(*signs.borrow(), CRITICAL.len() * 4);
    assert_eq!(stages.borrow().last(), Some(&"signing"));
    assert!(fs::read(gdiplus).unwrap().ends_with(b"SIGNED\n"));
}

#[test]
fn missing_critical_dll_fails_without_completing() {
    let (_dir, prefix) = make_prefix();
    fs::remove_file(prefix.join("drive_c/windows/syswow64/gdiplus.dll")).unwrap();
    let signs = Rc::new(RefCell::new(0));
    let reqs = Rc::new(RefCell::new(0));
    let mut run = fake_runner(&signs, &reqs);
    let result = prepare_with_runner(&prefix, &mut run, &|_| (), &AtomicBool::new(false));
    assert_eq!(result, Err("SIGNING"));
    assert!(!prefix.join(DIR).join(MARKER).exists());
}

#[test]
fn stop_prevents_certificate_and_signing() {
    let (_dir, prefix) = make_prefix();
    let signs = Rc::new(RefCell::new(0));
    let reqs = Rc::new(RefCell::new(0));
    let mut run = fake_runner(&signs, &reqs);
    let stopped = AtomicBool::new(true);
    assert_eq!(
        prepare_with_runner(&prefix, &mut run, &|_| (), &stopped),
        Err("stopped")
    );
    assert_eq!(*signs.borrow(), 0);
    assert_eq!(*reqs.borrow(), 0);
    assert!(!prefix.join(DIR).join("cert.pem").exists());
    assert!(!prefix.join(DIR).join(MARKER).exists());
}
