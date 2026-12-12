// writes generated code into a sol project folder.

use crate::codegen;
use crate::model::project;
use std::fs;
use std::path::Path;

/// folders export owns. they're wiped and rewritten every time.
const owned_dirs: [&str; 3] = ["src/commands/sol_ui", "src/events/sol_ui", "src/sol_ui"];

pub fn is_sol_project(folder: &Path) -> bool {
    folder.join("src/sol/index.ts").is_file() && folder.join("package.json").is_file()
}

/// returns a log of what happened, or the problems that stopped it
pub fn export(project: &project, folder: &Path) -> Result<Vec<String>, Vec<String>> {
    if !is_sol_project(folder) {
        return Err(vec![format!(
            "{} isn't a sol project (no src/sol/index.ts). use \"get sol\" on the run page to download one.",
            folder.display()
        )]);
    }
    let files = codegen::generate(project)?;
    let mut log = Vec::new();

    for dir in owned_dirs {
        let path = folder.join(dir);
        if path.exists() {
            fs::remove_dir_all(&path).map_err(|error| vec![format!("couldn't clear {dir}: {error}")])?;
        }
    }

    for file in &files {
        let path = folder.join(&file.path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| vec![format!("couldn't create {}: {error}", parent.display())])?;
        }
        fs::write(&path, &file.content).map_err(|error| vec![format!("couldn't write {}: {error}", file.path)])?;
    }
    log.push(format!("wrote {} files", files.len()));

    match patch_intents(folder) {
        Ok(Some(message)) => log.push(message),
        Ok(None) => {}
        Err(message) => log.push(format!("warning: {message}")),
    }
    log.push(format!("intents: {}", codegen::intents_for(project).join(", ")));
    Ok(log)
}

/// make src/index.ts use the generated intents list (only touches the stock line)
fn patch_intents(folder: &Path) -> Result<Option<String>, String> {
    let index = folder.join("src/index.ts");
    let source = fs::read_to_string(&index).map_err(|error| format!("couldn't read src/index.ts: {error}"))?;
    if source.contains("sol_ui_intents") {
        return Ok(None);
    }
    let Some(start) = source.find("intents: [") else {
        return Err(
            "couldn't find `intents: [...]` in src/index.ts — add sol_ui_intents from ./sol_ui/intents.js yourself".into()
        );
    };
    let Some(end) = source[start..].find(']').map(|i| start + i + 1) else {
        return Err("src/index.ts has an unfinished intents list".into());
    };
    let mut patched = String::new();
    patched.push_str(&source[..start]);
    patched.push_str("intents: sol_ui_intents");
    patched.push_str(&source[end..]);
    let import_line = "import { sol_ui_intents } from \"./sol_ui/intents.js\";\n";
    let patched = match patched.find("import ") {
        Some(at) => format!("{}{import_line}{}", &patched[..at], &patched[at..]),
        None => format!("{import_line}{patched}"),
    };
    fs::write(&index, patched).map_err(|error| format!("couldn't update src/index.ts: {error}"))?;
    Ok(Some("src/index.ts now uses the intents your events need".into()))
}

/// set keys in .env, keeping everything else
pub fn write_env(folder: &Path, values: &[(&str, &str)]) -> Result<(), String> {
    let path = folder.join(".env");
    let existing = fs::read_to_string(&path).or_else(|_| fs::read_to_string(folder.join(".env.example"))).unwrap_or_default();
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    for (key, value) in values {
        let entry = format!("{key}={value}");
        match lines.iter().position(|line| line.trim_start().starts_with(&format!("{key}="))) {
            Some(i) => lines[i] = entry,
            None => lines.push(entry),
        }
    }
    fs::write(&path, lines.join("\n") + "\n").map_err(|error| format!("couldn't write .env: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_sol(dir: &Path) {
        fs::create_dir_all(dir.join("src/sol")).unwrap();
        fs::write(dir.join("src/sol/index.ts"), "export {};\n").unwrap();
        fs::write(dir.join("package.json"), "{}").unwrap();
        fs::write(
            dir.join("src/index.ts"),
            "import { create_bot } from \"./sol/index.js\";\nconst bot = create_bot({\n  root: x,\n  intents: [\"guilds\"],\n});\n",
        )
        .unwrap();
        fs::write(dir.join(".env.example"), "# comment\ndiscord_token=\ndev_guild_id=\n").unwrap();
    }

    #[test]
    fn exports_and_patches() {
        let dir = std::env::temp_dir().join(format!("sol_ui_export_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fake_sol(&dir);
        fs::create_dir_all(dir.join("src/commands/sol_ui")).unwrap();
        fs::write(dir.join("src/commands/sol_ui/stale.ts"), "old").unwrap();

        let log = export(&crate::sample::example_project(), &dir).unwrap();
        assert!(log[0].starts_with("wrote"));
        assert!(!dir.join("src/commands/sol_ui/stale.ts").exists(), "old files are cleared");
        assert!(dir.join("src/commands/sol_ui/hello.ts").exists());
        let index = fs::read_to_string(dir.join("src/index.ts")).unwrap();
        assert!(index.starts_with("import { sol_ui_intents }"));
        assert!(index.contains("intents: sol_ui_intents,"));
        // a second export leaves index.ts alone
        export(&crate::sample::example_project(), &dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join("src/index.ts")).unwrap(), index);

        write_env(&dir, &[("discord_token", "abc"), ("dev_guild_id", "123")]).unwrap();
        let env = fs::read_to_string(dir.join(".env")).unwrap();
        assert!(env.contains("# comment\ndiscord_token=abc\ndev_guild_id=123"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn refuses_non_sol_folders() {
        let dir = std::env::temp_dir();
        assert!(export(&project::default(), &dir).is_err());
    }
}
