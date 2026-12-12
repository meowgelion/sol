// the project file: everything the user builds, saved as json (`.solui`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

pub const file_extension: &str = "solui";
const format_version: u32 = 1;

fn default_format() -> u32 {
    format_version
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct project {
    #[serde(default = "default_format")]
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// folder of the sol project that export writes into
    #[serde(default)]
    pub sol_folder: String,
    /// server to register commands in while developing (written to .env on export)
    #[serde(default)]
    pub dev_guild_id: String,
    /// folders for grouping commands in the list (purely organizational)
    #[serde(default)]
    pub folders: Vec<folder>,
    #[serde(default)]
    pub commands: Vec<command>,
    #[serde(default)]
    pub events: Vec<event_handler>,
    #[serde(default)]
    pub scripts: Vec<script>,
}

impl Default for project {
    fn default() -> Self {
        Self {
            format: format_version,
            name: "my bot".into(),
            description: String::new(),
            sol_folder: String::new(),
            dev_guild_id: String::new(),
            folders: Vec::new(),
            commands: Vec::new(),
            events: Vec::new(),
            scripts: Vec::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct folder {
    pub name: String,
    #[serde(default)]
    pub collapsed: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum command_mode {
    /// a list of actions run top to bottom
    #[default]
    actions,
    /// a node graph starting at the "start" node
    graph,
    /// an imported javascript module does the work
    script,
    /// hand-edited typescript (from the code tab)
    code,
}

impl command_mode {
    pub const all: [command_mode; 4] = [command_mode::actions, command_mode::graph, command_mode::script, command_mode::code];

    pub fn label(self) -> &'static str {
        match self {
            command_mode::actions => "actions",
            command_mode::graph => "node graph",
            command_mode::script => "script",
            command_mode::code => "code",
        }
    }

    pub fn from_label(label: &str) -> Self {
        Self::all.into_iter().find(|mode| mode.label() == label).unwrap_or_default()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct command {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub cooldown: String,
    #[serde(default)]
    pub ephemeral: bool,
    #[serde(default)]
    pub mode: command_mode,
    #[serde(default)]
    pub options: Vec<command_option>,
    #[serde(default)]
    pub actions: Vec<action>,
    #[serde(default)]
    pub graph: graph,
    /// module script used when mode is "script"
    #[serde(default)]
    pub script: String,
    /// folder this command sits in, by name ("" = not in a folder)
    #[serde(default)]
    pub folder: String,
    /// the typescript source when mode is "code"
    #[serde(default)]
    pub code: String,
}

pub const option_kinds: [&str; 8] = ["string", "integer", "number", "boolean", "user", "channel", "role", "attachment"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct command_option {
    pub name: String,
    pub kind: String,
    pub description: String,
    #[serde(default)]
    pub required: bool,
}

/// one step: a kind from the action catalog plus its field values
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct action {
    pub kind: String,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
}

impl action {
    pub fn field(&self, key: &str) -> &str {
        self.fields.get(key).map(String::as_str).unwrap_or("")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct event_handler {
    pub event: String,
    /// for message events: only run when the message starts with this
    #[serde(default)]
    pub filter: String,
    #[serde(default)]
    pub actions: Vec<action>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct graph {
    #[serde(default)]
    pub nodes: Vec<graph_node>,
    #[serde(default)]
    pub links: Vec<graph_link>,
    #[serde(default)]
    pub next_id: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct graph_node {
    pub id: u32,
    /// "start", "branch" or an action kind
    pub kind: String,
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
}

/// output `port` of node `from` continues at node `to`
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct graph_link {
    pub from: u32,
    pub port: u32,
    pub to: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum script_role {
    /// exports functions that actions and nodes can call
    #[default]
    module,
    /// a complete sol command file (define_command)
    command,
}

impl script_role {
    pub fn label(self) -> &'static str {
        match self {
            script_role::module => "module",
            script_role::command => "command",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct script {
    pub name: String,
    #[serde(default)]
    pub role: script_role,
    pub source: String,
}

pub fn load(path: &Path) -> Result<project, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("couldn't read {}: {error}", path.display()))?;
    let project: project =
        serde_json::from_str(&text).map_err(|error| format!("{} isn't a valid sol ui project: {error}", path.display()))?;
    if project.format > format_version {
        return Err(format!("{} was made with a newer sol ui (format {})", path.display(), project.format));
    }
    Ok(project)
}

pub fn save(path: &Path, project: &project) -> Result<(), String> {
    let text = serde_json::to_string_pretty(project).map_err(|error| error.to_string())?;
    let temp = path.with_extension(format!("{file_extension}.tmp"));
    std::fs::write(&temp, text).map_err(|error| format!("couldn't write {}: {error}", temp.display()))?;
    std::fs::rename(&temp, path).map_err(|error| format!("couldn't save {}: {error}", path.display()))
}

/// lowercase, underscores, max 32 chars — what discord and sol accept
pub fn is_valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some('a'..='z'))
        && name.len() <= 32
        && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !name.ends_with('_')
        && !name.contains("__")
}

/// turn anything into a valid name: "Coin Flip!" -> "coin_flip"
pub fn to_name(input: &str) -> String {
    let mut out = String::new();
    for c in input.trim().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').trim_start_matches(|c: char| c.is_ascii_digit()).to_string();
    let mut name: String = trimmed.chars().take(32).collect();
    while name.ends_with('_') {
        name.pop();
    }
    if name.is_empty() { "unnamed".into() } else { name }
}

/// "hello" -> "hello_2" if hello is taken
pub fn unique_name(base: &str, taken: &[&str]) -> String {
    if !taken.contains(&base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}_{n}")).find(|name| !taken.contains(&name.as_str())).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(is_valid_name("coin_flip"));
        assert!(is_valid_name("level2"));
        assert!(!is_valid_name("CoinFlip"));
        assert!(!is_valid_name("2fast"));
        assert!(!is_valid_name("trailing_"));
        assert_eq!(to_name("Coin Flip!"), "coin_flip");
        assert_eq!(to_name("  "), "unnamed");
        assert_eq!(unique_name("hello", &["hello", "hello_2"]), "hello_3");
    }

    #[test]
    fn round_trip() {
        let mut project = project::default();
        project.commands.push(command { name: "ping".into(), description: "pong".into(), ..Default::default() });
        let dir = std::env::temp_dir().join(format!("sol_ui_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.solui");
        save(&path, &project).unwrap();
        assert_eq!(load(&path).unwrap(), project);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn old_files_get_defaults() {
        let project: project =
            serde_json::from_str(r#"{ "name": "x", "commands": [{ "name": "a", "description": "b" }] }"#).unwrap();
        assert_eq!(project.commands[0].mode, command_mode::actions);
        assert_eq!(project.format, format_version);
    }
}
