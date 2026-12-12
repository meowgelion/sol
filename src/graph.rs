// node graph helpers.

use crate::model::{graph, graph_node};

/// every graph has exactly one start node; add it if it's missing
pub fn ensure_start(graph: &mut graph) {
    if graph.nodes.iter().any(|node| node.kind == "start") {
        return;
    }
    let id = next_id(graph);
    graph.nodes.insert(0, graph_node { id, kind: "start".into(), x: 60.0, y: 160.0, fields: Default::default() });
}

pub fn next_id(graph: &mut graph) -> u32 {
    let used = graph.nodes.iter().map(|node| node.id + 1).max().unwrap_or(0);
    graph.next_id = graph.next_id.max(used);
    let id = graph.next_id;
    graph.next_id += 1;
    id
}

// ---------------------------------------------------------------------------
// code generation: walk from the start node, following output links
// ---------------------------------------------------------------------------

use crate::codegen::{self, emitter};
use crate::model::action;

/// how many output ports a node kind has
pub fn output_count(kind: &str) -> u32 {
    match kind {
        "branch" => 2,
        _ => 1,
    }
}

pub fn output_labels(kind: &str) -> &'static [&'static str] {
    match kind {
        "branch" => &["true", "false"],
        _ => &["next"],
    }
}

pub fn has_input(kind: &str) -> bool {
    kind != "start"
}

fn next(graph: &graph, from: u32, port: u32) -> Option<u32> {
    graph.links.iter().find(|link| link.from == from && link.port == port).map(|link| link.to)
}

pub fn emit(e: &mut emitter, graph: &graph) {
    match graph.nodes.iter().find(|node| node.kind == "start") {
        Some(start) => {
            let first = next(graph, start.id, 0);
            if first.is_none() {
                e.line("// nothing is connected to the start node yet");
            }
            emit_chain(e, graph, first, &mut Vec::new());
        }
        None => e.line("// this graph has no start node"),
    }
}

fn emit_chain(e: &mut emitter, graph: &graph, mut current: Option<u32>, path: &mut Vec<u32>) {
    let depth = path.len();
    while let Some(id) = current {
        if path.contains(&id) {
            e.line("// the graph loops back here, so it stops to avoid running forever");
            break;
        }
        let Some(node) = graph.nodes.iter().find(|node| node.id == id) else { break };
        path.push(id);
        if node.kind == "branch" {
            let as_action = action { kind: node.kind.clone(), fields: node.fields.clone() };
            let condition = codegen::condition(e, &as_action);
            e.open(format!("if ({condition}) {{"));
            emit_chain(e, graph, next(graph, id, 0), path);
            if let Some(else_start) = next(graph, id, 1) {
                e.close("} else {");
                e.indent_more();
                emit_chain(e, graph, Some(else_start), path);
            }
            e.close("}");
            break;
        }
        codegen::emit_action(e, &action { kind: node.kind.clone(), fields: node.fields.clone() });
        current = next(graph, id, 0);
    }
    path.truncate(depth);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::new_action;
    use crate::model::{graph_link, project};

    fn node(graph: &mut graph, kind: &str, fields: &[(&str, &str)]) -> u32 {
        let id = next_id(graph);
        let mut node_fields = new_action(kind).fields;
        for (key, value) in fields {
            node_fields.insert(key.to_string(), value.to_string());
        }
        graph.nodes.push(graph_node { id, kind: kind.into(), x: 0.0, y: 0.0, fields: node_fields });
        id
    }

    #[test]
    fn branches_become_if_else() {
        let mut graph = graph::default();
        ensure_start(&mut graph);
        let start = graph.nodes[0].id;
        let branch = node(&mut graph, "branch", &[("left", "1"), ("operator", "equals"), ("right", "1")]);
        let yes = node(&mut graph, "reply", &[("content", "yes")]);
        let no = node(&mut graph, "reply", &[("content", "no")]);
        graph.links = vec![
            graph_link { from: start, port: 0, to: branch },
            graph_link { from: branch, port: 0, to: yes },
            graph_link { from: branch, port: 1, to: no },
        ];
        let project = project::default();
        let mut e = emitter::new(&project);
        emit(&mut e, &graph);
        let code = e.finish(codegen::location::feature, &[]);
        assert!(code.contains("if (compare(\"1\", \"equals\", \"1\")) {"), "{code}");
        assert!(code.contains("} else {"), "{code}");
        assert!(code.contains("content: \"yes\""), "{code}");
        assert!(code.contains("content: \"no\""), "{code}");
    }

    #[test]
    fn loops_stop() {
        let mut graph = graph::default();
        ensure_start(&mut graph);
        let start = graph.nodes[0].id;
        let a = node(&mut graph, "log", &[]);
        let b = node(&mut graph, "log", &[]);
        graph.links = vec![
            graph_link { from: start, port: 0, to: a },
            graph_link { from: a, port: 0, to: b },
            graph_link { from: b, port: 0, to: a },
        ];
        let project = project::default();
        let mut e = emitter::new(&project);
        emit(&mut e, &graph);
        let code = e.finish(codegen::location::feature, &[]);
        assert!(code.contains("loops back"), "{code}");
        assert_eq!(code.matches("s.bot.log.info").count(), 2);
    }
}
