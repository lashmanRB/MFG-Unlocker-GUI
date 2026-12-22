mod app_core;
mod appupdate;
mod compat;
mod covers;
mod dlss5;
mod gamedir;
mod install;
mod model;
mod nvidia;
mod portable;
mod release;
mod rune_ui;
mod scan_cache;
mod settings;
mod status;
mod steam;
mod store;

pub fn run() {
    rune_ui::run();
}
