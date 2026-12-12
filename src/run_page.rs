// run page: pick or download a sol project, export into it, run npm.

use crate::editor::ctx;
use crate::runner::{self, process};
use crate::{app_window, bridge, export, log_line, model, theme};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

const sol_repo: &str = "https://github.com/meowgelion/sol";
const max_lines: usize = 3000;

#[derive(Clone, Copy)]
pub enum tone {
    normal,
    muted,
    good,
    warn,
    bad,
    app,
}

fn color_for(ui: &app_window, tone: tone) -> slint::Color {
    let theme = ui.global::<theme>();
    match tone {
        tone::normal => theme.get_text(),
        tone::muted => theme.get_text_secondary(),
        tone::good => theme.get_success(),
        tone::warn => theme.get_warning(),
        tone::bad => theme.get_danger(),
        tone::app => theme.get_accent(),
    }
}

/// guess how loud a line of npm / bot output is
fn tone_of(line: &str) -> tone {
    let lower = line.to_lowercase();
    if lower.contains(" error ") || lower.starts_with("error") || lower.contains("err!") || lower.contains("failed") {
        tone::bad
    } else if lower.contains(" warn ") || lower.starts_with("warn") {
        tone::warn
    } else if lower.contains("logged in as") || lower.contains("synced") {
        tone::good
    } else {
        tone::normal
    }
}

/// append to the console from any thread
pub fn log_from_anywhere(ui: slint::Weak<app_window>, text: String, tone: Option<tone>) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui.upgrade() {
            log(&ui, &text, tone.unwrap_or_else(|| tone_of(&text)));
        }
    });
}

pub fn log(ui: &app_window, text: &str, tone: tone) {
    let model = ui.global::<bridge>().get_console();
    let Some(lines) = model.as_any().downcast_ref::<VecModel<log_line>>() else { return };
    let tint = color_for(ui, tone);
    for part in text.split('\n') {
        lines.push(log_line { text: part.into(), tint });
    }
    while lines.row_count() > max_lines {
        lines.remove(0);
    }
}

#[derive(Default)]
pub struct run_state {
    pub process: Option<process>,
    /// typed but not written to .env yet
    pub pending_token: String,
}

fn folder(c: &ctx) -> Option<PathBuf> {
    let folder = c.st.borrow().project.sol_folder.clone();
    (!folder.trim().is_empty()).then(|| PathBuf::from(folder.trim()))
}

fn saved_token(folder: &Path) -> Option<String> {
    let env = std::fs::read_to_string(folder.join(".env")).ok()?;
    env.lines()
        .find_map(|line| line.trim().strip_prefix("discord_token="))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn token_saved(folder: &Path) -> bool {
    saved_token(folder).is_some()
}

/// "••••3f9a" — enough to recognise a token without showing it
pub fn token_hint(token: &str) -> String {
    let tail: String = token.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("••••{tail}")
}

pub fn push(c: &ctx) {
    let ui = c.ui();
    flush_pending_token(c);
    let bridge = ui.global::<bridge>();
    let project_folder = c.st.borrow().project.sol_folder.clone();
    bridge.set_sol_folder(project_folder.as_str().into());
    bridge.set_dev_guild_id(c.st.borrow().project.dev_guild_id.as_str().into());
    match folder(c) {
        None => {
            bridge.set_sol_folder_ok(false);
            bridge.set_sol_folder_state("pick the folder of a sol bot, or use \"get sol\" to download a fresh one.".into());
            bridge.set_token_saved(false);
            bridge.set_token_hint("".into());
        }
        Some(path) if export::is_sol_project(&path) => {
            let installed = path.join("node_modules").is_dir();
            bridge.set_sol_folder_ok(true);
            bridge.set_sol_folder_state(
                if installed { "✓ sol project found" } else { "✓ sol project found — packages aren't installed yet" }.into(),
            );
            let token = saved_token(&path);
            bridge.set_token_saved(token.is_some());
            bridge.set_token_hint(token.as_deref().map(token_hint).unwrap_or_default().into());
        }
        Some(_) => {
            bridge.set_sol_folder_ok(false);
            bridge.set_sol_folder_state("that folder isn't a sol project (no src/sol/index.ts).".into());
            bridge.set_token_saved(false);
        }
    }
}

thread_local! {
    static pending_slot: RefCell<Option<Rc<RefCell<run_state>>>> = const { RefCell::new(None) };
}

/// a token saved before there was a folder goes into .env as soon as there is one
fn flush_pending_token(c: &ctx) {
    let Some(run) = pending_slot.with(|slot| slot.borrow().clone()) else { return };
    let token = run.borrow().pending_token.clone();
    if token.is_empty() {
        return;
    }
    if let Some(path) = folder(c).filter(|path| export::is_sol_project(path))
        && export::write_env(&path, &[("discord_token", &token)]).is_ok()
    {
        run.borrow_mut().pending_token.clear();
        let ui = c.ui();
        let bridge = ui.global::<bridge>();
        bridge.set_token_input("".into());
        bridge.set_token_editing(false);
    }
}

fn set_state(ui: &app_window, running: bool, busy: bool, label: &str) {
    let bridge = ui.global::<bridge>();
    bridge.set_running(running);
    bridge.set_busy(busy);
    bridge.set_run_state(label.into());
}

/// write .env and generated code. false if something stopped it
fn do_export(c: &ctx, run: &Rc<RefCell<run_state>>) -> bool {
    let ui = c.ui();
    let Some(path) = folder(c) else { return false };
    let token = std::mem::take(&mut run.borrow_mut().pending_token);
    let guild = c.st.borrow().project.dev_guild_id.trim().to_string();
    let mut env: Vec<(&str, &str)> = vec![("dev_guild_id", guild.as_str())];
    if !token.trim().is_empty() {
        env.push(("discord_token", token.trim()));
    }
    if let Err(error) = export::write_env(&path, &env) {
        log(&ui, &format!("› {error}"), tone::bad);
        return false;
    }
    let result = export::export(&c.st.borrow().project, &path);
    match result {
        Ok(lines) => {
            log(&ui, &format!("› exported to {}", path.display()), tone::app);
            crate::state::set_status(&ui, "exported");
            for line in lines {
                log(&ui, &format!("  {line}"), tone::muted);
            }
            push(c);
            true
        }
        Err(problems) => {
            log(&ui, "› export stopped — fix these first:", tone::bad);
            for problem in problems {
                log(&ui, &format!("  • {problem}"), tone::bad);
            }
            false
        }
    }
}

/// run a program in the sol folder; `then` runs on the ui thread if it exits with 0
#[allow(clippy::too_many_arguments)]
fn run_tool(
    c: &ctx,
    run: &Rc<RefCell<run_state>>,
    program: &str,
    args: &[&str],
    cwd: &Path,
    label: &str,
    is_bot: bool,
    then: Option<continuation>,
) {
    let ui = c.ui();
    log(&ui, &format!("› {} {}", program, args.join(" ")), tone::app);
    set_state(&ui, is_bot, !is_bot, label);
    let weak = ui.as_weak();
    let line_ui = weak.clone();
    // `then` isn't Send, so park it on the ui thread and look it up when the process exits
    let then_id = stash(then);
    let program_name = program.to_string();
    let result = runner::spawn(
        program,
        args,
        cwd,
        Arc::new(move |line| log_from_anywhere(line_ui.clone(), line, None)),
        Arc::new(move |code| {
            let weak = weak.clone();
            let program_name = program_name.clone();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(ui) = weak.upgrade() else { return };
                set_state(&ui, false, false, "stopped");
                let ok = code == Some(0);
                let message = match code {
                    Some(0) => format!("› {program_name} finished"),
                    Some(code) => format!("› {program_name} exited with code {code}"),
                    None => format!("› {program_name} stopped"),
                };
                log(&ui, &message, if ok { tone::good } else { tone::warn });
                // always take it so it doesn't linger, but only run it on success
                let then = take_continuation(then_id);
                if let (true, Some(then)) = (ok, then) {
                    then();
                }
                ui.global::<bridge>().invoke_page_changed("run".into());
            });
        }),
    );
    match result {
        Ok(process) => run.borrow_mut().process = Some(process),
        Err(error) => {
            log(&ui, &format!("› {error}"), tone::bad);
            set_state(&ui, false, false, "stopped");
            take_continuation(then_id);
        }
    }
}

type continuation = Box<dyn FnOnce()>;

thread_local! {
    static continuations: RefCell<Vec<(u64, continuation)>> = RefCell::new(Vec::new());
    static next_continuation: RefCell<u64> = const { RefCell::new(0) };
}

fn stash(then: Option<continuation>) -> u64 {
    let id = next_continuation.with(|next| {
        let mut next = next.borrow_mut();
        *next += 1;
        *next
    });
    if let Some(then) = then {
        continuations.with(|list| list.borrow_mut().push((id, then)));
    }
    id
}

fn take_continuation(id: u64) -> Option<continuation> {
    continuations.with(|list| {
        let mut list = list.borrow_mut();
        let at = list.iter().position(|(other, _)| *other == id)?;
        Some(list.remove(at).1)
    })
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| item.to_string()).collect()
}

/// run commands one after another, stopping at the first failure
fn run_steps(
    c: &ctx,
    run: &Rc<RefCell<run_state>>,
    mut steps: Vec<(String, Vec<String>, PathBuf)>,
    label: &'static str,
    done: continuation,
) {
    if steps.is_empty() {
        done();
        return;
    }
    let (program, step_args, cwd) = steps.remove(0);
    let (c2, run2) = (c.clone(), run.clone());
    let step_args: Vec<&str> = step_args.iter().map(String::as_str).collect();
    run_tool(c, run, &program, &step_args, &cwd, label, false, Some(Box::new(move || run_steps(&c2, &run2, steps, label, done))));
}

fn install_then(c: &ctx, run: &Rc<RefCell<run_state>>, then: Option<continuation>) {
    let Some(path) = folder(c) else { return };
    run_tool(c, run, "npm", &["install"], &path, "installing", false, then);
}

fn start(c: &ctx, run: &Rc<RefCell<run_state>>) {
    let Some(path) = folder(c) else { return };
    if !token_saved(&path) && run.borrow().pending_token.trim().is_empty() {
        log(&c.ui(), "› paste your bot token first (discord developer portal > your app > bot > reset token)", tone::warn);
        return;
    }
    if !do_export(c, run) {
        return;
    }
    if !path.join("node_modules").is_dir() {
        let (c2, run2) = (c.clone(), run.clone());
        install_then(c, run, Some(Box::new(move || start(&c2, &run2))));
        return;
    }
    run_tool(c, run, "npm", &["run", "dev"], &path, "running", true, None);
}

pub fn wire(c: &ctx) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_console(ModelRc::new(VecModel::<log_line>::default()));
    let run = Rc::new(RefCell::new(run_state::default()));
    pending_slot.with(|slot| *slot.borrow_mut() = Some(run.clone()));

    bridge.on_pick_sol_folder({
        let c = c.clone();
        move || {
            if let Some(path) = rfd::FileDialog::new().set_title("pick your sol bot's folder").pick_folder() {
                c.st.borrow_mut().project.sol_folder = path.display().to_string();
                push(&c);
                c.dirty();
            }
        }
    });

    bridge.on_sol_folder_edited({
        let c = c.clone();
        move |value| {
            c.st.borrow_mut().project.sol_folder = value.to_string();
            push(&c);
            c.ui().global::<bridge>().set_sol_folder(value);
            c.dirty();
        }
    });

    bridge.on_get_sol({
        let (c, run) = (c.clone(), run.clone());
        move || {
            let Some(parent) = rfd::FileDialog::new().set_title("where should the new bot go?").pick_folder() else { return };
            let name = model::to_name(&c.st.borrow().project.name);
            let target = parent.join(&name);
            if target.exists() && std::fs::read_dir(&target).map(|mut entries| entries.next().is_some()).unwrap_or(true) {
                log(&c.ui(), &format!("› {} already exists and isn't empty", target.display()), tone::bad);
                return;
            }
            let target_text = target.display().to_string();
            // sol is a sha-256 repository, which some git versions can't `git clone`
            // from github; init + fetch works everywhere
            let steps: Vec<(String, Vec<String>, PathBuf)> = vec![
                ("git".into(), args(&["init", "-q", "--object-format=sha256", &target_text]), parent.clone()),
                ("git".into(), args(&["remote", "add", "origin", sol_repo]), target.clone()),
                ("git".into(), args(&["fetch", "--depth", "1", "origin", "main"]), target.clone()),
                ("git".into(), args(&["checkout", "-q", "-B", "main", "FETCH_HEAD"]), target.clone()),
            ];
            let (c2, run2) = (c.clone(), run.clone());
            run_steps(
                &c,
                &run,
                steps,
                "downloading",
                Box::new(move || {
                    c2.st.borrow_mut().project.sol_folder = target_text;
                    push(&c2);
                    c2.dirty();
                    install_then(&c2, &run2, None);
                }),
            );
        }
    });

    bridge.on_save_token({
        let (c, run) = (c.clone(), run.clone());
        move |value| {
            let token = value.trim().to_string();
            if token.is_empty() {
                return;
            }
            let ui = c.ui();
            let bridge = ui.global::<bridge>();
            match folder(&c).filter(|path| export::is_sol_project(path)) {
                Some(path) => match export::write_env(&path, &[("discord_token", &token)]) {
                    Ok(()) => {
                        run.borrow_mut().pending_token.clear();
                        bridge.set_token_input("".into());
                        bridge.set_token_editing(false);
                        push(&c);
                        crate::state::set_status(&ui, "token saved to .env");
                    }
                    Err(error) => log(&ui, &format!("› {error}"), tone::bad),
                },
                None => {
                    // no sol folder yet: hold on to it and write it once there is one
                    run.borrow_mut().pending_token = token;
                    crate::state::set_status(&ui, "pick a sol folder and the token will be saved there");
                }
            }
        }
    });

    bridge.on_remove_token({
        let c = c.clone();
        move || {
            let Some(path) = folder(&c) else { return };
            match export::write_env(&path, &[("discord_token", "")]) {
                Ok(()) => {
                    push(&c);
                    crate::state::set_status(&c.ui(), "token removed from .env");
                }
                Err(error) => log(&c.ui(), &format!("› {error}"), tone::bad),
            }
        }
    });

    bridge.on_dev_guild_edited({
        let c = c.clone();
        move |value| {
            c.st.borrow_mut().project.dev_guild_id = value.to_string();
            c.dirty();
        }
    });

    bridge.on_export_project({
        let (c, run) = (c.clone(), run.clone());
        move || {
            do_export(&c, &run);
        }
    });

    bridge.on_install_packages({
        let (c, run) = (c.clone(), run.clone());
        move || install_then(&c, &run, None)
    });

    bridge.on_start_bot({
        let (c, run) = (c.clone(), run.clone());
        move || start(&c, &run)
    });

    bridge.on_stop_bot({
        let run = run.clone();
        move || {
            if let Some(process) = run.borrow_mut().process.take() {
                process.stop();
            }
        }
    });

    bridge.on_clear_console({
        let c = c.clone();
        move || {
            let model = c.ui().global::<bridge>().get_console();
            if let Some(lines) = model.as_any().downcast_ref::<VecModel<log_line>>() {
                lines.clear();
            }
        }
    });

    // stop the bot when the window closes
    ui.window().on_close_requested({
        let run = run.clone();
        move || {
            if let Some(process) = run.borrow_mut().process.take() {
                process.stop();
            }
            slint::CloseRequestResponse::HideWindow
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_hints_show_the_end() {
        assert_eq!(token_hint("abcdef123"), "••••f123");
        assert_eq!(token_hint("ab"), "••••ab");
    }
}
