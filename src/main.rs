// sol ui — a visual bot maker for the sol discord framework.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// everything is snake_case on purpose, including types and constants
#![allow(non_camel_case_types, non_upper_case_globals)]

mod catalog;
mod code_editor;
mod code_tab;
mod codegen;
mod commands;
mod config;
mod editor;
mod events;
mod export;
mod folders;
mod graph;
mod graph_page;
mod home;
mod model;
mod run_page;
mod runner;
mod sample;
mod scripts;
mod state;

use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

slint::include_modules!();

/// `sol_ui --export <project.solui | --example> <sol folder>` exports without opening a window
fn headless_export(args: &[String]) -> Option<i32> {
    let at = args.iter().position(|arg| arg == "--export")?;
    let (Some(source), Some(folder)) = (args.get(at + 1), args.get(at + 2)) else {
        eprintln!("usage: sol_ui --export <project.solui | --example> <sol project folder>");
        return Some(2);
    };
    let project = if source == "--example" {
        sample::example_project()
    } else {
        match model::load(std::path::Path::new(source)) {
            Ok(project) => project,
            Err(error) => {
                eprintln!("{error}");
                return Some(1);
            }
        }
    };
    match export::export(&project, std::path::Path::new(folder)) {
        Ok(log) => {
            for line in log {
                println!("{line}");
            }
            Some(0)
        }
        Err(problems) => {
            eprintln!("export failed:");
            for problem in problems {
                eprintln!("  - {problem}");
            }
            Some(1)
        }
    }
}

const themes: [&str; 4] = ["system", "light", "dark", "black"];
const accents: [&str; 6] = ["blue", "purple", "green", "orange", "pink", "graphite"];

/// a monospace font that's actually installed
fn mono_font() -> &'static str {
    if cfg!(windows) {
        let fonts = std::env::var("WINDIR").map(|dir| std::path::PathBuf::from(dir).join("Fonts")).unwrap_or_default();
        if fonts.join("CascadiaMono.ttf").exists() { "Cascadia Mono" } else { "Consolas" }
    } else if cfg!(target_os = "macos") {
        "Menlo"
    } else {
        "DejaVu Sans Mono"
    }
}

fn main() -> Result<(), slint::PlatformError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = headless_export(&args) {
        std::process::exit(code);
    }
    let config = config::load();
    let st: state::shared = Rc::new(RefCell::new(state::state::new(config)));

    // open the project passed on the command line, or the last one used
    let to_open = args
        .iter()
        .find(|arg| arg.ends_with(&format!(".{}", model::file_extension)))
        .cloned()
        .or_else(|| st.borrow().config.last_project.clone());
    if let Some(path) = to_open
        && let Err(error) = state::open(&st, PathBuf::from(&path))
    {
        eprintln!("{error}");
    }

    let ui = app_window::new()?;
    ui.global::<theme>().set_mono(mono_font().into());
    {
        let config = &st.borrow().config;
        let bridge = ui.global::<bridge>();
        bridge.set_app_version(concat!("v", env!("CARGO_PKG_VERSION")).into());
        bridge.set_theme_index(themes.iter().position(|t| *t == config.theme).unwrap_or(0) as i32);
        bridge.set_accent_index(accents.iter().position(|a| *a == config.accent).unwrap_or(0) as i32);
        bridge.set_snap_to_grid(config.snap_to_grid);
    }
    ui.global::<bridge>().on_settings_changed({
        let (ui, st) = (ui.as_weak(), st.clone());
        move || {
            let ui = ui.unwrap();
            let bridge = ui.global::<bridge>();
            let mut st = st.borrow_mut();
            st.config.theme = themes[bridge.get_theme_index().clamp(0, 3) as usize].into();
            st.config.accent = accents[bridge.get_accent_index().clamp(0, 5) as usize].into();
            st.config.snap_to_grid = bridge.get_snap_to_grid();
            config::save(&st.config);
        }
    });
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
                if !c.st.borrow().project.scripts.is_empty() {
                    sel.script = Some(0);
                }
            }
            state::push_project(&c.ui(), &c.st);
            editor::push_script_names(&c);
            commands::push_list(&c);
            commands::push_detail(&c);
            events::push_list(&c);
            events::push_detail(&c);
            scripts::push_list(&c);
            scripts::push_detail(&c);
            run_page::push(&c);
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
    editor::wire(&c, after_action_change, Rc::new(graph_page::add_node), Rc::new(graph_page::node_field_edited));
    graph_page::wire(&c);
    scripts::wire(&c);
    run_page::wire(&c);
    code_tab::wire(&c);

    ui.global::<bridge>().on_page_changed({
        let c = c.clone();
        move |page| {
            {
                let mut sel = c.sel.borrow_mut();
                sel.page = page.to_string();
                sel.action = None;
                sel.node = None;
            }
            match page.as_str() {
                "commands" => {
                    commands::push_list(&c);
                    commands::push_detail(&c);
                }
                "events" => {
                    events::push_list(&c);
                    events::push_detail(&c);
                }
                "run" => run_page::push(&c),
                "scripts" => {
                    scripts::push_list(&c);
                    scripts::push_detail(&c);
                }
                "graph" => {
                    graph_page::push(&c);
                    graph_page::center_soon(&c);
                }
                _ => {}
            }
            editor::push_actions(&c);
            editor::push_palette(&c, "");
            code_tab::sync(&c);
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
