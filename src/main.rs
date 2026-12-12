// sol ui — a visual bot maker for the sol discord framework.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// everything is snake_case on purpose, including types and constants
#![allow(non_camel_case_types, non_upper_case_globals)]

mod config;
mod home;
mod model;
mod state;

use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let config = config::load();
    let st: state::shared = Rc::new(RefCell::new(state::state::new(config)));

    // open the project passed on the command line, or the last one used
    let args: Vec<String> = std::env::args().skip(1).collect();
    let to_open = args
        .iter()
        .find(|arg| arg.ends_with(&format!(".{}", model::file_extension)))
        .cloned()
        .or_else(|| st.borrow().config.last_project.clone());
    if let Some(path) = to_open {
        if let Err(error) = state::open(&st, PathBuf::from(&path)) {
            eprintln!("{error}");
        }
    }

    let ui = app_window::new()?;

    let reload_all = {
        let (ui, st) = (ui.as_weak(), st.clone());
        move || {
            let ui = ui.unwrap();
            state::push_project(&ui, &st);
        }
    };

    home::wire(&ui, &st, reload_all.clone());
    reload_all();

    ui.run()
}
