// app state shared by every page: the open project, where it's saved,
// whether it has unsaved changes, plus helpers to push it into the ui.

use crate::config::{self, app_config};
use crate::model::{self, project};
use crate::{app_window, bridge};
use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub struct state {
    pub project: project,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    pub config: app_config,
}

pub type shared = Rc<RefCell<state>>;

impl state {
    pub fn new(config: app_config) -> Self {
        Self { project: project::default(), path: None, dirty: false, config }
    }
}

/// refresh the project-level properties (names, counts, dirty flag)
pub fn push_project(ui: &app_window, st: &shared) {
    let st = st.borrow();
    let bridge = ui.global::<bridge>();
    let project = &st.project;
    bridge.set_project_name(project.name.as_str().into());
    bridge.set_project_description(project.description.as_str().into());
    bridge.set_project_path(st.path.as_ref().map(|path| path.display().to_string()).unwrap_or_default().into());
    bridge.set_command_count(project.commands.len() as i32);
    bridge.set_event_count(project.events.len() as i32);
    bridge.set_node_count(project.commands.iter().map(|command| command.graph.nodes.len()).sum::<usize>() as i32);
    bridge.set_script_count(project.scripts.len() as i32);
    bridge.set_dirty(st.dirty);
}

pub fn mark_dirty(ui: &app_window, st: &shared) {
    st.borrow_mut().dirty = true;
    push_project(ui, st);
}

/// show a short message in the toast at the bottom of the navigation pane
pub fn set_status(ui: &app_window, text: impl Into<String>) {
    let bridge = ui.global::<bridge>();
    bridge.set_status(text.into().into());
    bridge.set_status_seq(bridge.get_status_seq() + 1);
}

/// ask before throwing away unsaved work. true = ok to continue
pub fn confirm_discard(st: &shared) -> bool {
    if !st.borrow().dirty {
        return true;
    }
    rfd::MessageDialog::new()
        .set_title("unsaved changes")
        .set_description("your project has unsaved changes. discard them?")
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_level(rfd::MessageLevel::Warning)
        .show()
        == rfd::MessageDialogResult::Yes
}

fn project_filter(dialog: rfd::FileDialog) -> rfd::FileDialog {
    dialog.add_filter("sol ui project", &[model::file_extension])
}

pub fn save_to(st: &shared, path: PathBuf) -> Result<(), String> {
    let mut st = st.borrow_mut();
    model::save(&path, &st.project)?;
    st.path = Some(path.clone());
    st.dirty = false;
    st.config.last_project = Some(path.display().to_string());
    config::save(&st.config);
    Ok(())
}

pub fn pick_save_path(st: &shared) -> Option<PathBuf> {
    let name = model::to_name(&st.borrow().project.name);
    project_filter(rfd::FileDialog::new())
        .set_file_name(format!("{name}.{}", model::file_extension))
        .save_file()
        .map(|path| if path.extension().is_none() { path.with_extension(model::file_extension) } else { path })
}

pub fn pick_open_path() -> Option<PathBuf> {
    project_filter(rfd::FileDialog::new()).pick_file()
}

pub fn open(st: &shared, path: PathBuf) -> Result<(), String> {
    let project = model::load(&path)?;
    let mut st = st.borrow_mut();
    st.project = project;
    st.path = Some(path.clone());
    st.dirty = false;
    st.config.last_project = Some(path.display().to_string());
    config::save(&st.config);
    Ok(())
}
