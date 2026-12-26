mod cli;
mod engine;
#[cfg(feature = "desktop")]
mod folders;
mod launcher;
#[cfg(feature = "desktop")]
mod ui;

mod signing;
const APP_ID: &str = "io.github.c0ffeeoverdose.Ploywingo";
const VERSION: &str = "26.7.0.4043";
type Outcome<T> = Result<T, &'static str>;

fn main() {
    // Set the process-wide mask before GTK or any worker threads start.
    unsafe { libc::umask(0o077) };
    std::process::exit(cli::run());
}
