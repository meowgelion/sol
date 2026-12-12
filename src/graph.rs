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
