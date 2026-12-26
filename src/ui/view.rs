use super::*;
use gtk::{Align, Orientation};

impl Ui {
    pub(super) fn new(
        app: &adw::Application,
        launch: Box<Launch>,
        restore: fn() -> bool,
    ) -> Rc<Self> {
        adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);
        let win = adw::ApplicationWindow::builder()
            .application(app)
            .title(NAME)
            .default_width(400)
            .default_height(320)
            .resizable(false)
            .build();
        let css = gtk::CssProvider::new();
        css.load_from_data(
            ".primary {background: #087a46; color: white;} .primary:hover {background: #09663d;}",
        );
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&win),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let view = adw::ToolbarView::new();
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&adw::WindowTitle::new(NAME, "")));
        let menu = gtk::Popover::new();
        let options = gtk::Box::new(Orientation::Vertical, 4);
        let option = |label: &str| {
            let button = gtk::Button::with_label(label);
            button.add_css_class("flat");
            options.append(&button);
            button
        };
        let repair = option("Repair LINE…");
        let uninstall = option("Uninstall LINE…");
        let diagnostics = option("Diagnostics");
        let about = option("About Ploywingo");
        menu.set_child(Some(&options));
        let toggle = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .tooltip_text("Main menu")
            .popover(&menu)
            .build();
        header.pack_end(&toggle);
        view.add_top_bar(&header);
        let content = gtk::Box::builder()
            .orientation(Orientation::Vertical)
            .spacing(8)
            .valign(Align::Center)
            .margin_start(20)
            .margin_end(20)
            .margin_top(12)
            .margin_bottom(24)
            .build();
        let icon = gtk::Image::from_icon_name(APP_ID);
        icon.set_pixel_size(60);
        content.append(&icon);
        let heading = gtk::Label::builder()
            .label("Launcher for LINE")
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build();
        heading.add_css_class("title-2");
        content.append(&heading);
        let spinner = gtk::Spinner::builder().halign(Align::Center).build();
        content.append(&spinner);
        let status = gtk::Label::builder()
            .wrap(true)
            .justify(gtk::Justification::Center)
            .build();
        content.append(&status);
        let button = |label: &str, classes: &[&str]| {
            let button = gtk::Button::with_label(label);
            button.set_css_classes(classes);
            button.set_halign(Align::Center);
            content.append(&button);
            button
        };
        let action = button("", &["primary", "pill"]);
        action.set_margin_top(12);
        let local = button("Choose local file…", &["flat"]);
        let hide = button("Hide launcher", &["flat"]);
        let stop = button("", &[]);
        let force = button("Force quit…", &["flat"]);
        let clamp = adw::Clamp::builder()
            .maximum_size(360)
            .child(&content)
            .build();
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&clamp)
            .build();
        view.set_content(Some(&scroll));
        win.set_content(Some(&view));
        let ui = Rc::new(Self {
            win,
            menu,
            repair,
            uninstall,
            force,
            status,
            spinner,
            action,
            local,
            hide,
            stop,
            launch,
            restore,
            restoring: Cell::default(),
            tray: RefCell::default(),
            state: RefCell::default(),
            stop_dialog: RefCell::default(),
            confirming_force: Cell::default(),
        });
        let connect = |button: &gtk::Button, action: fn(&Rc<Self>)| {
            let weak = Rc::downgrade(&ui);
            button.connect_clicked(move |_| {
                if let Some(ui) = weak.upgrade() {
                    action(&ui)
                }
            });
        };
        connect(&diagnostics, |ui| ui.diagnostics());
        connect(&about, |ui| ui.about());
        connect(&ui.repair, |ui| ui.confirm(Mode::Repair, None));
        connect(&ui.uninstall, Self::confirm_removal);
        connect(&ui.local, Self::choose_file);
        connect(&ui.action, Self::primary_action);
        connect(&ui.force, Self::confirm_force);
        connect(&ui.hide, |ui| ui.win.set_visible(false));
        connect(&ui.stop, |ui| ui.request_stop(false));
        let weak = Rc::downgrade(&ui);
        ui.win.connect_close_request(move |_| {
            weak.upgrade()
                .map_or(Propagation::Proceed, |ui| ui.close_window())
        });
        ui.update();
        ui
    }

    fn primary_action(self: &Rc<Self>) {
        let action = self.state.borrow().action();
        match action {
            Action::Show => self.show_line(),
            Action::Quit => self.quit(),
            Action::Repair => self.confirm(Mode::Repair, None),
            Action::Check => self.start(Mode::Check, None),
            Action::Open => self.start(Mode::Open, None),
            Action::Install => self.confirm(Mode::Install, None),
        }
    }

    pub(super) fn update(self: &Rc<Self>) {
        self.sync_tray();
        let s = self.state.borrow();
        let busy = s.mode.is_some();
        let loading = busy
            && !matches!(
                s.stage,
                "running" | "installing" | "finishing" | "session" | "timeout"
            );
        let available = !busy && !blocked(s.stage);
        self.action.set_label(s.action().label());
        self.stop.set_label(s.stop_label());
        self.hide.set_visible(busy && s.stage == "running");
        self.uninstall.set_label(if s.installed {
            "Uninstall LINE…"
        } else {
            "Delete Wine profile…"
        });
        self.uninstall.set_visible(s.has_profile);
        self.uninstall.set_sensitive(s.can_remove());
        self.repair.set_visible(s.installed && available);
        self.force.set_visible(s.can_force());
        if s.stage == "ready" {
            self.status.set_label(&format!("Version {VERSION}"));
        } else {
            self.status.set_label(message(s.stage).unwrap());
        }
        self.spinner.set_visible(loading);
        self.spinner.set_spinning(loading);
        self.action
            .set_visible(!busy || s.can_show() || s.stage == "timeout");
        self.local.set_visible(available && !s.installed);
        self.stop.set_visible(
            matches!(s.mode, Some(Mode::Install | Mode::Repair | Mode::Open)) && !s.stopped(),
        );
    }
}
