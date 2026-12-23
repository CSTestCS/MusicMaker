#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    if let Err(e) = musicmaker::gui::run() {
        eprintln!("{e}");
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("MusicMaker").set_description(e).show();
        std::process::exit(1);
    }
}
