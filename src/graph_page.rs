// node graph page: keeps the canvas models in sync with the selected
// command's graph and handles adding, moving, wiring and deleting nodes.

use crate::catalog;
use crate::editor::{self, ctx, strings, tint};
use crate::graph::{self, has_input, output_count, output_labels};
use crate::model::{command, command_mode, graph_link, graph_node};
use crate::{bridge, link_view, node_view};
use slint::{ComponentHandle, Model};
use std::collections::{HashMap, VecDeque};

const node_width: f32 = 220.0;
const grid: f32 = 12.0;

fn node_height(kind: &str) -> f32 {
    if output_count(kind) > 1 { 104.0 } else { 80.0 }
}

fn view(node: &graph_node, command_name: &str) -> node_view {
    let labels = output_labels(&node.kind);
    let (title, summary, color) = if node.kind == "start" {
        ("start".to_string(), format!("when someone uses /{command_name}"), catalog::category_color("start"))
    } else {
        let spec = catalog::action_spec(&node.kind);
        (
            spec.map(|s| s.label).unwrap_or(&node.kind).to_string(),
            catalog::summary(&node.kind, &node.fields),
            catalog::category_color(spec.map(|s| s.category).unwrap_or("utility")),
        )
    };
    node_view {
        kind: node.kind.as_str().into(),
        title: title.into(),
        summary: summary.into(),
        x: node.x,
        y: node.y,
        tint: tint(color),
        has_input: has_input(&node.kind),
        outputs: output_count(&node.kind) as i32,
        label0: labels.first().copied().unwrap_or("").into(),
        label1: labels.get(1).copied().unwrap_or("").into(),
    }
}

fn with_command<r>(c: &ctx, f: impl FnOnce(&mut command) -> r) -> Option<r> {
    let index = c.sel.borrow().command?;
    let mut st = c.st.borrow_mut();
    st.project.commands.get_mut(index).map(f)
}

fn link_views(command: &command) -> Vec<link_view> {
    let index: HashMap<u32, usize> = command.graph.nodes.iter().enumerate().map(|(i, node)| (node.id, i)).collect();
    command
        .graph
        .links
        .iter()
        .filter_map(|link| {
            Some(link_view { from: *index.get(&link.from)? as i32, port: link.port as i32, to: *index.get(&link.to)? as i32 })
        })
        .collect()
}

/// rebuild the whole page from the project
pub fn push(c: &ctx) {
    {
        let st = c.st.borrow();
        let mut sel = c.sel.borrow_mut();
        if sel.command.is_none() && !st.project.commands.is_empty() {
            sel.command = Some(0);
        }
        if sel.command.is_some_and(|i| i >= st.project.commands.len()) {
            sel.command = None;
        }
    }
    let (names, selected) = {
        let st = c.st.borrow();
        // mark the ones that already are graphs
        let names: Vec<String> = st
            .project
            .commands
            .iter()
            .map(|command| {
                if command.mode == command_mode::graph {
                    format!("/{}  · graph", command.name)
                } else {
                    format!("/{}", command.name)
                }
            })
            .collect();
        (names, c.sel.borrow().command.and_then(|i| st.project.commands.get(i).cloned()))
    };
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    bridge.set_graph_commands(strings(names));
    bridge.set_graph_command_index(c.sel.borrow().command.map(|i| i as i32).unwrap_or(-1));
    bridge.set_connecting(false);

    match selected {
        Some(command) if command.mode == command_mode::graph => {
            bridge.set_graph_mode_ok(true);
            bridge.set_graph_command_name(command.name.as_str().into());
            c.models.nodes.set_vec(command.graph.nodes.iter().map(|node| view(node, &command.name)).collect::<Vec<_>>());
            c.models.links.set_vec(link_views(&command));
        }
        Some(command) => {
            bridge.set_graph_mode_ok(false);
            bridge.set_graph_command_name(command.name.as_str().into());
            c.models.nodes.set_vec(Vec::new());
            c.models.links.set_vec(Vec::new());
        }
        None => {
            bridge.set_graph_mode_ok(false);
            c.models.nodes.set_vec(Vec::new());
            c.models.links.set_vec(Vec::new());
        }
    }
    let node = c.sel.borrow().node;
    let node_count = c.models.nodes.row_count();
    select_node(c, node.filter(|&i| i < node_count));
}

fn push_links(c: &ctx) {
    if let Some(links) = with_command(c, |command| link_views(command)) {
        c.models.links.set_vec(links);
    }
}

fn refresh_node(c: &ctx, index: usize) {
    let row = with_command(c, |command| command.graph.nodes.get(index).map(|node| view(node, &command.name))).flatten();
    if let Some(row) = row {
        c.models.nodes.set_row_data(index, row);
    }
}

fn select_node(c: &ctx, index: Option<usize>) {
    c.sel.borrow_mut().node = index;
    c.ui().global::<bridge>().set_selected_node(index.map(|i| i as i32).unwrap_or(-1));
    let node = index.and_then(|i| with_command(c, |command| command.graph.nodes.get(i).cloned()).flatten());
    match node {
        Some(node) if node.kind != "start" => editor::set_fields(c, &node.kind, &node.fields),
        _ => editor::clear_fields(c),
    }
}

fn changed(c: &ctx) {
    c.dirty();
    crate::commands::update_preview(c);
}

/// add a node of `kind`, wired after the selected node if it has a free output
pub fn add_node(c: &ctx, kind: &str) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    let (pan_x, pan_y, zoom) = (bridge.get_pan_x(), bridge.get_pan_y(), bridge.get_zoom());
    // the visible area in canvas units
    let (canvas_w, canvas_h) = (bridge.get_canvas_width() / zoom, bridge.get_canvas_height() / zoom);
    let (pan_x, pan_y) = (pan_x / zoom, pan_y / zoom);
    let selected = c.sel.borrow().node;

    let new_index = with_command(c, |command| {
        let graph = &mut command.graph;
        let id = graph::next_id(graph);
        let after = selected.and_then(|i| graph.nodes.get(i).cloned());
        let free_port = after.as_ref().and_then(|node| {
            (0..output_count(&node.kind)).find(|port| !graph.links.iter().any(|l| l.from == node.id && l.port == *port))
        });
        let (x, y) = match (&after, free_port) {
            (Some(node), Some(port)) => (node.x + node_width + 60.0, node.y + port as f32 * 120.0),
            _ => {
                let jitter = (graph.nodes.len() % 5) as f32 * 24.0;
                (-pan_x + canvas_w / 2.0 - node_width / 2.0 + jitter, -pan_y + canvas_h / 2.0 - 40.0 + jitter)
            }
        };
        let mut node =
            graph_node { id, kind: kind.to_string(), x: snap(x), y: snap(y), fields: catalog::new_action(kind).fields };
        if node.kind == "start" {
            node.fields.clear();
        }
        graph.nodes.push(node);
        if let (Some(from), Some(port)) = (after, free_port) {
            graph.links.push(graph_link { from: from.id, port, to: id });
        }
        graph.nodes.len() - 1
    });
    if let Some(index) = new_index {
        push(c);
        select_node(c, Some(index));
        changed(c);
    }
}

fn snap(value: f32) -> f32 {
    (value / grid).round() * grid
}

pub fn node_field_edited(c: &ctx, field_index: usize, value: String) {
    let Some(node_index) = c.sel.borrow().node else { return };
    let updated = with_command(c, |command| {
        let node = command.graph.nodes.get_mut(node_index)?;
        let key = catalog::action_spec(&node.kind)?.fields.get(field_index)?.key;
        node.fields.insert(key.to_string(), value.clone());
        Some(())
    })
    .flatten();
    if updated.is_some() {
        refresh_node(c, node_index);
        if let Some(mut field) = c.models.fields.row_data(field_index) {
            field.value = value.into();
            c.models.fields.set_row_data(field_index, field);
        }
        changed(c);
    }
}

/// lay nodes out left to right by distance from start
fn tidy(command: &mut command) {
    let graph = &mut command.graph;
    let Some(start) = graph.nodes.iter().find(|node| node.kind == "start").map(|node| node.id) else { return };
    let mut depth: HashMap<u32, usize> = HashMap::from([(start, 0)]);
    let mut queue = VecDeque::from([start]);
    while let Some(id) = queue.pop_front() {
        let d = depth[&id];
        let mut next: Vec<&graph_link> = graph.links.iter().filter(|link| link.from == id).collect();
        next.sort_by_key(|link| link.port);
        for link in next {
            if let std::collections::hash_map::Entry::Vacant(slot) = depth.entry(link.to) {
                slot.insert(d + 1);
                queue.push_back(link.to);
            }
        }
    }
    let mut rows: HashMap<usize, f32> = HashMap::new();
    let mut stray_x = 60.0;
    let lowest = |rows: &HashMap<usize, f32>| rows.values().copied().fold(160.0_f32, f32::max);
    let order: Vec<u32> = {
        let mut ids: Vec<u32> = graph.nodes.iter().map(|node| node.id).collect();
        ids.sort_by_key(|id| (depth.get(id).copied().unwrap_or(usize::MAX), *id));
        ids
    };
    let mut stray_y = None;
    for id in order {
        let node = graph.nodes.iter_mut().find(|node| node.id == id).unwrap();
        match depth.get(&id) {
            Some(&d) => {
                let y = rows.get(&d).copied().unwrap_or(160.0);
                node.x = 60.0 + d as f32 * (node_width + 80.0);
                node.y = y;
                rows.insert(d, y + node_height(&node.kind) + 40.0);
            }
            None => {
                let y = *stray_y.get_or_insert_with(|| lowest(&rows) + 60.0);
                node.x = stray_x;
                node.y = y;
                stray_x += node_width + 40.0;
            }
        }
    }
}

/// turn a command's action list into a chain of nodes
pub fn convert_to_graph(command: &mut command) {
    let graph = &mut command.graph;
    graph::ensure_start(graph);
    if graph.nodes.len() == 1 && !command.actions.is_empty() {
        let mut previous = graph.nodes[0].id;
        for action in &command.actions {
            let id = graph::next_id(graph);
            graph.nodes.push(graph_node { id, kind: action.kind.clone(), x: 0.0, y: 0.0, fields: action.fields.clone() });
            graph.links.push(graph_link { from: previous, port: 0, to: id });
            previous = id;
        }
    }
    command.mode = command_mode::graph;
    tidy(command);
}

pub fn wire(c: &ctx) {
    let ui = c.ui();
    let bridge = ui.global::<bridge>();

    bridge.on_graph_select_command({
        let c = c.clone();
        move |i| {
            {
                let mut sel = c.sel.borrow_mut();
                sel.command = usize::try_from(i).ok();
                sel.node = None;
                sel.action = None;
            }
            push(&c);
            center_soon(&c);
        }
    });

    bridge.on_graph_convert({
        let c = c.clone();
        move || {
            with_command(&c, convert_to_graph);
            push(&c);
            center_soon(&c);
            changed(&c);
        }
    });

    bridge.on_select_node({
        let c = c.clone();
        move |i| select_node(&c, usize::try_from(i).ok())
    });

    bridge.on_node_moved({
        let c = c.clone();
        move |i, x, y| {
            let index = i as usize;
            let snapping = c.st.borrow().config.snap_to_grid;
            let (x, y) = if snapping { (snap(x), snap(y)) } else { (x, y) };
            let moved = with_command(&c, |command| {
                let node = command.graph.nodes.get_mut(index)?;
                let changed = node.x != x || node.y != y;
                node.x = x;
                node.y = y;
                Some(changed)
            })
            .flatten();
            if moved.is_some() {
                refresh_node(&c, index);
                c.dirty();
            }
        }
    });

    bridge.on_finish_connect({
        let c = c.clone();
        move |x, y| {
            let ui = c.ui();
            let bridge = ui.global::<bridge>();
            let (from, port) = (bridge.get_connect_from(), bridge.get_connect_port());
            bridge.set_connecting(false);
            let Ok(from) = usize::try_from(from) else { return };
            let linked = with_command(&c, |command| {
                let graph = &mut command.graph;
                let from_id = graph.nodes.get(from)?.id;
                // hit test: anywhere on a node (with a bit of slack around the input port)
                let target = graph.nodes.iter().enumerate().rev().find(|(i, node)| {
                    *i != from
                        && has_input(&node.kind)
                        && x >= node.x - 16.0
                        && x <= node.x + node_width
                        && y >= node.y - 8.0
                        && y <= node.y + node_height(&node.kind) + 8.0
                })?;
                let to_id = target.1.id;
                graph.links.retain(|link| !(link.from == from_id && link.port == port as u32));
                graph.links.push(graph_link { from: from_id, port: port as u32, to: to_id });
                Some(())
            })
            .flatten();
            if linked.is_some() {
                push_links(&c);
                changed(&c);
            }
        }
    });

    bridge.on_delete_node({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().node else { return };
            let removed = with_command(&c, |command| {
                let graph = &mut command.graph;
                let node = graph.nodes.get(index)?;
                if node.kind == "start" {
                    return None;
                }
                let id = node.id;
                graph.nodes.remove(index);
                graph.links.retain(|link| link.from != id && link.to != id);
                Some(())
            })
            .flatten();
            if removed.is_some() {
                c.sel.borrow_mut().node = None;
                push(&c);
                changed(&c);
            }
        }
    });

    bridge.on_disconnect_node({
        let c = c.clone();
        move || {
            let Some(index) = c.sel.borrow().node else { return };
            with_command(&c, |command| {
                if let Some(id) = command.graph.nodes.get(index).map(|node| node.id) {
                    command.graph.links.retain(|link| link.from != id && link.to != id);
                }
            });
            push_links(&c);
            changed(&c);
        }
    });

    bridge.on_center_view({
        let c = c.clone();
        move || center(&c)
    });

    bridge.on_zoom_by({
        let c = c.clone();
        move |factor, around_x, around_y| {
            let ui = c.ui();
            let bridge = ui.global::<bridge>();
            let old = bridge.get_zoom();
            let new = (old * factor).clamp(0.3, 2.0);
            // keep the point under the cursor still
            bridge.set_pan_x(around_x - (around_x - bridge.get_pan_x()) * new / old);
            bridge.set_pan_y(around_y - (around_y - bridge.get_pan_y()) * new / old);
            bridge.set_zoom(new);
        }
    });

    bridge.on_tidy_graph({
        let c = c.clone();
        move || {
            with_command(&c, tidy);
            push(&c);
            center(&c);
            c.dirty();
        }
    });
}

/// center once the canvas has been laid out (it may have just been created)
pub fn center_soon(c: &ctx) {
    let c = c.clone();
    slint::Timer::single_shot(std::time::Duration::from_millis(40), move || center(&c));
}

/// pan so the graph's bounding box sits in the middle of the canvas
pub fn center(c: &ctx) {
    let bounds = with_command(c, |command| {
        let nodes = &command.graph.nodes;
        if nodes.is_empty() {
            return None;
        }
        let min_x = nodes.iter().map(|n| n.x).fold(f32::MAX, f32::min);
        let min_y = nodes.iter().map(|n| n.y).fold(f32::MAX, f32::min);
        let max_x = nodes.iter().map(|n| n.x + node_width).fold(f32::MIN, f32::max);
        let max_y = nodes.iter().map(|n| n.y + node_height(&n.kind)).fold(f32::MIN, f32::max);
        Some((min_x, min_y, max_x, max_y))
    })
    .flatten();
    let ui = c.ui();
    let bridge = ui.global::<bridge>();
    match bounds {
        Some((min_x, min_y, max_x, max_y)) => {
            let (w, h) = (bridge.get_canvas_width(), bridge.get_canvas_height());
            let margin = 40.0;
            // zoom out until it fits (never zoom in past 100%), then center
            let (graph_w, graph_h) = (max_x - min_x, max_y - min_y);
            let zoom = ((w - margin * 2.0) / graph_w).min((h - margin * 2.0) / graph_h).clamp(0.3, 1.0);
            bridge.set_zoom(zoom);
            bridge.set_pan_x(((w - graph_w * zoom) / 2.0 - min_x * zoom).round());
            bridge.set_pan_y(((h - graph_h * zoom) / 2.0 - min_y * zoom).round());
        }
        None => {
            bridge.set_zoom(1.0);
            bridge.set_pan_x(0.0);
            bridge.set_pan_y(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::new_action;

    #[test]
    fn converting_chains_actions() {
        let mut command = command { actions: vec![new_action("reply"), new_action("log")], ..Default::default() };
        convert_to_graph(&mut command);
        assert_eq!(command.mode, command_mode::graph);
        assert_eq!(command.graph.nodes.len(), 3);
        assert_eq!(command.graph.links.len(), 2);
        // laid out left to right
        assert!(command.graph.nodes[1].x < command.graph.nodes[2].x);
    }
}
