// home page: project details and new / open / save.

use crate::model::project;
use crate::state::{self, shared};
use crate::{app_window, bridge};
use slint::ComponentHandle;

pub fn wire(ui: &app_window, st: &shared, reload_all: impl Fn() + Clone + 'static) {
    let bridge = ui.global::<bridge>();

    bridge.on_project_name_edited({
        let (ui, st) = (ui.as_weak(), st.clone());
        move |text| {
            st.borrow_mut().project.name = text.to_string();
            state::mark_dirty(&ui.unwrap(), &st);
        }
    });

    bridge.on_project_description_edited({
        let (ui, st) = (ui.as_weak(), st.clone());
        move |text| {
            st.borrow_mut().project.description = text.to_string();
            state::mark_dirty(&ui.unwrap(), &st);
        }
    });

    bridge.on_new_project({
        let (ui, st, reload_all) = (ui.as_weak(), st.clone(), reload_all.clone());
        move || {
            if !state::confirm_discard(&st) {
                return;
            }
            {
                let mut st = st.borrow_mut();
                st.project = project::default();
                st.path = None;
                st.dirty = false;
            }
            reload_all();
            state::set_status(&ui.unwrap(), "started a new project");
        }
    });

    bridge.on_open_project({
        let (ui, st, reload_all) = (ui.as_weak(), st.clone(), reload_all.clone());
        move || {
            if !state::confirm_discard(&st) {
                return;
            }
            let Some(path) = state::pick_open_path() else { return };
            match state::open(&st, path) {
                Ok(()) => {
                    reload_all();
                    state::set_status(&ui.unwrap(), "project opened");
                }
                Err(error) => show_error(&error),
            }
        }
    });

    bridge.on_open_example({
        let (ui, st, reload_all) = (ui.as_weak(), st.clone(), reload_all.clone());
        move || {
            if !state::confirm_discard(&st) {
                return;
            }
            {
                let mut st = st.borrow_mut();
                st.project = crate::sample::example_project();
                st.path = None;
                st.dirty = false;
            }
            reload_all();
            state::set_status(&ui.unwrap(), "opened the example project");
        }
    });

    bridge.on_save_project({
        let (ui, st) = (ui.as_weak(), st.clone());
        move || save(&ui.unwrap(), &st, false)
    });

    bridge.on_save_project_as({
        let (ui, st) = (ui.as_weak(), st.clone());
        move || save(&ui.unwrap(), &st, true)
    });
}

pub fn save(ui: &app_window, st: &shared, pick_new_path: bool) {
    let existing = st.borrow().path.clone();
    let path = match existing {
        Some(path) if !pick_new_path => path,
        _ => match state::pick_save_path(st) {
            Some(path) => path,
            None => return,
        },
    };
    match state::save_to(st, path) {
        Ok(()) => {
            state::push_project(ui, st);
            state::set_status(ui, "saved");
        }
        Err(error) => show_error(&error),
    }
}

pub fn show_error(message: &str) {
    rfd::MessageDialog::new()
        .set_title("sol ui")
        .set_description(message)
        .set_level(rfd::MessageLevel::Error)
        .show();
}
