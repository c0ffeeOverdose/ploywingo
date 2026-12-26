use gtk::glib::UserDirectory;

pub const FOLDERS: [(&str, &str, UserDirectory); 6] = [
    ("Downloads", "xdg-download", UserDirectory::Downloads),
    ("Documents", "xdg-documents:ro", UserDirectory::Documents),
    ("Pictures", "xdg-pictures:ro", UserDirectory::Pictures),
    ("Videos", "xdg-videos:ro", UserDirectory::Videos),
    ("Music", "xdg-music:ro", UserDirectory::Music),
    ("Desktop", "xdg-desktop:ro", UserDirectory::Desktop),
];
