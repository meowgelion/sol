// events page: handlers that run actions when discord events fire.

use crate::catalog;
use crate::editor::{self, ctx, strings};
use crate::model::event_handler;
use crate::{bridge, event_row};
use slint::{ComponentHandle, Model};

fn row(event: &event_handler) -> event_row {
    let spec = catalog::event_spec(&event.event);
    let detail = if event.filter.is_empty() {
        spec.map(|s| s.name).unwrap_or(&event.event).to_string()
    } else {
        format!("starts with \"{}\"", event.filter)
    };
    event_row {
        label: spec.map(|s| s.label).unwrap_or(&event.event).into(),
        detail: detail.into(),
        count: event.actions.len() as i32,
    }
}

pub fn push_list(c: &ctx) {
    let rows: Vec<_> = c.st.borrow().project.events.iter().map(row).collect();
    c.models.events.set_vec(rows);
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_selected_event(c.sel.borrow().event.map(|i| i as i32).unwrap_or(-1));
    bridge.set_event_choices(strings(catalog::events.iter().map(|e| e.label)));
}

pub fn push_detail(c: &ctx) {
    let Some(index) = c.sel.borrow().event else { return };
    let Some(event) = c.st.borrow().project.events.get(index).cloned() else { return };
    let spec = catalog::event_spec(&event.event);
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_ev_label(spec.map(|s| s.label).unwrap_or(&event.event).into());
    bridge.set_ev_index(catalog::events.iter().position(|e| e.name == event.event).map(|i| i as i32).unwrap_or(-1));
    let mut description = spec.map(|s| s.description).unwrap_or("").to_string();
    if let Some(spec) = spec.filter(|s| !s.intents.is_empty()) {
        description.push_str(&format!(". needs the {} intent(s), which export turns on for you", spec.intents.join(" + ")));
    }
    bridge.set_ev_description(description.into());
    bridge.set_ev_filter(event.filter.as_str().into());
    bridge.set_ev_has_filter(spec.is_some_and(|s| s.has_filter));
}

fn refresh_row(c: &ctx) {
    let Some(index) = c.sel.borrow().event else { return };
    let new_row = c.st.borrow().project.events.get(index).map(row);
    if let Some(new_row) = new_row {
        c.models.events.set_row_data(index, new_row);
    }
}

fn select(c: &ctx, index: Option<usize>) {
    {
        let mut sel = c.sel.borrow_mut();
        sel.event = index;
        sel.action = None;
    }
    c.ui().global::<bridge>().set_selected_event(index.map(|i| i as i32).unwrap_or(-1));
    push_detail(c);
    editor::push_actions(c);
}

pub fn wire(c: &ctx) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();

    bridge.on_select_event({
        let c = c.clone();
        move |i| select(&c, usize::try_from(i).ok())
    });

    bridge.on_add_event({
        let c = c.clone();
        move || {
            let index = {
                let mut st = c.st.borrow_mut();
                st.project.events.push(event_handler {
                    event: "guild_member_add".into(),
                    filter: String::new(),
                    actions: vec![catalog::new_action("log")],
                });
                st.project.events.len() - 1
            };
            c.sel.borrow_mut().event = Some(index);
            push_list(&c);
            select(&c, Some(index));
            c.dirty();
        }
    });

    bridge.on_delete_event({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().event else { return };
            let len = {
                let mut st = c.st.borrow_mut();
                st.project.events.remove(index);
                st.project.events.len()
            };
            let next = if len == 0 { None } else { Some(index.min(len - 1)) };
            c.sel.borrow_mut().event = next;
            push_list(&c);
            select(&c, next);
            c.dirty();
        }
    });

    bridge.on_event_kind_changed({
        let c = c.clone();
        move |label| {
            let Some(spec) = catalog::event_by_label(&label) else { return };
            let Some(index) = c.sel.borrow().event else { return };
            {
                let mut st = c.st.borrow_mut();
                let event = &mut st.project.events[index];
                event.event = spec.name.to_string();
                if !spec.has_filter {
                    event.filter.clear();
                }
            }
            push_detail(&c);
            refresh_row(&c);
            c.dirty();
        }
    });

    bridge.on_event_filter_edited({
        let c = c.clone();
        move |value| {
            let Some(index) = c.sel.borrow().event else { return };
            c.st.borrow_mut().project.events[index].filter = value.to_string();
            refresh_row(&c);
            c.dirty();
        }
    });
}

/// keep the action count in the list up to date
pub fn after_action_change(c: &ctx) {
    if c.sel.borrow().page == "events" {
        refresh_row(c);
    }
}
