// the example project ("open example" on the home page). it doubles as a
// fixture: tests export it and ci type-checks the result inside sol.

use crate::catalog::new_action;
use crate::model::{action, command, command_option, project};

fn with(kind: &str, fields: &[(&str, &str)]) -> action {
    let mut out = new_action(kind);
    for (key, value) in fields {
        out.fields.insert(key.to_string(), value.to_string());
    }
    out
}

fn option(name: &str, kind: &str, description: &str, required: bool) -> command_option {
    command_option { name: name.into(), kind: kind.into(), description: description.into(), required }
}

pub fn example_project() -> project {
    let mut project =
        project { name: "example bot".into(), description: "a tour of what sol ui can do".into(), ..Default::default() };

    project.commands.push(command {
        name: "hello".into(),
        description: "say hi".into(),
        category: "fun".into(),
        options: vec![option("who", "user", "who to greet", false)],
        actions: vec![
            with("reply", &[("content", "hey {option.who}, {user.mention} says hi 👋")]),
            with("log", &[("text", "{user} greeted {option.who}")]),
        ],
        ..Default::default()
    });

    project.commands.push(command {
        name: "coin_flip".into(),
        description: "flip a coin".into(),
        category: "fun".into(),
        cooldown: "3s".into(),
        actions: vec![
            with("random_pick", &[("variable", "side"), ("choices", "heads\ntails")]),
            with("reply_embed", &[("title", "🪙 {var.side}!"), ("description", "{user} flipped a coin"), ("color", "primary")]),
        ],
        ..Default::default()
    });

    project.commands.push(command {
        name: "daily".into(),
        description: "claim your daily coins".into(),
        category: "economy".into(),
        cooldown: "1d".into(),
        actions: vec![
            with("random_number", &[("variable", "amount"), ("min", "50"), ("max", "150")]),
            with("store_add", &[("scope", "user"), ("key", "coins"), ("amount", "{var.amount}"), ("variable", "total")]),
            with(
                "reply_embed",
                &[
                    ("title", "daily reward"),
                    ("description", "+{var.amount} coins. you now have **{var.total}**."),
                    ("color", "success"),
                ],
            ),
        ],
        ..Default::default()
    });

    project.commands.push(command {
        name: "warn".into(),
        description: "warn a member".into(),
        category: "moderation".into(),
        ephemeral: true,
        options: vec![option("member", "user", "who to warn", true), option("reason", "string", "why", false)],
        actions: vec![
            with(
                "store_add",
                &[("scope", "server"), ("key", "warnings_{option.member.id}"), ("amount", "1"), ("variable", "count")],
            ),
            with("dm_user", &[("content", "you warned {option.member} ({var.count} warnings): {option.reason}")]),
            with("stop_if", &[("left", "{var.count}"), ("operator", "less than"), ("right", "3"), ("message", "warning saved.")]),
            with("timeout_member", &[("target", "member"), ("duration", "1h"), ("reason", "3 warnings")]),
            with("reply", &[("content", "{option.member} hit 3 warnings and was timed out for an hour.")]),
        ],
        ..Default::default()
    });

    // a node graph command: roll a number, then branch on it
    let mut vibe = command {
        name: "vibe_check".into(),
        description: "are you passing the vibe check?".into(),
        category: "fun".into(),
        actions: vec![
            with("random_number", &[("variable", "vibe"), ("min", "1"), ("max", "100")]),
            with("branch", &[("left", "{var.vibe}"), ("operator", "greater than"), ("right", "50")]),
        ],
        ..Default::default()
    };
    crate::graph_page::convert_to_graph(&mut vibe);
    {
        let graph = &mut vibe.graph;
        let branch = graph.nodes.iter().find(|node| node.kind == "branch").map(|node| (node.id, node.x, node.y)).unwrap();
        for (port, (content, dy)) in
            [("✅ vibe check passed ({var.vibe}/100)", -40.0), ("❌ vibe check failed ({var.vibe}/100)", 100.0)]
                .into_iter()
                .enumerate()
        {
            let id = crate::graph::next_id(graph);
            let mut fields = new_action("reply").fields;
            fields.insert("content".into(), content.into());
            graph.nodes.push(crate::model::graph_node {
                id,
                kind: "reply".into(),
                x: branch.1 + 300.0,
                y: branch.2 + dy,
                fields,
            });
            graph.links.push(crate::model::graph_link { from: branch.0, port: port as u32, to: id });
        }
    }
    vibe.actions.clear();
    project.commands.push(vibe);

    // javascript: a module that a command runs, and a hand-written command
    project.scripts.push(crate::model::script {
        name: "dice".into(),
        role: crate::model::script_role::module,
        source: crate::scripts::module_template.into(),
    });
    project.scripts.push(crate::model::script {
        name: "echo".into(),
        role: crate::model::script_role::command,
        source: crate::scripts::command_template.into(),
    });
    project.commands.push(command {
        name: "dice".into(),
        description: "roll a die with javascript".into(),
        category: "fun".into(),
        mode: crate::model::command_mode::script,
        script: "dice".into(),
        ..Default::default()
    });

    // folders just group the list
    project.folders = vec![
        crate::model::folder { name: "fun".into(), collapsed: false },
        crate::model::folder { name: "moderation".into(), collapsed: false },
    ];
    for command in &mut project.commands {
        command.folder = match command.name.as_str() {
            "hello" | "coin_flip" | "vibe_check" | "dice" => "fun".into(),
            "warn" => "moderation".into(),
            _ => String::new(),
        };
    }

    project.events.push(crate::model::event_handler {
        event: "guild_member_add".into(),
        filter: String::new(),
        actions: vec![
            with("dm_user", &[("content", "welcome to {server}, {user}! say hi in the chat 👋")]),
            with("log", &[("text", "{user} joined {server}")]),
        ],
    });
    project.events.push(crate::model::event_handler {
        event: "message_create".into(),
        filter: "!ping".into(),
        actions: vec![with("reply", &[("content", "pong! 🏓")])],
    });

    project
}
