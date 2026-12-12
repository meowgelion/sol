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
    let mut project = project {
        name: "example bot".into(),
        description: "a tour of what sol ui can do".into(),
        ..Default::default()
    };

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
                &[("title", "daily reward"), ("description", "+{var.amount} coins. you now have **{var.total}**."), ("color", "success")],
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
            with("store_add", &[("scope", "server"), ("key", "warnings_{option.member.id}"), ("amount", "1"), ("variable", "count")]),
            with("dm_user", &[("content", "you warned {option.member} ({var.count} warnings): {option.reason}")]),
            with("stop_if", &[("left", "{var.count}"), ("operator", "less than"), ("right", "3"), ("message", "warning saved.")]),
            with("timeout_member", &[("target", "member"), ("duration", "1h"), ("reason", "3 warnings")]),
            with("reply", &[("content", "{option.member} hit 3 warnings and was timed out for an hour.")]),
        ],
        ..Default::default()
    });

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
