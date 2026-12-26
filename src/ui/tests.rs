use super::*;
use std::{fs, time::Instant};

fn installed(value: bool) -> Outcome {
    Ok(launcher::Report {
        installed: value,
        has_profile: value,
        display: "XWayland",
    })
}

#[test]
fn installation_failure_offers_cleanup_only_after_profile_creation() {
    for error in ["PREFIX", "FONTS", "INSTALLER"] {
        let mut state = State::default();
        state.begin(Mode::Install);
        state.set_stage("preparing");
        assert!(!state.can_remove());
        state.finish(Err(error));
        assert!(state.can_remove());
    }
    let mut state = State::default();
    state.begin(Mode::Install);
    state.finish(Err("DOWNLOAD"));
    assert!(!state.can_remove());
}

#[test]
fn unknown_status_does_not_leak_details_or_offer_install() {
    let mut s = State::default();
    for _ in 0..10 {
        s.begin(Mode::Check);
        s.finish(Err("/private/data"));
    }
    assert_eq!(s.action(), Action::Check);
    assert_eq!(s.stage, "UNKNOWN");
    assert_eq!(s.history.len(), 12);
    assert!(!s.history.contains(&"/private/data"));
    s.set_stage("UNKNOWN");
    assert_eq!(s.history[0], "checking");
}

#[test]
fn stopped_operation_rechecks_unless_close_succeeded_or_shutdown_is_blocked() {
    let mut s = State::default();
    for error in ["stopped", "LAUNCH", "INSTALLER"] {
        s.begin(Mode::Open);
        s.stop.store(true, Ordering::SeqCst);
        assert!(matches!(s.finish(Err(error)), Next::Check));
    }
    for error in ["WINE_BUSY", "PROFILE", "IO", "BUSY", "REMOVE", "UNKNOWN"] {
        s.begin(Mode::Install);
        s.close_after_stop = true;
        s.stop.store(true, Ordering::SeqCst);
        assert!(matches!(s.finish(Err(error)), Next::Display));
        assert_eq!(s.action(), Action::Check);
    }
    for outcome in [Err("stopped"), installed(true)] {
        s.begin(Mode::Open);
        s.close_after_stop = true;
        s.stop.store(true, Ordering::SeqCst);
        assert!(matches!(s.finish(outcome), Next::Quit));
    }
}

#[test]
fn only_flatpak_processes_drive_session_labels() {
    let root = std::env::temp_dir().join(format!("ploywingo-ui-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for pid in [1, 2, 3] {
        fs::create_dir(root.join(pid.to_string())).unwrap();
    }
    fs::write(root.join("1/comm"), "bwrap\n").unwrap();
    fs::write(root.join("2/comm"), "LineInst.exe\n").unwrap();
    assert_eq!(session_status("starting", &root), "starting");
    assert_eq!(session_status("installing", &root), "installing");
    fs::write(root.join("3/comm"), "LINE.exe\n").unwrap();
    assert_eq!(session_status("installing", &root), "running");
    fs::remove_file(root.join("3/comm")).unwrap();
    assert_eq!(session_status("running", &root), "finishing");
    fs::write(root.join("3/comm"), "line.exe\n").unwrap();
    assert_eq!(session_status("finishing", &root), "running");
    fs::write(root.join("1/comm"), "systemd\n").unwrap();
    assert_eq!(session_status("starting", &root), "session");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn diagnostics_show_only_a_valid_flatpak_commit_prefix() {
    let root = std::env::temp_dir().join(format!("ploywingo-info-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let info = root.join(".flatpak-info");
    assert_eq!(dialogs::flatpak_build(&info), "unknown");
    for (hash, expected) in [
        ("abcdef01".repeat(8), "abcdef01abcd"),
        ("A".repeat(64), "unknown"),
        ("a".repeat(63), "unknown"),
    ] {
        fs::write(&info, format!("[Instance]\napp-commit={hash}\n")).unwrap();
        assert_eq!(dialogs::flatpak_build(&info), expected);
    }
    fs::remove_dir_all(root).unwrap();
}

fn until(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(5), "GTK timed out");
        glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn find_dialog(widget: gtk::Widget) -> Option<adw::AlertDialog> {
    if let Some(d) = widget.downcast_ref::<adw::AlertDialog>() {
        return Some(d.clone());
    }
    let mut child = widget.first_child();
    while let Some(w) = child {
        child = w.next_sibling();
        if let Some(d) = find_dialog(w) {
            return Some(d);
        }
    }
    None
}

fn current_dialog() -> Option<adw::AlertDialog> {
    gtk::Window::list_toplevels()
        .into_iter()
        .find_map(find_dialog)
}

fn dialog(heading: &str) -> adw::AlertDialog {
    let dialog = current_dialog().unwrap_or_else(|| panic!("missing {heading}"));
    assert_eq!(dialog.heading().as_deref(), Some(heading));
    dialog
}

fn response(dialog: adw::AlertDialog, id: &str) {
    assert!(dialog.has_response(id));
    dialog.emit_by_name_with_details::<()>("response", glib::Quark::from_str(id), &[&id]);
    dialog.close();
    until(|| current_dialog().is_none());
}

fn destructive(dialog: &adw::AlertDialog, id: &str) {
    assert_eq!(dialog.default_response().as_deref(), Some("cancel"));
    assert_eq!(dialog.close_response(), "cancel");
    assert_eq!(
        dialog.response_appearance(id),
        adw::ResponseAppearance::Destructive
    );
}

#[test]
#[ignore = "requires a graphical display"]
fn gtk_launcher_flow() {
    adw::init().unwrap();
    tray::check_actions();
    let app = adw::Application::builder()
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(gtk::gio::Cancellable::NONE).unwrap();
    let (tx, requests) = mpsc::channel();
    let launch = move |mode, source, stop| {
        let (events, rx) = mpsc::channel();
        tx.send((mode, source, stop, events)).unwrap();
        rx
    };
    let window = OnceCell::new();
    static RESTORES: AtomicBool = AtomicBool::new(false);
    activate(&app, &window, Box::new(launch), || {
        RESTORES.store(true, Ordering::SeqCst);
        true
    });
    let ui = window.get().unwrap();
    let request = || requests.recv_timeout(Duration::from_secs(1)).unwrap();
    let finish = |events: &mpsc::Sender<Event>, outcome| {
        events.send(Event::Finished(outcome)).unwrap();
        until(|| ui.state.borrow().mode.is_none());
    };
    assert_eq!(ui.win.title().as_deref(), Some("Ploywingo"));
    assert!(adw::StyleManager::default().is_dark());
    assert!(!ui.win.is_resizable());
    assert_eq!(ui.win.default_size(), (400, 320));
    let (mode, _, _, check) = request();
    assert!(matches!(mode, Mode::Check));
    finish(&check, installed(false));
    assert_eq!(ui.status.label(), "LINE isn't installed yet.");
    assert_eq!(ui.action.label().as_deref(), Some("Install LINE"));
    assert!(ui.local.get_visible() && !ui.uninstall.get_visible() && !ui.repair.get_visible());
    ui.about();
    let d = dialog(NAME);
    assert!(d.body().contains("Wine 11.23 · XWayland"));
    response(d, "close");
    ui.selected(Some("/test/LineInst.exe".into()));
    let d = dialog("Install LINE?");
    assert!(
        d.body().contains("internet connection") && d.body().contains("not issued by Microsoft")
    );
    response(d, "install");
    let (mode, path, _, events) = request();
    assert!(matches!(mode, Mode::Install));
    assert_eq!(path.as_deref(), Some(Path::new("/test/LineInst.exe")));
    finish(&events, Err("SOURCE"));
    ui.action.emit_clicked();
    response(dialog("Install LINE?"), "cancel");
    assert!(requests.try_recv().is_err());
    ui.action.emit_clicked();
    response(dialog("Install LINE?"), "install");
    let (mode, path, stop, events) = request();
    assert!(matches!(mode, Mode::Install) && path.is_none());
    events.send(Event::Progress("preparing")).unwrap();
    until(|| ui.status.label() == "Setting up Wine…");
    assert!(ui.spinner.is_spinning());
    events.send(Event::Progress("installing")).unwrap();
    until(|| !ui.spinner.is_spinning());
    assert_eq!(ui.stop.label().as_deref(), Some("Stop installation"));
    ui.change_stage("running");
    ui.win.close();
    response(dialog("Close LINE?"), "cancel");
    assert!(!stop.load(Ordering::SeqCst));
    ui.change_stage("finishing");
    assert_eq!(ui.stop.label().as_deref(), Some("Close session"));
    finish(&events, installed(true));
    assert_eq!(ui.action.label().as_deref(), Some("Open LINE"));
    assert!(!ui.local.get_visible() && ui.repair.get_visible() && ui.uninstall.is_sensitive());
    ui.repair.emit_clicked();
    for result in [Err("CLIENT"), Err("INCOMPLETE"), installed(true)] {
        response(dialog("Repair LINE?"), "repair");
        let (mode, _, _, events) = request();
        assert!(matches!(mode, Mode::Repair));
        let failed = result.is_err();
        let incomplete = matches!(result, Err("INCOMPLETE"));
        finish(&events, result);
        if failed {
            assert_eq!(ui.action.label().as_deref(), Some("Repair LINE…"));
            assert!(!ui.force.get_visible());
            assert_eq!(ui.uninstall.is_sensitive(), incomplete);
            if incomplete {
                assert!(ui.uninstall.get_visible());
                ui.uninstall.emit_clicked();
                let d = dialog("Delete Wine profile?");
                destructive(&d, "delete");
                response(d, "cancel");
                assert!(requests.try_recv().is_err());
            }
            ui.action.emit_clicked();
        }
    }
    ui.uninstall.emit_clicked();
    let d = dialog("Uninstall LINE?");
    destructive(&d, "uninstall");
    response(d, "cancel");
    assert!(requests.try_recv().is_err());
    for purge in [true, false] {
        ui.uninstall.emit_clicked();
        let d = dialog("Uninstall LINE?");
        let data = d
            .extra_child()
            .unwrap()
            .downcast::<gtk::CheckButton>()
            .unwrap();
        assert!(!data.is_active());
        data.set_active(purge);
        response(d, "uninstall");
        let (mode, _, stop, events) = request();
        assert!(matches!(
            (purge, mode),
            (true, Mode::Purge) | (false, Mode::Uninstall)
        ));
        assert!(!ui.uninstall.is_sensitive() && !ui.stop.get_visible());
        ui.win.close();
        assert!(ui.win.get_visible() && current_dialog().is_none() && !stop.load(Ordering::SeqCst));
        finish(&events, installed(false));
        assert_eq!(ui.action.label().as_deref(), Some("Install LINE"));
        ui.start(Mode::Check, None);
        finish(&request().3, installed(true));
    }
    ui.start(Mode::Check, None);
    finish(
        &request().3,
        Ok(launcher::Report {
            installed: false,
            has_profile: true,
            display: "XWayland",
        }),
    );
    ui.uninstall.emit_clicked();
    response(dialog("Delete Wine profile?"), "delete");
    let (mode, _, _, events) = request();
    assert_eq!(mode, Mode::ClearUnusedProfile);
    finish(&events, installed(false));
    assert!(!ui.uninstall.get_visible());
    ui.start(Mode::Check, None);
    finish(&request().3, installed(true));
    ui.action.emit_clicked();
    let (mode, _, stop, events) = request();
    assert!(matches!(mode, Mode::Open));
    ui.change_stage("running");
    assert!(ui.hide.get_visible() && ui.stop.get_visible() && !ui.spinner.get_visible());
    assert_eq!(ui.action.label().as_deref(), Some("Show LINE"));
    ui.action.emit_clicked();
    until(|| !ui.restoring.get());
    assert!(RESTORES.swap(false, Ordering::SeqCst));
    ui.hide.emit_clicked();
    assert!(!ui.win.get_visible());
    activate(
        &app,
        &window,
        Box::new(|_, _, _| panic!("duplicate window")),
        || panic!("duplicate session"),
    );
    until(|| !ui.restoring.get());
    assert!(RESTORES.load(Ordering::SeqCst));
    assert!(ui.win.get_visible() && requests.try_recv().is_err());
    assert!(ui.force.get_visible());
    ui.force.emit_clicked();
    response(dialog("Force quit LINE?"), "cancel");
    assert!(!stop.load(Ordering::SeqCst));
    ui.force.emit_clicked();
    response(dialog("Force quit LINE?"), "force");
    assert!(stop.load(Ordering::SeqCst));
    assert!(requests.try_recv().is_err());
    events.send(Event::Finished(Err("WINE_BUSY"))).unwrap();
    until(|| ui.state.borrow().mode == Some(Mode::Force));
    let (mode, _, _, force) = request();
    assert_eq!(mode, Mode::Force);
    finish(&force, installed(true));
    ui.action.emit_clicked();
    let (mode, _, stop, events) = request();
    assert_eq!(mode, Mode::Open);
    ui.change_stage("running");
    ui.stop.emit_clicked();
    response(dialog("Close LINE?"), "stop");
    assert!(stop.load(Ordering::SeqCst) && ui.spinner.is_spinning());
    ui.progress("running");
    assert_eq!(ui.status.label(), "Closing…");
    ui.stop_timeout(&stop);
    assert_eq!(ui.action.label().as_deref(), Some("Quit launcher"));
    assert!(!ui.spinner.is_spinning() && !ui.force.get_visible());
    events.send(Event::Finished(Err("LAUNCH"))).unwrap();
    until(|| !ui.action.get_visible());
    let (mode, _, _, check) = request();
    assert!(matches!(mode, Mode::Check));
    ui.stop_timeout(&stop);
    assert!(!ui.action.get_visible());
    finish(&check, installed(true));
    ui.action.emit_clicked();
    let (_, _, stop, events) = request();
    ui.win.close();
    response(dialog("Close LINE?"), "stop");
    finish(&events, Err("WINE_BUSY"));
    assert_eq!(ui.action.label().as_deref(), Some("Check again"));
    assert!(ui.force.get_visible());
    ui.force.emit_clicked();
    let d = dialog("Force quit LINE?");
    destructive(&d, "force");
    ui.recheck_shutdown(&stop);
    assert!(requests.try_recv().is_err());
    response(d, "cancel");
    ui.diagnostics();
    let d = dialog("Diagnostics");
    let text = d
        .extra_child()
        .unwrap()
        .downcast::<gtk::Label>()
        .unwrap()
        .label();
    assert!(text.contains("Flatpak build:") && text.contains("stopping → WINE_BUSY"));
    response(d, "close");
    ui.recheck_shutdown(&stop);
    let (mode, _, _, check) = request();
    assert!(matches!(mode, Mode::Check));
    finish(&check, Err("WINE_BUSY"));
    ui.force.emit_clicked();
    response(dialog("Force quit LINE?"), "force");
    let (mode, _, _, force) = request();
    assert!(matches!(mode, Mode::Force));
    drop(force);
    until(|| ui.action.get_visible());
    assert_eq!(ui.status.label(), "Could not determine the current status.");
    assert!(!ui.force.get_visible() && !ui.spinner.is_spinning());
    ui.win.close();
}
