use super::*;

pub(super) fn flatpak_build(path: &Path) -> String {
    let info = glib::KeyFile::new();
    info.load_from_file(path, glib::KeyFileFlags::NONE)
        .and_then(|_| info.string("Instance", "app-commit"))
        .ok()
        .filter(|hash| {
            hash.len() == 64
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_digit() || matches!(c, b'a'..=b'f'))
        })
        .map_or_else(|| "unknown".into(), |hash| hash[..12].into())
}

fn confirmation(heading: &str, body: &str, id: &str, label: &str) -> adw::AlertDialog {
    let dialog = adw::AlertDialog::new(Some(heading), Some(body));
    dialog.add_response("cancel", "Cancel");
    dialog.add_response(id, label);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    dialog
}

impl Ui {
    pub(super) fn diagnostics(&self) {
        self.menu.popdown();
        let dialog = adw::AlertDialog::new(Some("Diagnostics"), None);
        let build = flatpak_build(Path::new("/.flatpak-info"));
        let history = self
            .state
            .borrow_mut()
            .history
            .make_contiguous()
            .join(" → ");
        let text = format!(
            "Flatpak build: {build}\nWine: 11.23\nExpected LINE: {VERSION}\nRecent stages: {history}"
        );
        dialog.set_extra_child(Some(
            &gtk::Label::builder()
                .label(text)
                .wrap(true)
                .selectable(true)
                .build(),
        ));
        dialog.add_response("close", "Close");
        dialog.present(Some(&self.win));
    }

    pub(super) fn about(&self) {
        self.menu.popdown();
        let display = self.state.borrow().display;
        let body = format!(
            "Unofficial launcher for LINE.\nNot affiliated with LY Corporation.\nWine 11.23 · {display}\n{COMPATIBILITY}"
        );
        let dialog = adw::AlertDialog::new(Some(NAME), Some(&body));
        dialog.add_response("close", "Close");
        dialog.present(Some(&self.win));
    }

    pub(super) fn choose_file(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder()
            .title("Choose LINE installer")
            .build();
        let weak = Rc::downgrade(self);
        dialog.open(
            Some(&self.win),
            gtk::gio::Cancellable::NONE,
            move |result| {
                let Some(ui) = weak.upgrade() else { return };
                if matches!(&result, Err(error) if error.matches(gtk::DialogError::Dismissed)) {
                    return;
                }
                ui.selected(result.ok().and_then(|file| file.path()));
            },
        );
    }

    pub(super) fn selected(self: &Rc<Self>, source: Option<PathBuf>) {
        if self.state.borrow().mode.is_some() {
            return;
        }
        if source.is_none() {
            self.finished(Err("SOURCE"));
        } else {
            self.confirm(Mode::Install, source);
        }
    }

    pub(super) fn confirm(self: &Rc<Self>, mode: Mode, source: Option<PathBuf>) {
        self.menu.popdown();
        let (id, label) = if matches!(mode, Mode::Repair) {
            ("repair", "Repair")
        } else {
            ("install", "Install")
        };
        let detail = if source.is_some() {
            "Checking this file requires an internet connection."
        } else {
            "The launcher will download the installer from LINE and check its signature."
        };
        let dialog = confirmation(
            &format!("{label} LINE?"),
            &format!("{detail} {COMPATIBILITY}"),
            id,
            label,
        );
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some(id), move |_, _| {
            if let Some(ui) = weak.upgrade() {
                ui.start(mode, source.clone())
            }
        });
        dialog.present(Some(&self.win));
    }

    pub(super) fn confirm_removal(self: &Rc<Self>) {
        self.menu.popdown();
        let s = self.state.borrow();
        if !s.can_remove() {
            return;
        }
        if !s.installed {
            let dialog = confirmation(
                "Delete Wine profile?",
                "This permanently deletes the entire Ploywingo Wine profile, including saved LINE data, the local certificate and its private key. This cannot be undone.",
                "delete",
                "Delete profile",
            );
            dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
            let weak = Rc::downgrade(self);
            dialog.connect_response(Some("delete"), move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.start(Mode::ClearUnusedProfile, None);
                }
            });
            dialog.present(Some(&self.win));
            return;
        }
        let dialog = confirmation(
            "Uninstall LINE?",
            "Your data stays on this computer. Select the box below to delete the entire Wine profile.",
            "uninstall",
            "Uninstall",
        );
        dialog.set_response_appearance("uninstall", adw::ResponseAppearance::Destructive);
        let data = gtk::CheckButton::with_label("Also remove app data");
        dialog.set_extra_child(Some(&data));
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("uninstall"), move |_, _| {
            if let Some(ui) = weak.upgrade() {
                ui.start(
                    if data.is_active() {
                        Mode::Purge
                    } else {
                        Mode::Uninstall
                    },
                    None,
                )
            }
        });
        dialog.present(Some(&self.win));
    }

    pub(super) fn confirm_force(self: &Rc<Self>) {
        let s = self.state.borrow();
        if !s.can_force() || self.confirming_force.replace(true) {
            return;
        }
        let operation = s.stop.clone();
        let dialog = confirmation(
            "Force quit LINE?",
            "You may lose unsaved changes. This only stops programs in this launcher's Wine profile.",
            "force",
            "Force quit",
        );
        dialog.set_response_appearance("force", adw::ResponseAppearance::Destructive);
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |_, response| {
            let Some(ui) = weak.upgrade() else { return };
            ui.confirming_force.set(false);
            let mut state = ui.state.borrow_mut();
            if response != "force" || !Arc::ptr_eq(&operation, &state.stop) || !state.can_force() {
                return;
            }
            if state.mode.is_some() {
                state.force_after_stop = true;
                drop(state);
                ui.begin_stop(false);
            } else {
                drop(state);
                ui.start(Mode::Force, None);
            }
        });
        dialog.present(Some(&self.win));
    }

    pub(super) fn dismiss_stop(&self) {
        let dialog = self.stop_dialog.take();
        if let Some(dialog) = dialog {
            dialog.close();
        }
    }

    pub(super) fn request_stop(self: &Rc<Self>, close: bool) {
        let s = self.state.borrow();
        if s.mode.is_none() || s.stopped() || self.stop_dialog.borrow().is_some() {
            return;
        }
        let label = s.stop_label();
        let dialog = confirmation(
            &format!("{label}?"),
            "Save your work first. This closes programs in this launcher's Wine profile.",
            "stop",
            label,
        );
        self.stop_dialog.replace(Some(dialog.clone()));
        let weak = Rc::downgrade(self);
        dialog.connect_response(None, move |dialog, response| {
            let Some(ui) = weak.upgrade() else { return };
            if ui.stop_dialog.borrow().as_ref() != Some(dialog) {
                return;
            }
            ui.stop_dialog.take();
            if response == "stop" {
                ui.begin_stop(close);
            }
        });
        dialog.present(Some(&self.win));
    }
}
