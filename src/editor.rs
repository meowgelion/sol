// shared plumbing: the context handed to every page, the models slint shows,
// and the action list / properties / palette logic used by several pages.

use crate::catalog::{self, field_kind, where_allowed};
use crate::model::{action, script_role};
use crate::state::{self, shared};
use crate::{
    action_row, app_window, bridge, command_row, event_row, field_row, link_view, node_view, option_row, palette_row, script_row,
};
use slint::{Color, ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::collections::BTreeMap;
use std::rc::Rc;

/// every model the ui shows. created once; rust updates them in place so
/// text boxes keep their focus while you type.
pub struct models {
    pub commands: Rc<VecModel<command_row>>,
    pub options: Rc<VecModel<option_row>>,
    pub actions: Rc<VecModel<action_row>>,
    pub fields: Rc<VecModel<field_row>>,
    pub palette: Rc<VecModel<palette_row>>,
    pub events: Rc<VecModel<event_row>>,
    pub script_names: Rc<VecModel<SharedString>>,
    pub nodes: Rc<VecModel<node_view>>,
    pub links: Rc<VecModel<link_view>>,
    pub scripts: Rc<VecModel<script_row>>,
}

impl models {
    pub fn new() -> Self {
        Self {
            commands: Rc::new(VecModel::default()),
            options: Rc::new(VecModel::default()),
            actions: Rc::new(VecModel::default()),
            fields: Rc::new(VecModel::default()),
            palette: Rc::new(VecModel::default()),
            events: Rc::new(VecModel::default()),
            script_names: Rc::new(VecModel::default()),
            nodes: Rc::new(VecModel::default()),
            links: Rc::new(VecModel::default()),
            scripts: Rc::new(VecModel::default()),
        }
    }

    pub fn attach(&self, ui: &app_window) {
        let bridge = ui.global::<bridge>();
        bridge.set_commands(ModelRc::from(self.commands.clone()));
        bridge.set_options(ModelRc::from(self.options.clone()));
        bridge.set_actions(ModelRc::from(self.actions.clone()));
        bridge.set_fields(ModelRc::from(self.fields.clone()));
        bridge.set_palette(ModelRc::from(self.palette.clone()));
        bridge.set_events(ModelRc::from(self.events.clone()));
        bridge.set_script_names(ModelRc::from(self.script_names.clone()));
        bridge.set_nodes(ModelRc::from(self.nodes.clone()));
        bridge.set_links(ModelRc::from(self.links.clone()));
        bridge.set_scripts(ModelRc::from(self.scripts.clone()));
    }
}

/// what the user is looking at / editing right now
#[derive(Default)]
pub struct selection {
    pub page: String,
    pub command: Option<usize>,
    pub event: Option<usize>,
    pub action: Option<usize>,
    /// index into the graph's nodes
    pub node: Option<usize>,
    pub script: Option<usize>,
}

#[derive(Clone)]
pub struct ctx {
    pub ui: slint::Weak<app_window>,
    pub st: shared,
    pub models: Rc<models>,
    pub sel: Rc<std::cell::RefCell<selection>>,
}

impl ctx {
    pub fn ui(&self) -> app_window {
        self.ui.unwrap()
    }

    pub fn dirty(&self) {
        state::mark_dirty(&self.ui(), &self.st);
    }
}

pub fn tint(hex: u32) -> Color {
    Color::from_rgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub fn strings(items: impl IntoIterator<Item = impl Into<SharedString>>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.into_iter().map(Into::into).collect::<Vec<_>>()))
}

pub fn action_row_for(kind: &str, fields: &BTreeMap<String, String>) -> action_row {
    let spec = catalog::action_spec(kind);
    action_row {
        kind: kind.into(),
        label: spec.map(|s| s.label).unwrap_or(kind).into(),
        summary: catalog::summary(kind, fields).into(),
        category: spec.map(|s| s.category).unwrap_or("utility").into(),
        tint: tint(catalog::category_color(spec.map(|s| s.category).unwrap_or("utility"))),
    }
}

pub fn module_script_names(c: &ctx) -> Vec<String> {
    c.st.borrow().project.scripts.iter().filter(|s| s.role == script_role::module).map(|s| s.name.clone()).collect()
}

/// build the properties panel rows for an action (or node) of `kind`
pub fn field_rows(c: &ctx, kind: &str, values: &BTreeMap<String, String>) -> Vec<field_row> {
    let Some(spec) = catalog::action_spec(kind) else { return Vec::new() };
    let scripts = module_script_names(c);
    spec.fields
        .iter()
        .map(|field| {
            let (kind_name, choices): (&str, Vec<String>) = match field.kind {
                field_kind::text => ("text", vec![]),
                field_kind::multiline => ("multiline", vec![]),
                field_kind::code => ("code", vec![]),
                field_kind::toggle => ("toggle", vec![]),
                field_kind::choice(options) => ("choice", options.iter().map(|o| o.to_string()).collect()),
                field_kind::script => ("script", scripts.clone()),
            };
            let value = values.get(field.key).cloned().unwrap_or_else(|| field.default.to_string());
            let index = choices.iter().position(|choice| *choice == value).map(|i| i as i32).unwrap_or(-1);
            field_row {
                key: field.key.into(),
                label: field.label.into(),
                value: value.into(),
                kind: kind_name.into(),
                hint: field.hint.into(),
                choices: strings(choices),
                index,
            }
        })
        .collect()
}

pub fn set_fields(c: &ctx, kind: &str, values: &BTreeMap<String, String>) {
    c.models.fields.set_vec(field_rows(c, kind, values));
    let spec = catalog::action_spec(kind);
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_fields_title(spec.map(|s| s.label).unwrap_or("").into());
    bridge.set_fields_description(spec.map(|s| s.description).unwrap_or("").into());
}

pub fn clear_fields(c: &ctx) {
    c.models.fields.set_vec(Vec::new());
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_fields_title("".into());
    bridge.set_fields_description("".into());
}

// ---------------------------------------------------------------------------
// the action list being edited depends on the page
// ---------------------------------------------------------------------------

fn with_list<r>(c: &ctx, f: impl FnOnce(&mut Vec<action>) -> r) -> Option<r> {
    let sel = c.sel.borrow();
    let mut st = c.st.borrow_mut();
    let list = match sel.page.as_str() {
        "commands" => sel.command.and_then(|i| st.project.commands.get_mut(i)).map(|command| &mut command.actions),
        "events" => sel.event.and_then(|i| st.project.events.get_mut(i)).map(|event| &mut event.actions),
        _ => None,
    }?;
    Some(f(list))
}

pub fn push_actions(c: &ctx) {
    let rows: Vec<action_row> =
        with_list(c, |list| list.iter().map(|a| action_row_for(&a.kind, &a.fields)).collect()).unwrap_or_default();
    c.models.actions.set_vec(rows);
    let selected = c.sel.borrow().action;
    c.ui().global::<bridge>().set_selected_action(selected.map(|i| i as i32).unwrap_or(-1));
    match selected.and_then(|i| with_list(c, |list| list.get(i).cloned()).flatten()) {
        Some(action) => set_fields(c, &action.kind, &action.fields),
        None => clear_fields(c),
    }
}

fn select_action(c: &ctx, index: Option<usize>) {
    c.sel.borrow_mut().action = index;
    push_actions(c);
}

/// called after any change to an action list, so pages can refresh extras (code preview, counts)
pub type on_change = Rc<dyn Fn(&ctx)>;
/// the graph page adds nodes instead of actions
pub type on_add_node = Rc<dyn Fn(&ctx, &str)>;
/// the graph page edits node fields instead of action fields
pub type on_node_field = Rc<dyn Fn(&ctx, usize, String)>;

pub fn wire(c: &ctx, after_change: on_change, add_node: on_add_node, node_field_edited: on_node_field) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();

    bridge.on_select_action({
        let c = c.clone();
        move |i| select_action(&c, usize::try_from(i).ok())
    });

    bridge.on_add_action({
        let (c, after_change) = (c.clone(), after_change.clone());
        move |kind| {
            if c.sel.borrow().page == "graph" {
                add_node(&c, &kind);
                return;
            }
            let selected = c.sel.borrow().action;
            let inserted = with_list(&c, |list| {
                let at = selected.map(|i| i + 1).unwrap_or(list.len()).min(list.len());
                list.insert(at, catalog::new_action(&kind));
                at
            });
            if let Some(at) = inserted {
                select_action(&c, Some(at));
                c.dirty();
                after_change(&c);
            }
        }
    });

    bridge.on_delete_action({
        let (c, after_change) = (c.clone(), after_change.clone());
        move |i| {
            let i = i as usize;
            let removed = with_list(&c, |list| (i < list.len()).then(|| list.remove(i))).flatten();
            if removed.is_some() {
                let len = with_list(&c, |list| list.len()).unwrap_or(0);
                let next = if len == 0 { None } else { Some(i.min(len - 1)) };
                select_action(&c, next);
                c.dirty();
                after_change(&c);
            }
        }
    });

    bridge.on_duplicate_action({
        let (c, after_change) = (c.clone(), after_change.clone());
        move |i| {
            let i = i as usize;
            let done = with_list(&c, |list| list.get(i).cloned().map(|copy| list.insert(i + 1, copy)).is_some());
            if done == Some(true) {
                select_action(&c, Some(i + 1));
                c.dirty();
                after_change(&c);
            }
        }
    });

    bridge.on_move_action({
        let (c, after_change) = (c.clone(), after_change.clone());
        move |i, delta| {
            let from = i as usize;
            let moved = with_list(&c, |list| {
                let to = from as i64 + delta as i64;
                if to < 0 || to as usize >= list.len() {
                    return None;
                }
                list.swap(from, to as usize);
                Some(to as usize)
            })
            .flatten();
            if let Some(to) = moved {
                select_action(&c, Some(to));
                c.dirty();
                after_change(&c);
            }
        }
    });

    bridge.on_field_edited({
        let (c, after_change) = (c.clone(), after_change.clone());
        move |i, value| {
            let i = i as usize;
            let value = value.to_string();
            if c.sel.borrow().page == "graph" {
                node_field_edited(&c, i, value);
                return;
            }
            let Some(at) = c.sel.borrow().action else { return };
            let row = with_list(&c, |list| {
                let action = list.get_mut(at)?;
                let key = catalog::action_spec(&action.kind)?.fields.get(i)?.key;
                action.fields.insert(key.to_string(), value.clone());
                Some(action_row_for(&action.kind, &action.fields))
            })
            .flatten();
            if let Some(row) = row {
                if at < c.models.actions.row_count() {
                    c.models.actions.set_row_data(at, row);
                }
                // keep the field model's value in sync without rebuilding it (that would steal focus)
                if let Some(mut field) = c.models.fields.row_data(i) {
                    field.value = value.into();
                    c.models.fields.set_row_data(i, field);
                }
                c.dirty();
                after_change(&c);
            }
        }
    });

    bridge.on_palette_search({
        let c = c.clone();
        move |query| push_palette(&c, &query)
    });
}

pub fn push_palette(c: &ctx, query: &str) {
    let page = c.sel.borrow().page.clone();
    let query = query.trim().to_lowercase();
    let mut rows = Vec::new();
    for category in catalog::categories {
        let matches: Vec<_> = catalog::actions
            .iter()
            .filter(|spec| spec.category == category)
            .filter(|spec| match spec.allowed {
                where_allowed::anywhere => true,
                where_allowed::graph_only => page == "graph",
                where_allowed::commands_only => page != "events",
            })
            .filter(|spec| {
                query.is_empty()
                    || spec.label.contains(&query)
                    || spec.kind.contains(&query)
                    || spec.description.contains(&query)
                    || spec.category.contains(&query)
            })
            .collect();
        if matches.is_empty() {
            continue;
        }
        rows.push(palette_row { label: category.into(), header: true, ..Default::default() });
        for spec in matches {
            rows.push(palette_row {
                kind: spec.kind.into(),
                label: spec.label.into(),
                description: spec.description.into(),
                tint: tint(catalog::category_color(spec.category)),
                header: false,
            });
        }
    }
    c.models.palette.set_vec(rows);
}

pub fn push_script_names(c: &ctx) {
    c.models.script_names.set_vec(module_script_names(c).into_iter().map(SharedString::from).collect::<Vec<_>>());
}
