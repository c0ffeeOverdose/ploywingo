mod dialogs;
mod state;
#[cfg(test)]
mod tests;
mod tray;
mod view;

use crate::{
    APP_ID, VERSION,
    launcher::{self, Mode},
};
use adw::prelude::*;
use gtk::glib::{self, ControlFlow, Propagation};
use state::{Action, Next, Outcome, State, blocked, message, session_status};
use std::{
    cell::{Cell, OnceCell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

const NAME: &str = "Ploywingo";
const COMPATIBILITY: &str = "Ploywingo signs DLLs in this Wine profile with a local certificate that uses Microsoft’s name but was not issued by Microsoft. The private key stays in the profile. LINE may reject these files.";

enum Event {
    Progress(&'static str),
    Finished(Outcome),
}
type Launch = dyn Fn(Mode, Option<PathBuf>, Arc<AtomicBool>) -> mpsc::Receiver<Event>;

fn launch(mode: Mode, source: Option<PathBuf>, stop: Arc<AtomicBool>) -> mpsc::Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .spawn(move || {
            let result = launcher::perform(
                mode,
                |stage| {
                    let _ = tx.send(Event::Progress(stage));
                },
                source.as_deref(),
                &stop,
            );
            let _ = tx.send(Event::Finished(result));
        })
        .ok();
    rx
}

struct Ui {
    win: adw::ApplicationWindow,
    menu: gtk::Popover,
    repair: gtk::Button,
    uninstall: gtk::Button,
    force: gtk::Button,
    status: gtk::Label,
    spinner: gtk::Spinner,
    action: gtk::Button,
    local: gtk::Button,
    hide: gtk::Button,
    stop: gtk::Button,
    state: RefCell<State>,
    stop_dialog: RefCell<Option<adw::AlertDialog>>,
    confirming_force: Cell<bool>,
    launch: Box<Launch>,
    tray: RefCell<Option<tray::Tray>>,
    restoring: Cell<bool>,
    restore: fn() -> bool,
}

pub fn run() -> i32 {
    let app = adw::Application::builder().application_id(APP_ID).build();
    let window = OnceCell::new();
    app.connect_activate(move |app| {
        activate(app, &window, Box::new(launch), crate::engine::show_line)
    });
    app.run_with_args(&["ploywingo"]).into()
}

fn activate(
    app: &adw::Application,
    window: &OnceCell<Rc<Ui>>,
    launch: Box<Launch>,
    restore: fn() -> bool,
) {
    if let Some(ui) = window.get() {
        ui.present_launcher();
        ui.show_line();
        return;
    }
    let ui = window.get_or_init(|| Ui::new(app, launch, restore));
    ui.win.present();
    ui.start(Mode::Check, None);
}

impl Ui {
    fn present_launcher(&self) {
        self.win.unminimize();
        self.win.present();
    }

    fn show_line(self: &Rc<Self>) {
        let s = self.state.borrow();
        if !s.can_show() || self.restoring.replace(true) {
            return;
        }
        let session = s.stop.clone();
        let weak = Rc::downgrade(self);
        let restore = self.restore;
        glib::spawn_future_local(async move {
            let shown = gtk::gio::spawn_blocking(restore).await.unwrap_or(false);
            let Some(ui) = weak.upgrade() else { return };
            ui.restoring.set(false);
            let s = ui.state.borrow();
            if !s.can_show() || !Arc::ptr_eq(&session, &s.stop) {
                return;
            }
            drop(s);
            if shown {
                ui.status.set_label(message("running").unwrap());
            } else {
                ui.status
                    .set_label("Could not show the LINE window. Try again.");
                ui.present_launcher();
            }
        });
    }

    fn sync_tray(self: &Rc<Self>) {
        if !self.state.borrow().can_show() {
            self.tray.take();
        } else if self.tray.borrow().is_none() {
            let weak = Rc::downgrade(self);
            self.tray.replace(tray::Tray::new(move |action| {
                let Some(ui) = weak.upgrade() else { return };
                match action {
                    tray::Action::Show => ui.show_line(),
                    tray::Action::Launcher => ui.present_launcher(),
                    tray::Action::Quit => {
                        ui.present_launcher();
                        ui.request_stop(true);
                    }
                }
            }));
        }
    }

    fn start(self: &Rc<Self>, mode: Mode, source: Option<PathBuf>) {
        if self.state.borrow().mode.is_some() {
            return;
        }
        self.state.borrow_mut().begin(mode);
        self.update();
        let stop = self.state.borrow().stop.clone();
        if matches!(mode, Mode::Force) {
            self.set_timeout();
        }
        let rx = (self.launch)(mode, source, stop);
        let weak = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(40), move || {
            let Some(ui) = weak.upgrade() else {
                return ControlFlow::Break;
            };
            loop {
                match rx.try_recv() {
                    Ok(Event::Progress(stage)) => ui.progress(stage),
                    Ok(Event::Finished(outcome)) => {
                        ui.finished(outcome);
                        return ControlFlow::Break;
                    }
                    Err(mpsc::TryRecvError::Empty) => return ControlFlow::Continue,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        ui.finished(Err("UNKNOWN"));
                        return ControlFlow::Break;
                    }
                }
            }
        });
    }

    fn progress(self: &Rc<Self>, stage: &'static str) {
        if self.state.borrow().stopped() || self.state.borrow().stage == "timeout" {
            return;
        }
        if matches!(stage, "installing" | "running") {
            self.change_stage(if stage == "running" {
                "starting"
            } else {
                stage
            });
            let stop = self.state.borrow().stop.clone();
            let weak = Rc::downgrade(self);
            glib::timeout_add_local(Duration::from_millis(800), move || {
                let Some(ui) = weak.upgrade() else {
                    return ControlFlow::Break;
                };
                let s = ui.state.borrow();
                if !Arc::ptr_eq(&stop, &s.stop)
                    || s.stopped()
                    || s.mode.is_none()
                    || s.stage == "timeout"
                {
                    return ControlFlow::Break;
                }
                let next = session_status(s.stage, Path::new("/proc"));
                drop(s);
                ui.change_stage(next);
                ControlFlow::Continue
            });
        } else {
            self.change_stage(stage);
        }
    }

    fn change_stage(self: &Rc<Self>, stage: &'static str) {
        if self.state.borrow().stage != stage {
            self.dismiss_stop();
            self.state.borrow_mut().set_stage(stage);
            self.update();
        }
    }

    fn finished(self: &Rc<Self>, result: Outcome) {
        self.dismiss_stop();
        let recheck = matches!(result, Err("WINE_BUSY"))
            && !matches!(self.state.borrow().mode, Some(Mode::Check));
        let next = self.state.borrow_mut().finish(result);
        match next {
            Next::Quit => self.quit(),
            Next::Check => self.start(Mode::Check, None),
            Next::Force => self.start(Mode::Force, None),
            Next::Display => {
                self.update();
                if !self.win.is_visible() {
                    self.win.present();
                }
                if recheck {
                    let stop = self.state.borrow().stop.clone();
                    let weak = Rc::downgrade(self);
                    glib::timeout_add_local_once(Duration::from_secs(2), move || {
                        if let Some(ui) = weak.upgrade() {
                            ui.recheck_shutdown(&stop);
                        }
                    });
                }
            }
        }
    }

    fn recheck_shutdown(self: &Rc<Self>, operation: &Arc<AtomicBool>) {
        let s = self.state.borrow();
        if Arc::ptr_eq(operation, &s.stop)
            && s.mode.is_none()
            && !self.confirming_force.get()
            && s.stage == "WINE_BUSY"
        {
            drop(s);
            self.start(Mode::Check, None);
        }
    }

    fn quit(&self) {
        if let Some(app) = self.win.application() {
            app.quit();
        }
    }

    fn close_window(self: &Rc<Self>) -> Propagation {
        let s = self.state.borrow();
        if s.mode.is_none() || s.stage == "timeout" {
            return Propagation::Proceed;
        }
        let mode = s.mode;
        drop(s);
        match mode {
            Some(Mode::Check) => self.begin_stop(true),
            Some(Mode::Install | Mode::Repair | Mode::Open) => self.request_stop(true),
            _ => (),
        }
        Propagation::Stop
    }

    fn begin_stop(self: &Rc<Self>, close: bool) {
        let mut s = self.state.borrow_mut();
        if s.mode.is_none() || s.stop.swap(true, Ordering::SeqCst) {
            return;
        }
        s.close_after_stop = close;
        drop(s);
        self.change_stage("stopping");
        self.set_timeout();
    }

    fn set_timeout(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        let stop = self.state.borrow().stop.clone();
        glib::timeout_add_local_once(Duration::from_secs(30), move || {
            if let Some(ui) = weak.upgrade() {
                ui.stop_timeout(&stop);
            }
        });
    }

    fn stop_timeout(self: &Rc<Self>, operation: &Arc<AtomicBool>) {
        let s = self.state.borrow();
        if s.mode.is_some() && Arc::ptr_eq(operation, &s.stop) {
            drop(s);
            self.change_stage("timeout");
            self.win.present();
        }
    }
}
