// commands page: the list of slash commands and the editor for one.

use crate::catalog;
use crate::editor::{self, ctx};
use crate::folders::{self, tree_item};
use crate::model::{self, command, command_mode, command_option, project};
use crate::state;
use crate::{bridge, command_row, option_row};
use slint::{ComponentHandle, Model};
use std::rc::Rc;

/// everything discord (or sol) would reject about a command
pub fn command_problems(project: &project, index: usize) -> Vec<String> {
    let mut problems = Vec::new();
    let Some(command) = project.commands.get(index) else { return problems };
    if !model::is_valid_name(&command.name) {
        problems.push("name must be lowercase letters, numbers and underscores (max 32)".into());
    }
    if project.commands.iter().enumerate().any(|(i, other)| i != index && other.name == command.name) {
        problems.push("another command already has this name".into());
    }
    if command.description.trim().is_empty() {
        problems.push("needs a description".into());
    } else if command.description.chars().count() > 100 {
        problems.push("description is longer than 100 characters".into());
    }
    let mut seen = Vec::new();
    for option in &command.options {
        if !model::is_valid_name(&option.name) {
            problems.push(format!("option \"{}\" needs a lowercase snake_case name", option.name));
        }
        if seen.contains(&option.name.as_str()) {
            problems.push(format!("option \"{}\" is listed twice", option.name));
        }
        seen.push(option.name.as_str());
        if option.description.trim().is_empty() {
            problems.push(format!("option \"{}\" needs a description", option.name));
        }
    }
    if command.mode == command_mode::script && command.script.is_empty() {
        problems.push("pick a script for this command to run".into());
    }
    problems
}

fn row(project: &project, item: tree_item) -> command_row {
    match item {
        tree_item::folder(index) => {
            let folder = &project.folders[index];
            command_row {
                kind: "folder".into(),
                name: folder.name.as_str().into(),
                folder_index: index as i32,
                command_index: -1,
                collapsed: folder.collapsed,
                count: project.commands.iter().filter(|c| c.folder == folder.name).count() as i32,
                valid: true,
                ..Default::default()
            }
        }
        tree_item::command(index) => {
            let command = &project.commands[index];
            command_row {
                kind: "command".into(),
                name: command.name.as_str().into(),
                description: command.description.as_str().into(),
                mode: command.mode.label().into(),
                valid: command_problems(project, index).is_empty(),
                command_index: index as i32,
                folder_index: -1,
                indented: project.folders.iter().any(|folder| folder.name == command.folder),
                ..Default::default()
            }
        }
    }
}

fn rows(project: &project) -> Vec<command_row> {
    folders::tree(project).into_iter().map(|item| row(project, item)).collect()
}

pub fn push_list(c: &ctx) {
    let rows = rows(&c.st.borrow().project);
    c.models.commands.set_vec(rows);
    let selected = c.sel.borrow().command;
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_selected_command(selected.map(|i| i as i32).unwrap_or(-1));
    let folder_names: Vec<String> =
        std::iter::once("(none)".to_string()).chain(c.st.borrow().project.folders.iter().map(|f| f.name.clone())).collect();
    bridge.set_folder_choices(editor::strings(folder_names));
}

/// refresh rows in place (valid flags change as names clash / unclash)
fn refresh_rows(c: &ctx) {
    let rows = rows(&c.st.borrow().project);
    if rows.len() != c.models.commands.row_count() {
        c.models.commands.set_vec(rows);
        return;
    }
    for (i, new_row) in rows.into_iter().enumerate() {
        if c.models.commands.row_data(i).as_ref() != Some(&new_row) {
            c.models.commands.set_row_data(i, new_row);
        }
    }
}

pub fn push_detail(c: &ctx) {
    let Some(index) = c.sel.borrow().command else { return };
    let (command, problems) = {
        let st = c.st.borrow();
        let Some(command) = st.project.commands.get(index).cloned() else { return };
        (command, command_problems(&st.project, index))
    };
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_cmd_name(command.name.as_str().into());
    bridge.set_cmd_name_error(problems.first().cloned().unwrap_or_default().into());
    bridge.set_cmd_description(command.description.as_str().into());
    bridge.set_cmd_category(command.category.as_str().into());
    bridge.set_cmd_cooldown(command.cooldown.as_str().into());
    bridge.set_cmd_ephemeral(command.ephemeral);
    bridge.set_cmd_mode(command.mode.label().into());
    bridge.set_cmd_mode_index(command_mode::all.iter().position(|mode| *mode == command.mode).unwrap_or(0) as i32);
    bridge.set_cmd_script(command.script.as_str().into());
    let scripts = editor::module_script_names(c);
    bridge.set_cmd_script_index(scripts.iter().position(|name| *name == command.script).map(|i| i as i32).unwrap_or(-1));
    bridge.set_cmd_node_count(command.graph.nodes.len() as i32);
    let folder_index =
        c.st.borrow().project.folders.iter().position(|f| f.name == command.folder).map(|i| i as i32 + 1).unwrap_or(0);
    bridge.set_cmd_folder_index(folder_index);
    c.models.options.set_vec(command.options.iter().map(option_to_row).collect::<Vec<_>>());
    update_preview(c);
}

fn option_to_row(option: &command_option) -> option_row {
    option_row {
        name: option.name.as_str().into(),
        kind: option.kind.as_str().into(),
        kind_index: model::option_kinds.iter().position(|kind| *kind == option.kind).unwrap_or(0) as i32,
        description: option.description.as_str().into(),
        required: option.required,
    }
}

/// regenerate the code tab (live: called after every edit)
pub fn update_preview(c: &ctx) {
    let Some(index) = c.sel.borrow().command else { return };
    let code = {
        let st = c.st.borrow();
        let Some(command) = st.project.commands.get(index) else { return };
        crate::codegen::command_source(&st.project, command).0
    };
    c.ui().global::<bridge>().set_code_preview(code.as_str().into());
    crate::code_tab::command_code_changed(c, &code);
}

fn select(c: &ctx, index: Option<usize>) {
    {
        let mut sel = c.sel.borrow_mut();
        sel.command = index;
        sel.action = None;
    }
    let ui = c.ui();
    ui.global::<bridge>().set_selected_command(index.map(|i| i as i32).unwrap_or(-1));
    push_detail(c);
    editor::push_actions(c);
    crate::code_tab::sync(c);
}

fn with_command<r>(c: &ctx, f: impl FnOnce(&mut command) -> r) -> Option<r> {
    let index = c.sel.borrow().command?;
    let mut st = c.st.borrow_mut();
    st.project.commands.get_mut(index).map(f)
}

/// after an edit: validation messages, list row, preview, dirty flag
fn edited(c: &ctx) {
    let Some(index) = c.sel.borrow().command else { return };
    let problems = command_problems(&c.st.borrow().project, index);
    c.ui().global::<bridge>().set_cmd_name_error(problems.first().cloned().unwrap_or_default().into());
    refresh_rows(c);
    update_preview(c);
    c.dirty();
}

pub fn new_command(project: &project) -> command {
    let taken: Vec<&str> = project.commands.iter().map(|c| c.name.as_str()).collect();
    command {
        name: model::unique_name("new_command", &taken),
        description: "a brand new command".into(),
        category: "general".into(),
        actions: vec![catalog::new_action("reply")],
        ..Default::default()
    }
}

pub fn wire(c: &ctx) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();

    bridge.on_select_command({
        let c = c.clone();
        move |i| select(&c, usize::try_from(i).ok())
    });

    bridge.on_add_command({
        let c = c.clone();
        move || {
            let selected = c.sel.borrow().command;
            let index = {
                let mut st = c.st.borrow_mut();
                let mut command = new_command(&st.project);
                // new commands land in the folder you're working in
                if let Some(current) = selected.and_then(|i| st.project.commands.get(i)) {
                    command.folder = current.folder.clone();
                }
                st.project.commands.push(command);
                st.project.commands.len() - 1
            };
            c.sel.borrow_mut().command = Some(index);
            push_list(&c);
            select(&c, Some(index));
            c.dirty();
        }
    });

    bridge.on_duplicate_command({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().command else { return };
            let new_index = {
                let mut st = c.st.borrow_mut();
                let mut copy = st.project.commands[index].clone();
                let taken: Vec<&str> = st.project.commands.iter().map(|c| c.name.as_str()).collect();
                copy.name = model::unique_name(&format!("{}_copy", copy.name), &taken);
                st.project.commands.insert(index + 1, copy);
                index + 1
            };
            c.sel.borrow_mut().command = Some(new_index);
            push_list(&c);
            select(&c, Some(new_index));
            c.dirty();
        }
    });

    bridge.on_delete_command({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().command else { return };
            let name = c.st.borrow().project.commands[index].name.clone();
            let confirmed = rfd::MessageDialog::new()
                .set_title("delete command")
                .set_description(format!("delete /{name}? this can't be undone."))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes;
            if !confirmed {
                return;
            }
            let len = {
                let mut st = c.st.borrow_mut();
                st.project.commands.remove(index);
                st.project.commands.len()
            };
            let next = if len == 0 { None } else { Some(index.min(len - 1)) };
            c.sel.borrow_mut().command = next;
            push_list(&c);
            select(&c, next);
            c.dirty();
        }
    });

    bridge.on_command_text_edited({
        let c = c.clone();
        move |key, value| {
            let value = value.to_string();
            with_command(&c, |command| match key.as_str() {
                "name" => command.name = value,
                "description" => command.description = value,
                "category" => command.category = value,
                "cooldown" => command.cooldown = value,
                "script" => command.script = value,
                _ => {}
            });
            if key == "name" {
                let name = with_command(&c, |command| command.name.clone()).unwrap_or_default();
                c.ui().global::<bridge>().set_cmd_name(name.into());
            }
            edited(&c);
            if key == "name" {
                crate::code_tab::sync(&c);
            }
        }
    });

    bridge.on_command_ephemeral_toggled({
        let c = c.clone();
        move |on| {
            with_command(&c, |command| command.ephemeral = on);
            edited(&c);
        }
    });

    bridge.on_command_mode_changed({
        let c = c.clone();
        move |label| {
            let mode = command_mode::from_label(&label);
            // switching to code starts from what the command generates today
            let generated = {
                let st = c.st.borrow();
                c.sel
                    .borrow()
                    .command
                    .and_then(|i| st.project.commands.get(i))
                    .map(|cmd| crate::codegen::command_source(&st.project, cmd).0)
            };
            with_command(&c, |command| {
                if command.mode == mode {
                    return;
                }
                if mode == command_mode::code && command.code.trim().is_empty() {
                    command.code = generated.unwrap_or_default();
                }
                command.mode = mode;
                if command.mode == command_mode::graph && command.graph.nodes.is_empty() {
                    crate::graph::ensure_start(&mut command.graph);
                }
            });
            push_detail(&c);
            editor::push_actions(&c);
            edited(&c);
        }
    });

    bridge.on_add_option({
        let c = c.clone();
        move || {
            with_command(&c, |command| {
                let taken: Vec<&str> = command.options.iter().map(|o| o.name.as_str()).collect();
                let name = model::unique_name("text", &taken);
                command.options.push(command_option {
                    name,
                    kind: "string".into(),
                    description: "some text".into(),
                    required: false,
                });
            });
            push_detail(&c);
            edited(&c);
        }
    });

    bridge.on_delete_option({
        let c = c.clone();
        move |i| {
            with_command(&c, |command| {
                if (i as usize) < command.options.len() {
                    command.options.remove(i as usize);
                }
            });
            push_detail(&c);
            edited(&c);
        }
    });

    bridge.on_option_edited({
        let c = c.clone();
        move |i, key, value| {
            let i = i as usize;
            let updated = with_command(&c, |command| {
                let option = command.options.get_mut(i)?;
                match key.as_str() {
                    "name" => option.name = value.to_string(),
                    "kind" => option.kind = value.to_string(),
                    "description" => option.description = value.to_string(),
                    _ => {}
                }
                Some(option_to_row(option))
            })
            .flatten();
            if let Some(row) = updated {
                c.models.options.set_row_data(i, row);
            }
            edited(&c);
        }
    });

    bridge.on_option_required_toggled({
        let c = c.clone();
        move |i, on| {
            with_command(&c, |command| {
                if let Some(option) = command.options.get_mut(i as usize) {
                    option.required = on;
                }
            });
            edited(&c);
        }
    });

    bridge.on_add_folder({
        let c = c.clone();
        move || {
            let index = folders::add_folder(&mut c.st.borrow_mut().project);
            push_list(&c);
            c.ui().global::<bridge>().set_renaming_folder(index as i32);
            c.dirty();
        }
    });

    bridge.on_rename_folder({
        let c = c.clone();
        move |index, name| {
            c.ui().global::<bridge>().set_renaming_folder(-1);
            let renamed = folders::rename_folder(&mut c.st.borrow_mut().project, index as usize, &name);
            if renamed {
                c.dirty();
            } else if !name.trim().is_empty() {
                state::set_status(&c.ui(), "there's already a folder with that name");
            }
            push_list(&c);
            push_detail(&c);
        }
    });

    bridge.on_delete_folder({
        let c = c.clone();
        move |index| {
            folders::delete_folder(&mut c.st.borrow_mut().project, index as usize);
            push_list(&c);
            push_detail(&c);
            c.dirty();
        }
    });

    bridge.on_toggle_folder({
        let c = c.clone();
        move |index| {
            if let Some(folder) = c.st.borrow_mut().project.folders.get_mut(index as usize) {
                folder.collapsed = !folder.collapsed;
            }
            push_list(&c);
            c.dirty();
        }
    });

    bridge.on_command_folder_changed({
        let c = c.clone();
        move |choice| {
            let name = usize::try_from(choice - 1)
                .ok()
                .and_then(|i| c.st.borrow().project.folders.get(i).map(|f| f.name.clone()))
                .unwrap_or_default();
            with_command(&c, |command| command.folder = name);
            push_list(&c);
            c.dirty();
        }
    });

    bridge.on_drag_over({
        let c = c.clone();
        move |y| {
            let (_, row, mode) = folders::target_at(&c.st.borrow().project, y);
            let ui = c.ui();
            let bridge = ui.global::<bridge>();
            bridge.set_drop_row(row);
            bridge.set_drop_mode(mode.into());
        }
    });

    bridge.on_drag_drop({
        let c = c.clone();
        move |dragged, y| {
            let Ok(dragged) = usize::try_from(dragged) else { return };
            let moved = {
                let mut st = c.st.borrow_mut();
                let (target, _, _) = folders::target_at(&st.project, y);
                folders::apply_drop(&mut st.project, dragged, &target)
            };
            {
                let mut sel = c.sel.borrow_mut();
                sel.command = sel.command.and_then(|i| moved.get(i).copied());
            }
            let ui = c.ui();
            let bridge = ui.global::<bridge>();
            bridge.set_drop_row(-1);
            bridge.set_drop_mode("".into());
            push_list(&c);
            push_detail(&c);
            c.dirty();
        }
    });

    bridge.on_open_graph({
        let c = c.clone();
        move || c.ui().global::<bridge>().set_page("graph".into())
    });
}

/// after an action list change on the commands page
pub fn after_action_change() -> editor::on_change {
    Rc::new(|c: &ctx| {
        if c.sel.borrow().page == "commands" {
            update_preview(c);
        }
    })
}
