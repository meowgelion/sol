// sol ui — a visual bot maker for the sol discord framework.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// everything is snake_case on purpose, including types and constants
#![allow(non_camel_case_types, non_upper_case_globals)]

mod catalog;
mod commands;
mod config;
mod editor;
mod events;
mod graph;
mod home;
mod model;
mod sample;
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
    let models = Rc::new(editor::models::new());
    models.attach(&ui);
    let c = editor::ctx {
        ui: ui.as_weak(),
        st: st.clone(),
        models,
        sel: Rc::new(RefCell::new(editor::selection { page: "home".into(), ..Default::default() })),
    };

    // rebuild every page from the project (after new / open)
    let reload_all = {
        let c = c.clone();
        move || {
            {
                let mut sel = c.sel.borrow_mut();
                let page = std::mem::take(&mut sel.page);
                *sel = editor::selection { page, ..Default::default() };
                if !c.st.borrow().project.commands.is_empty() {
                    sel.command = Some(0);
                }
                if !c.st.borrow().project.events.is_empty() {
                    sel.event = Some(0);
                }
            }
            state::push_project(&c.ui(), &c.st);
            editor::push_script_names(&c);
            commands::push_list(&c);
            commands::push_detail(&c);
            events::push_list(&c);
            events::push_detail(&c);
            editor::push_actions(&c);
        }
    };

    home::wire(&ui, &st, reload_all.clone());
    commands::wire(&c);
    events::wire(&c);
    let after_action_change: editor::on_change = {
        let commands_changed = commands::after_action_change();
        Rc::new(move |c: &editor::ctx| {
            commands_changed(c);
            events::after_action_change(c);
        })
    };
    editor::wire(&c, after_action_change, Rc::new(|_, _| {}), Rc::new(|_, _, _| {}));

    ui.global::<bridge>().on_page_changed({
        let c = c.clone();
        move |page| {
            {
                let mut sel = c.sel.borrow_mut();
                sel.page = page.to_string();
                sel.action = None;
            }
            editor::push_actions(&c);
            editor::push_palette(&c, "");
        }
    });

    reload_all();

    // --page <name> opens a page directly (handy for screenshots and testing)
    if let Some(page) = args.iter().position(|arg| arg == "--page").and_then(|i| args.get(i + 1)) {
        ui.global::<bridge>().set_page(page.as_str().into());
    }
    if args.iter().any(|arg| arg == "--example") {
        st.borrow_mut().project = sample::example_project();
        reload_all();
    }

    ui.run()
}
