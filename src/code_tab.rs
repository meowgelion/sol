// connects the code editor (monaco or the fallback text box) to the project:
// which document it shows, where it sits, its colors, and what edits do.

use crate::code_editor::{self, editor_theme, event};
use crate::editor::ctx;
use crate::model::command_mode;
use crate::state;
use crate::{bridge, theme};
use slint::ComponentHandle;
use std::cell::Cell;

thread_local! {
    static wanted: Cell<bool> = const { Cell::new(false) };
}

/// the document the current page shows: (id, language, text)
fn current_doc(c: &ctx) -> Option<(String, &'static str, String)> {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    let sel = c.sel.borrow();
    let st = c.st.borrow();
    match sel.page.as_str() {
        "commands" if bridge.get_command_tab() == "code" => {
            let command = st.project.commands.get(sel.command?)?;
            let (code, _) = crate::codegen::command_source(&st.project, command);
            Some((format!("command:{}", command.name), "typescript", code))
        }
        "scripts" => {
            let script = st.project.scripts.get(sel.script?)?;
            Some((format!("script:{}", script.name), "javascript", script.source.clone()))
        }
        _ => None,
    }
}

/// show / hide the editor and point it at the right document
pub fn sync(c: &ctx) {
    let doc = if wanted.with(Cell::get) { current_doc(c) } else { None };
    let ready = c.ui().global::<bridge>().get_monaco_state() == "ready";
    match doc {
        Some((id, language, text)) => {
            code_editor::run(code_editor::open_script(&id, language, &text));
            code_editor::set_visible(ready);
        }
        None => code_editor::set_visible(false),
    }
}

/// the code tab's generated code changed (an action was edited); show it live
pub fn command_code_changed(c: &ctx, code: &str) {
    if let Some((id, "typescript", _)) = current_doc(c) {
        code_editor::run(code_editor::set_value_script(&id, code));
    }
}

pub fn push_theme(c: &ctx) {
    let ui = c.ui();
    let theme = ui.global::<theme>();
    let dark = theme.get_dark();
    code_editor::run(code_editor::theme_script(&editor_theme {
        dark,
        background: code_editor::hex(theme.get_card()),
        accent: code_editor::hex(theme.get_accent()),
        line_highlight: if dark { "#ffffff0a".into() } else { "#0000000a".into() },
    }));
}

/// typing in the code tab turns the command into a hand-written one
fn command_edited(c: &ctx, name: &str, value: String) {
    let index = c.st.borrow().project.commands.iter().position(|command| command.name == name);
    let Some(index) = index else { return };
    let became_code = {
        let mut st = c.st.borrow_mut();
        let command = &mut st.project.commands[index];
        if command.mode != command_mode::code && command.code == value {
            return;
        }
        let was_generated = command.mode != command_mode::code;
        command.mode = command_mode::code;
        command.code = value;
        was_generated
    };
    if became_code {
        if c.sel.borrow().command == Some(index) {
            crate::commands::push_detail(c);
        }
        crate::commands::push_list(c);
        state::set_status(&c.ui(), format!("/{name} now runs your code"));
    }
    c.dirty();
}

fn script_edited(c: &ctx, name: &str, value: String) {
    let index = c.st.borrow().project.scripts.iter().position(|script| script.name == name);
    let Some(index) = index else { return };
    if c.sel.borrow().script == Some(index) {
        c.ui().global::<bridge>().invoke_script_source_edited(value.into());
    } else {
        c.st.borrow_mut().project.scripts[index].source = value;
        c.dirty();
    }
}

fn on_event(c: &ctx, message: event) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    match message {
        event::loaded => {}
        event::ready => {
            bridge.set_monaco_state("ready".into());
            push_theme(c);
            sync(c);
        }
        event::change { id, value } => {
            if let Some(name) = id.strip_prefix("command:") {
                command_edited(c, name, value);
            } else if let Some(name) = id.strip_prefix("script:") {
                script_edited(c, name, value);
            }
        }
        event::save => bridge.invoke_save_project(),
        event::failed { reason } => {
            bridge.set_monaco_state("failed".into());
            code_editor::set_visible(false);
            state::set_status(&ui, format!("using the simple editor: {reason}"));
        }
    }
}

pub fn wire(c: &ctx) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();

    if code_editor::available() {
        bridge.set_monaco_state("loading".into());
        // load monaco in the background shortly after the window opens, so
        // it's ready by the time someone opens the code tab
        let c2 = c.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
            let c3 = c2.clone();
            code_editor::start(&c2.ui(), move |message| on_event(&c3, message));
        });
    }

    bridge.on_editor_bounds(code_editor::set_bounds);

    bridge.on_editor_wanted_changed({
        let c = c.clone();
        move |is_wanted| {
            wanted.with(|w| w.set(is_wanted));
            sync(&c);
        }
    });

    bridge.on_theme_changed({
        let c = c.clone();
        move || push_theme(&c)
    });

    // the fallback text box on the code tab
    bridge.on_command_code_edited({
        let c = c.clone();
        move |value| {
            let name = c.sel.borrow().command.and_then(|i| c.st.borrow().project.commands.get(i).map(|cmd| cmd.name.clone()));
            if let Some(name) = name {
                command_edited(&c, &name, value.to_string());
            }
        }
    });

    bridge.on_discard_code({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().command else { return };
            {
                let mut st = c.st.borrow_mut();
                let command = &mut st.project.commands[index];
                command.code.clear();
                if command.mode == command_mode::code {
                    command.mode = command_mode::actions;
                }
            }
            crate::commands::push_detail(&c);
            crate::commands::push_list(&c);
            sync(&c);
            c.dirty();
        }
    });
}
