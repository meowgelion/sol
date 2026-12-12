// every action and event the builder knows about. adding an action here (plus
// its code template in codegen.rs) makes it show up in the palette, the
// properties panel and the node graph automatically.

use crate::model::action;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum field_kind {
    text,
    multiline,
    toggle,
    choice(&'static [&'static str]),
    /// pick one of the project's module scripts
    script,
    /// raw javascript, shown in a bigger monospace box
    code,
}

#[derive(Clone, Copy, Debug)]
pub struct field_spec {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: field_kind,
    pub default: &'static str,
    pub hint: &'static str,
}

const fn field(
    key: &'static str,
    label: &'static str,
    kind: field_kind,
    default: &'static str,
    hint: &'static str,
) -> field_spec {
    field_spec { key, label, kind, default, hint }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum where_allowed {
    anywhere,
    /// needs an interaction (defer, ...)
    commands_only,
    /// has two outputs, only makes sense as a node
    graph_only,
}

#[derive(Clone, Copy, Debug)]
pub struct action_spec {
    pub kind: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub fields: &'static [field_spec],
    pub allowed: where_allowed,
}

pub const categories: [&str; 6] = ["messages", "members", "logic", "data", "scripts", "utility"];

pub fn category_color(category: &str) -> u32 {
    match category {
        "messages" => 0x4f8cff,
        "members" => 0xa970ff,
        "logic" => 0xff9f43,
        "data" => 0x2ecc71,
        "scripts" => 0xff6b9a,
        "start" => 0x60cdff,
        _ => 0x8e98a3,
    }
}

const target_hint: &str = "name of a user option. leave empty to use whoever triggered it";
const text_hint: &str = "tokens: {user} {user.mention} {server} {channel} {option.name} {var.name}";
const operators: &[&str] = &["equals", "not equals", "contains", "greater than", "less than", "is empty", "is not empty"];
const scopes: &[&str] = &["server", "user", "global"];

pub const actions: &[action_spec] = &[
    // ---- messages ----
    action_spec {
        kind: "reply",
        label: "reply",
        category: "messages",
        description: "answer the command (or the message that triggered an event)",
        fields: &[
            field("content", "message", field_kind::multiline, "hello {user.mention}!", text_hint),
            field("ephemeral", "only visible to the user", field_kind::toggle, "false", ""),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "reply_embed",
        label: "reply with embed",
        category: "messages",
        description: "answer with a rich embed card",
        fields: &[
            field("title", "title", field_kind::text, "hey {user}", text_hint),
            field("description", "description", field_kind::multiline, "", text_hint),
            field("color", "color", field_kind::choice(&["primary", "success", "warning", "error"]), "primary", ""),
            field("image", "image url", field_kind::text, "", "optional"),
            field("ephemeral", "only visible to the user", field_kind::toggle, "false", ""),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "send_message",
        label: "send to channel",
        category: "messages",
        description: "post a message in a specific channel",
        fields: &[
            field("channel_id", "channel id", field_kind::text, "", "right click a channel > copy channel id (developer mode)"),
            field("content", "message", field_kind::multiline, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "dm_user",
        label: "dm the user",
        category: "messages",
        description: "send a direct message (silently skipped if their dms are closed)",
        fields: &[field("content", "message", field_kind::multiline, "", text_hint)],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "defer",
        label: "think...",
        category: "messages",
        description: "show \"bot is thinking\" — use before anything slow",
        fields: &[field("ephemeral", "only visible to the user", field_kind::toggle, "false", "")],
        allowed: where_allowed::commands_only,
    },
    // ---- members ----
    action_spec {
        kind: "add_role",
        label: "add role",
        category: "members",
        description: "give a member a role",
        fields: &[
            field("role_id", "role id", field_kind::text, "", "right click a role > copy role id"),
            field("target", "member", field_kind::text, "", target_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "remove_role",
        label: "remove role",
        category: "members",
        description: "take a role away from a member",
        fields: &[
            field("role_id", "role id", field_kind::text, "", "right click a role > copy role id"),
            field("target", "member", field_kind::text, "", target_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "kick_member",
        label: "kick member",
        category: "members",
        description: "kick someone from the server",
        fields: &[
            field("target", "member", field_kind::text, "user", target_hint),
            field("reason", "reason", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "ban_member",
        label: "ban member",
        category: "members",
        description: "ban someone from the server",
        fields: &[
            field("target", "member", field_kind::text, "user", target_hint),
            field("reason", "reason", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "timeout_member",
        label: "timeout member",
        category: "members",
        description: "stop someone from chatting for a while",
        fields: &[
            field("target", "member", field_kind::text, "user", target_hint),
            field("duration", "how long", field_kind::text, "10m", "like 30s, 10m, 1h, 1d"),
            field("reason", "reason", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "set_nickname",
        label: "set nickname",
        category: "members",
        description: "change a member's nickname",
        fields: &[
            field("target", "member", field_kind::text, "", target_hint),
            field("nickname", "nickname", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    // ---- logic ----
    action_spec {
        kind: "wait",
        label: "wait",
        category: "logic",
        description: "pause before the next action",
        fields: &[field("duration", "how long", field_kind::text, "2s", "like 500ms, 2s, 1m")],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "stop_if",
        label: "stop if",
        category: "logic",
        description: "end early when a condition is true, optionally replying first",
        fields: &[
            field("left", "value", field_kind::text, "{var.name}", text_hint),
            field("operator", "is", field_kind::choice(operators), "equals", ""),
            field("right", "compared to", field_kind::text, "", text_hint),
            field("message", "reply before stopping", field_kind::text, "", "optional"),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "branch",
        label: "if / else",
        category: "logic",
        description: "go down the \"true\" or \"false\" path",
        fields: &[
            field("left", "value", field_kind::text, "{var.name}", text_hint),
            field("operator", "is", field_kind::choice(operators), "equals", ""),
            field("right", "compared to", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::graph_only,
    },
    action_spec {
        kind: "random_number",
        label: "random number",
        category: "logic",
        description: "pick a whole number between min and max into a variable",
        fields: &[
            field("variable", "save as", field_kind::text, "number", "use it later as {var.number}"),
            field("min", "min", field_kind::text, "1", ""),
            field("max", "max", field_kind::text, "100", ""),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "random_pick",
        label: "random choice",
        category: "logic",
        description: "pick one line at random into a variable",
        fields: &[
            field("variable", "save as", field_kind::text, "choice", "use it later as {var.choice}"),
            field("choices", "choices (one per line)", field_kind::multiline, "heads\ntails", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    // ---- data ----
    action_spec {
        kind: "set_variable",
        label: "set variable",
        category: "data",
        description: "remember a value for later actions",
        fields: &[
            field("variable", "name", field_kind::text, "name", "use it later as {var.name}"),
            field("value", "value", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "math",
        label: "math",
        category: "data",
        description: "calculate a number into a variable",
        fields: &[
            field("variable", "save as", field_kind::text, "result", ""),
            field("left", "a", field_kind::text, "1", text_hint),
            field("operator", "operation", field_kind::choice(&["+", "-", "*", "/", "%"]), "+", ""),
            field("right", "b", field_kind::text, "1", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "store_set",
        label: "save data",
        category: "data",
        description: "store a value that survives restarts",
        fields: &[
            field("scope", "per", field_kind::choice(scopes), "server", "server and user keys are kept separate automatically"),
            field("key", "key", field_kind::text, "", ""),
            field("value", "value", field_kind::text, "", text_hint),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "store_get",
        label: "load data",
        category: "data",
        description: "read a stored value into a variable",
        fields: &[
            field("scope", "per", field_kind::choice(scopes), "server", ""),
            field("key", "key", field_kind::text, "", ""),
            field("variable", "save as", field_kind::text, "value", ""),
            field("fallback", "if missing", field_kind::text, "", ""),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "store_add",
        label: "add to counter",
        category: "data",
        description: "add to a stored number (xp, coins, warnings...)",
        fields: &[
            field("scope", "per", field_kind::choice(scopes), "user", ""),
            field("key", "key", field_kind::text, "points", ""),
            field("amount", "amount", field_kind::text, "1", "can be negative"),
            field("variable", "save new total as", field_kind::text, "total", "optional"),
        ],
        allowed: where_allowed::anywhere,
    },
    // ---- scripts ----
    action_spec {
        kind: "run_script",
        label: "run script",
        category: "scripts",
        description: "call a function from one of your imported .js modules",
        fields: &[
            field("script", "script", field_kind::script, "", "import modules on the scripts page"),
            field("function", "function", field_kind::text, "run", "called as fn(s, args, vars)"),
            field("variable", "save result as", field_kind::text, "", "optional"),
        ],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "run_js",
        label: "inline javascript",
        category: "scripts",
        description: "run a snippet of code with s, args and vars in scope",
        fields: &[field(
            "code",
            "code",
            field_kind::code,
            "// s = { bot, user, member, guild, channel, message, reply }\nvars.greeting = `hi ${s.user?.username}`;",
            "runs inside an async function, so await works",
        )],
        allowed: where_allowed::anywhere,
    },
    // ---- utility ----
    action_spec {
        kind: "log",
        label: "log",
        category: "utility",
        description: "write a line to the bot console",
        fields: &[field("text", "text", field_kind::text, "{user} used the command", text_hint)],
        allowed: where_allowed::anywhere,
    },
    action_spec {
        kind: "comment",
        label: "note",
        category: "utility",
        description: "a note to yourself, does nothing",
        fields: &[field("text", "note", field_kind::multiline, "", "")],
        allowed: where_allowed::anywhere,
    },
];

pub fn action_spec(kind: &str) -> Option<&'static action_spec> {
    actions.iter().find(|spec| spec.kind == kind)
}

pub fn new_action(kind: &str) -> action {
    let mut out = action { kind: kind.to_string(), ..Default::default() };
    if let Some(spec) = action_spec(kind) {
        for field in spec.fields {
            out.fields.insert(field.key.to_string(), field.default.to_string());
        }
    }
    out
}

/// one line describing what an action does, shown in lists and on nodes
pub fn summary(kind: &str, fields: &std::collections::BTreeMap<String, String>) -> String {
    let get = |key: &str| fields.get(key).map(String::as_str).unwrap_or("");
    let text = match kind {
        "reply" | "dm_user" => format!("\"{}\"", get("content")),
        "reply_embed" => format!("embed \"{}\"", get("title")),
        "send_message" => format!("to #{}: \"{}\"", or(get("channel_id"), "?"), get("content")),
        "add_role" | "remove_role" => format!("role {} → {}", or(get("role_id"), "?"), or(get("target"), "user")),
        "kick_member" | "ban_member" | "set_nickname" => or(get("target"), "user").to_string(),
        "timeout_member" => format!("{} for {}", or(get("target"), "user"), get("duration")),
        "wait" => get("duration").to_string(),
        "stop_if" | "branch" => format!("{} {} {}", get("left"), get("operator"), get("right")),
        "random_number" => format!("{} = {}..{}", get("variable"), get("min"), get("max")),
        "random_pick" => format!("{} = one of {}", get("variable"), get("choices").lines().count()),
        "set_variable" => format!("{} = {}", get("variable"), get("value")),
        "math" => format!("{} = {} {} {}", get("variable"), get("left"), get("operator"), get("right")),
        "store_set" => format!("{}[{}] = {}", get("scope"), get("key"), get("value")),
        "store_get" => format!("{} = {}[{}]", get("variable"), get("scope"), get("key")),
        "store_add" => format!("{}[{}] += {}", get("scope"), get("key"), get("amount")),
        "run_script" => format!("{}.{}()", or(get("script"), "?"), or(get("function"), "run")),
        "run_js" => {
            get("code").lines().find(|line| !line.trim().is_empty() && !line.trim().starts_with("//")).unwrap_or("").to_string()
        }
        "log" | "comment" => get("text").to_string(),
        "defer" => String::from("bot is thinking..."),
        _ => String::new(),
    };
    let single_line = text.replace('\n', " ");
    if single_line.chars().count() > 60 {
        format!("{}…", single_line.chars().take(59).collect::<String>())
    } else {
        single_line
    }
}

fn or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() { fallback } else { value }
}

// ---------------------------------------------------------------------------
// events
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct event_spec {
    pub name: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    /// parameters after `bot` in the generated run()
    pub params: &'static str,
    /// early exit, e.g. ignore other bots
    pub guard: &'static str,
    /// object passed to event_scope()
    pub scope: &'static str,
    pub intents: &'static [&'static str],
    /// shows the "only when the message starts with" box
    pub has_filter: bool,
}

pub const events: &[event_spec] = &[
    event_spec {
        name: "client_ready",
        label: "bot started",
        description: "runs once when the bot logs in",
        params: "_client",
        guard: "",
        scope: "{}",
        intents: &[],
        has_filter: false,
    },
    event_spec {
        name: "guild_member_add",
        label: "member joined",
        description: "someone joined a server. {user} is the new member",
        params: "member",
        guard: "",
        scope: "{ user: member.user, member, guild: member.guild }",
        intents: &["guild_members"],
        has_filter: false,
    },
    event_spec {
        name: "guild_member_remove",
        label: "member left",
        description: "someone left or was kicked. {user} is who left",
        params: "member",
        guard: "",
        scope: "{ user: member.user, guild: member.guild }",
        intents: &["guild_members"],
        has_filter: false,
    },
    event_spec {
        name: "message_create",
        label: "message sent",
        description: "any message in a channel the bot can see. replies go to that channel. {message} is the text",
        params: "message",
        guard: "if (message.author.bot) return;",
        scope: "{ user: message.author, member: message.member, guild: message.guild, channel: message.channel, message }",
        intents: &["guild_messages", "message_content"],
        has_filter: true,
    },
    event_spec {
        name: "guild_create",
        label: "bot joined a server",
        description: "the bot was added to a server. {server} is its name",
        params: "guild",
        guard: "",
        scope: "{ guild }",
        intents: &[],
        has_filter: false,
    },
    event_spec {
        name: "guild_delete",
        label: "bot left a server",
        description: "the bot was removed from a server (or it went down)",
        params: "guild",
        guard: "",
        scope: "{ guild }",
        intents: &[],
        has_filter: false,
    },
];

pub fn event_spec(name: &str) -> Option<&'static event_spec> {
    events.iter().find(|spec| spec.name == name)
}

pub fn event_by_label(label: &str) -> Option<&'static event_spec> {
    events.iter().find(|spec| spec.label == label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_consistent() {
        let mut kinds = std::collections::HashSet::new();
        for spec in actions {
            assert!(kinds.insert(spec.kind), "duplicate action {}", spec.kind);
            assert!(categories.contains(&spec.category), "{} has unknown category", spec.kind);
            for field in spec.fields {
                if let field_kind::choice(choices) = field.kind {
                    assert!(choices.contains(&field.default), "{}.{} default isn't a choice", spec.kind, field.key);
                }
            }
        }
    }

    #[test]
    fn new_action_has_defaults() {
        let reply = new_action("reply");
        assert_eq!(reply.field("ephemeral"), "false");
        assert!(reply.field("content").contains("{user.mention}"));
    }

    #[test]
    fn summaries_are_short() {
        let mut fields = std::collections::BTreeMap::new();
        fields.insert("content".to_string(), "x".repeat(200));
        assert!(summary("reply", &fields).chars().count() <= 60);
    }
}
