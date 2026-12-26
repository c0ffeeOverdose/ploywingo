#[path = "../folders.rs"]
mod folders;
use folders::FOLDERS;
use gtk::{glib, prelude::*};
use std::process::Command;

const APP: &str = "io.github.c0ffeeoverdose.Ploywingo";

type Selection = [bool; FOLDERS.len()];

fn parse_overrides(text: &str) -> (Selection, Selection) {
    let mut context = false;
    let mut selected = [false; FOLDERS.len()];
    let mut custom = [false; FOLDERS.len()];
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            context = line == "[Context]";
        } else if context && let Some(list) = line.strip_prefix("filesystems=") {
            for entry in list.split(';') {
                let name = entry.trim_start_matches('!').split(':').next().unwrap();
                for (i, (_, grant, _)) in FOLDERS.iter().enumerate() {
                    if grant.trim_end_matches(":ro") == name {
                        selected[i] = !entry.starts_with('!');
                        custom[i] = selected[i] && entry != *grant;
                    }
                }
            }
        }
    }
    (selected, custom)
}

fn flatpak(command: &mut Command) -> Result<String, String> {
    let output = command
        .output()
        .map_err(|e| format!("Cannot run Flatpak: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "Flatpak failed ({}): {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn save(original: Selection, selected: Selection) -> Result<(), String> {
    if original == selected {
        return Ok(());
    }
    let mut command = Command::new("flatpak");
    command.args(["override", "--user"]);
    for (i, (label, grant, directory)) in FOLDERS.into_iter().enumerate() {
        if original[i] == selected[i] {
            continue;
        }
        if selected[i] {
            let home = glib::home_dir()
                .canonicalize()
                .map_err(|e| format!("Cannot resolve home folder: {e}"))?;
            let path = glib::user_special_dir(directory).and_then(|path| path.canonicalize().ok());
            if !path.is_some_and(|path| path.is_dir() && !home.starts_with(path)) {
                return Err(format!(
                    "Set {label} to an existing folder other than your home folder."
                ));
            }
            command.arg(format!("--filesystem={grant}"));
        } else {
            command.arg(format!("--nofilesystem={}", grant.trim_end_matches(":ro")));
        }
    }
    let running = flatpak(Command::new("flatpak").args(["ps", "--columns=application"]))?;
    if running.lines().any(|line| line.trim() == APP) {
        return Err("Close Ploywingo and LINE before saving.".into());
    }
    flatpak(command.arg(APP))?;
    Ok(())
}

fn build_window(app: &gtk::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(20)
        .margin_bottom(20)
        .margin_start(20)
        .margin_end(20)
        .build();
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Ploywingo Folders")
        .child(&content)
        .build();
    content.append(&gtk::Label::new(Some(
        r"Selected folders appear in C:\Linux in LINE.",
    )));
    let error = gtk::Label::builder()
        .wrap(true)
        .max_width_chars(44)
        .css_classes(["error"])
        .build();
    let loaded = flatpak(Command::new("flatpak").args(["override", "--user", "--show", APP]));
    match loaded {
        Err(message) => error.set_text(&message),
        Ok(text) => {
            let (original, custom) = parse_overrides(&text);
            let checks = std::array::from_fn::<_, { FOLDERS.len() }, _>(|i| {
                let (label, grant, _) = FOLDERS[i];
                let access = if custom[i] {
                    "custom access; disable and save to reset"
                } else if grant.ends_with(":ro") {
                    "read only"
                } else {
                    "read, write and delete files"
                };
                let check = gtk::CheckButton::with_label(&format!("{label} ({access})"));
                check.set_active(original[i]);
                content.append(&check);
                check
            });
            let button = gtk::Button::with_label("Save");
            button.add_css_class("suggested-action");
            content.append(&button);
            let window = window.downgrade();
            let error = error.clone();
            button.connect_clicked(move |_| {
                let selected = std::array::from_fn(|i| checks[i].is_active());
                match save(original, selected) {
                    Ok(()) => {
                        if let Some(window) = window.upgrade() {
                            window.close();
                        }
                    }
                    Err(message) => error.set_text(&message),
                }
            });
        }
    }
    content.append(&error);
    window.present();
}

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder()
        .application_id(format!("{APP}.Folders"))
        .build();
    app.connect_activate(build_window);
    app.run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absent_or_unrelated_permissions_leave_everything_off() {
        assert_eq!(parse_overrides(""), ([false; 6], [false; 6]));
        let text = "[Context]\nfilesystems=home;xdg-download/sub;!xdg-documents;\n[Environment]\nfilesystems=xdg-music;";
        assert_eq!(parse_overrides(text), ([false; 6], [false; 6]));
    }

    #[test]
    fn reads_grants_and_honors_explicit_denials() {
        let text = "[Context]\nfilesystems=xdg-download;xdg-documents:ro;!xdg-pictures;xdg-videos:ro;xdg-music:rw;!xdg-music;xdg-desktop:ro;";
        assert_eq!(
            parse_overrides(text),
            ([true, true, false, true, false, true], [false; 6])
        );
        assert!(parse_overrides("[Context]\nfilesystems=xdg-documents;").1[1]);
    }
}
