// scripts page: javascript the user imports or writes by hand.

use crate::editor::{self, ctx};
use crate::model::{self, script, script_role};
use crate::{bridge, script_row};
use slint::{ComponentHandle, Model};
use std::path::Path;

pub const module_template: &str = r#"// a module: export functions that actions and nodes can call.
// every function gets (s, args, vars):
//   s    — { bot, user, member, guild, channel, message, reply(...) }
//   args — the command's options, e.g. args.who
//   vars — variables from earlier actions. return a value to save it.
//
// import from "sol" (the framework) or "sol/runtime" (sol ui helpers) if you need them.

/**
 * @param {import("sol/runtime").scope} s
 * @param {Record<string, any>} args
 * @param {Record<string, any>} vars
 */
export async function run(s, args, vars) {
  const roll = Math.floor(Math.random() * 6) + 1;
  await s.reply({ content: `${s.user?.username} rolled a ${roll} 🎲` });
  return roll;
}
"#;

pub const command_template: &str = r#"// a full sol command written by hand. "sol" points at the framework on export.
import { define_command, opt } from "sol";

export default define_command({
  name: "echo",
  description: "repeat what you say",
  options: {
    text: opt.string("what to say", { required: true }),
  },
  run: async (ctx, args) => {
    await ctx.reply({ content: args.text, mentions: false });
  },
});
"#;

fn usage(role: script_role, name: &str) -> String {
    match role {
        script_role::module => format!(
            "call its functions from a \"run script\" action or node (script: {name}), or set a command to \"built with: script\" to run its run(s, args, vars)."
        ),
        script_role::command => {
            "a complete command file. it's exported as-is into src/commands/sol_ui, with \"sol\" imports pointed at the framework.".into()
        }
    }
}

fn row(script: &script) -> script_row {
    script_row {
        name: script.name.as_str().into(),
        role: script.role.label().into(),
        lines: script.source.lines().count() as i32,
    }
}

pub fn push_list(c: &ctx) {
    let rows: Vec<_> = c.st.borrow().project.scripts.iter().map(row).collect();
    c.models.scripts.set_vec(rows);
    c.ui().global::<bridge>().set_selected_script(c.sel.borrow().script.map(|i| i as i32).unwrap_or(-1));
}

fn problems(c: &ctx, index: usize) -> String {
    let st = c.st.borrow();
    let Some(script) = st.project.scripts.get(index) else { return String::new() };
    if !model::is_valid_name(&script.name) {
        "lowercase letters, numbers and underscores".into()
    } else if st.project.scripts.iter().enumerate().any(|(i, other)| i != index && other.name == script.name) {
        "another script has this name".into()
    } else {
        String::new()
    }
}

pub fn push_detail(c: &ctx) {
    let Some(index) = c.sel.borrow().script else { return };
    let Some(script) = c.st.borrow().project.scripts.get(index).cloned() else { return };
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_sc_name(script.name.as_str().into());
    bridge.set_sc_name_error(problems(c, index).into());
    bridge.set_sc_role_index(if script.role == script_role::command { 1 } else { 0 });
    bridge.set_sc_role(script.role.label().into());
    bridge.set_sc_source(script.source.as_str().into());
    bridge.set_sc_usage(usage(script.role, &script.name).into());
}

fn select(c: &ctx, index: Option<usize>) {
    c.sel.borrow_mut().script = index;
    c.ui().global::<bridge>().set_selected_script(index.map(|i| i as i32).unwrap_or(-1));
    push_detail(c);
    crate::code_tab::sync(c);
}

fn refresh_row(c: &ctx, index: usize) {
    let new_row = c.st.borrow().project.scripts.get(index).map(row);
    if let Some(new_row) = new_row {
        c.models.scripts.set_row_data(index, new_row);
    }
}

/// a script from a file on disk: name from the file, role guessed from the code
pub fn from_file(path: &Path, taken: &[&str]) -> Result<script, String> {
    let source = std::fs::read_to_string(path).map_err(|error| format!("couldn't read {}: {error}", path.display()))?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("script");
    let role = if source.contains("define_command") { script_role::command } else { script_role::module };
    Ok(script { name: model::unique_name(&model::to_name(stem), taken), role, source })
}

fn add(c: &ctx, script: script) -> usize {
    let index = {
        let mut st = c.st.borrow_mut();
        st.project.scripts.push(script);
        st.project.scripts.len() - 1
    };
    push_list(c);
    select(c, Some(index));
    editor::push_script_names(c);
    c.dirty();
    index
}

pub fn wire(c: &ctx) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();

    bridge.on_select_script({
        let c = c.clone();
        move |i| select(&c, usize::try_from(i).ok())
    });

    bridge.on_new_script({
        let c = c.clone();
        move || {
            let name = {
                let st = c.st.borrow();
                let taken: Vec<&str> = st.project.scripts.iter().map(|s| s.name.as_str()).collect();
                model::unique_name("my_module", &taken)
            };
            add(&c, script { name, role: script_role::module, source: module_template.into() });
        }
    });

    bridge.on_import_script({
        let c = c.clone();
        move || {
            let Some(paths) = rfd::FileDialog::new().add_filter("javascript", &["js", "mjs", "cjs", "ts"]).pick_files() else {
                return;
            };
            for path in paths {
                let result = {
                    let st = c.st.borrow();
                    let taken: Vec<&str> = st.project.scripts.iter().map(|s| s.name.as_str()).collect();
                    from_file(&path, &taken)
                };
                match result {
                    Ok(script) => {
                        add(&c, script);
                    }
                    Err(error) => crate::home::show_error(&error),
                }
            }
        }
    });

    bridge.on_delete_script({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().script else { return };
            let name = c.st.borrow().project.scripts[index].name.clone();
            let confirmed = rfd::MessageDialog::new()
                .set_title("delete script")
                .set_description(format!("delete {name}.js? actions that call it will stop working."))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes;
            if !confirmed {
                return;
            }
            let len = {
                let mut st = c.st.borrow_mut();
                st.project.scripts.remove(index);
                st.project.scripts.len()
            };
            let next = if len == 0 { None } else { Some(index.min(len - 1)) };
            push_list(&c);
            select(&c, next);
            editor::push_script_names(&c);
            c.dirty();
        }
    });

    bridge.on_script_name_edited({
        let c = c.clone();
        move |value| {
            let Some(index) = c.sel.borrow().script else { return };
            let old = std::mem::replace(&mut c.st.borrow_mut().project.scripts[index].name, value.to_string());
            // keep actions and commands that used the old name working
            rename_references(&mut c.st.borrow_mut().project, &old, &value);
            let ui = c.ui();
            let bridge = ui.global::<bridge>();
            bridge.set_sc_name(value.clone());
            bridge.set_sc_name_error(problems(&c, index).into());
            refresh_row(&c, index);
            editor::push_script_names(&c);
            crate::code_tab::sync(&c);
            c.dirty();
        }
    });

    bridge.on_script_role_changed({
        let c = c.clone();
        move |role_index| {
            let Some(index) = c.sel.borrow().script else { return };
            let role = if role_index == 1 { script_role::command } else { script_role::module };
            if c.st.borrow().project.scripts.get(index).map(|s| s.role) == Some(role) {
                return;
            }
            c.st.borrow_mut().project.scripts[index].role = role;
            push_detail(&c);
            refresh_row(&c, index);
            editor::push_script_names(&c);
            c.dirty();
        }
    });

    bridge.on_script_source_edited({
        let c = c.clone();
        move |value| {
            let Some(index) = c.sel.borrow().script else { return };
            c.st.borrow_mut().project.scripts[index].source = value.to_string();
            refresh_row(&c, index);
            c.dirty();
        }
    });
}

fn rename_references(project: &mut model::project, old: &str, new: &str) {
    if old == new {
        return;
    }
    let fix = |fields: &mut std::collections::BTreeMap<String, String>, kind: &str| {
        if kind == "run_script" && fields.get("script").map(String::as_str) == Some(old) {
            fields.insert("script".into(), new.to_string());
        }
    };
    for command in &mut project.commands {
        if command.script == old {
            command.script = new.to_string();
        }
        for action in &mut command.actions {
            fix(&mut action.fields, &action.kind);
        }
        for node in &mut command.graph.nodes {
            fix(&mut node.fields, &node.kind);
        }
    }
    for event in &mut project.events {
        for action in &mut event.actions {
            fix(&mut action.fields, &action.kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_guess_the_role() {
        let dir = std::env::temp_dir().join(format!("sol_ui_scripts_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let module = dir.join("My Helpers.js");
        let command = dir.join("echo.js");
        std::fs::write(&module, module_template).unwrap();
        std::fs::write(&command, command_template).unwrap();
        let a = from_file(&module, &[]).unwrap();
        assert_eq!((a.name.as_str(), a.role), ("my_helpers", script_role::module));
        let b = from_file(&command, &["echo"]).unwrap();
        assert_eq!((b.name.as_str(), b.role), ("echo_2", script_role::command));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn renaming_updates_references() {
        let mut project = crate::sample::example_project();
        rename_references(&mut project, "dice", "dice_tools");
        assert!(project.commands.iter().any(|c| c.script == "dice_tools"));
    }
}
