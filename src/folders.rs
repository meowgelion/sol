// command folders: how the command list is laid out as a tree, and where a
// dragged command lands. folders are only for organizing the list; they don't
// change what gets exported.

use crate::model::{folder, project};

pub const folder_row_height: f32 = 36.0;
pub const command_row_height: f32 = 56.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum tree_item {
    folder(usize),
    command(usize),
}

/// folders first (each followed by its commands unless collapsed), then loose commands
pub fn tree(project: &project) -> Vec<tree_item> {
    let mut items = Vec::new();
    for (folder_index, folder) in project.folders.iter().enumerate() {
        items.push(tree_item::folder(folder_index));
        if !folder.collapsed {
            for (i, command) in project.commands.iter().enumerate() {
                if command.folder == folder.name {
                    items.push(tree_item::command(i));
                }
            }
        }
    }
    for (i, command) in project.commands.iter().enumerate() {
        if !project.folders.iter().any(|folder| folder.name == command.folder) {
            items.push(tree_item::command(i));
        }
    }
    items
}

pub fn height(item: tree_item) -> f32 {
    match item {
        tree_item::folder(_) => folder_row_height,
        tree_item::command(_) => command_row_height,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum drop_target {
    /// onto a folder header: move into that folder (at its end)
    into_folder(usize),
    /// next to a command: join its folder, placed before / after it
    beside { command: usize, after: bool },
    /// empty space below the list: out of any folder, at the end
    end,
}

/// which row the pointer is over (`y` is in list content coordinates), and how
/// to draw it: (row index, "into" | "above" | "below" | "end")
pub fn target_at(project: &project, y: f32) -> (drop_target, i32, &'static str) {
    let items = tree(project);
    let mut top = 0.0;
    for (row, item) in items.iter().enumerate() {
        let bottom = top + height(*item);
        if y < bottom {
            return match *item {
                tree_item::folder(folder) => (drop_target::into_folder(folder), row as i32, "into"),
                tree_item::command(command) => {
                    let after = y >= top + height(*item) / 2.0;
                    (drop_target::beside { command, after }, row as i32, if after { "below" } else { "above" })
                }
            };
        }
        top = bottom;
    }
    (drop_target::end, items.len() as i32, "end")
}

/// move command `dragged` to `target`. returns where every old index ended up,
/// so selections can follow (`moved[old] = new`)
pub fn apply_drop(project: &mut project, dragged: usize, target: &drop_target) -> Vec<usize> {
    let count = project.commands.len();
    if dragged >= count {
        return (0..count).collect();
    }
    let folder_name = match target {
        drop_target::into_folder(folder) => project.folders.get(*folder).map(|f| f.name.clone()).unwrap_or_default(),
        drop_target::beside { command, .. } => project.commands.get(*command).map(|c| c.folder.clone()).unwrap_or_default(),
        drop_target::end => String::new(),
    };
    // a "folder" that no longer exists means loose
    let folder_name = if project.folders.iter().any(|f| f.name == folder_name) { folder_name } else { String::new() };

    // work out the final order as a list of old indices
    let mut order: Vec<usize> = (0..count).filter(|&i| i != dragged).collect();
    let position = match target {
        drop_target::beside { command, after } if *command != dragged => {
            let at = order.iter().position(|&i| i == *command).unwrap_or(order.len());
            if *after { at + 1 } else { at }
        }
        drop_target::beside { .. } => order.iter().position(|&i| i > dragged).unwrap_or(order.len()),
        drop_target::into_folder(_) | drop_target::end => {
            // after the last command already in that group
            order.iter().rposition(|&i| same_group(project, i, &folder_name)).map(|at| at + 1).unwrap_or(order.len())
        }
    };
    order.insert(position, dragged);

    project.commands[dragged].folder = folder_name;
    let old = std::mem::take(&mut project.commands);
    let mut slots: Vec<Option<_>> = old.into_iter().map(Some).collect();
    project.commands = order.iter().map(|&i| slots[i].take().unwrap()).collect();

    let mut moved = vec![0; count];
    for (new, &old_index) in order.iter().enumerate() {
        moved[old_index] = new;
    }
    moved
}

fn same_group(project: &project, index: usize, folder_name: &str) -> bool {
    let folder = &project.commands[index].folder;
    if folder_name.is_empty() {
        // loose commands: empty or pointing at a folder that's gone
        folder.is_empty() || !project.folders.iter().any(|f| &f.name == folder)
    } else {
        folder == folder_name
    }
}

pub fn unique_folder_name(project: &project, base: &str) -> String {
    let taken: Vec<&str> = project.folders.iter().map(|f| f.name.as_str()).collect();
    if !taken.contains(&base) {
        return base.to_string();
    }
    (2..).map(|n| format!("{base} {n}")).find(|name| !taken.contains(&name.as_str())).unwrap()
}

pub fn add_folder(project: &mut project) -> usize {
    let name = unique_folder_name(project, "new folder");
    project.folders.push(folder { name, collapsed: false });
    project.folders.len() - 1
}

/// rename, keeping commands inside. returns false if the name is empty or taken
pub fn rename_folder(project: &mut project, index: usize, new_name: &str) -> bool {
    let new_name = new_name.trim();
    if new_name.is_empty() || project.folders.iter().enumerate().any(|(i, f)| i != index && f.name == new_name) {
        return false;
    }
    let Some(folder) = project.folders.get_mut(index) else { return false };
    let old = std::mem::replace(&mut folder.name, new_name.to_string());
    for command in &mut project.commands {
        if command.folder == old {
            command.folder = new_name.to_string();
        }
    }
    true
}

/// delete a folder; its commands become loose (nothing is deleted)
pub fn delete_folder(project: &mut project, index: usize) {
    if index >= project.folders.len() {
        return;
    }
    let removed = project.folders.remove(index);
    for command in &mut project.commands {
        if command.folder == removed.name {
            command.folder.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::command;

    fn project_with(commands: &[(&str, &str)], folders: &[&str]) -> project {
        project {
            folders: folders.iter().map(|name| folder { name: name.to_string(), collapsed: false }).collect(),
            commands: commands
                .iter()
                .map(|(name, folder)| command { name: name.to_string(), folder: folder.to_string(), ..Default::default() })
                .collect(),
            ..Default::default()
        }
    }

    fn names(project: &project) -> Vec<String> {
        project.commands.iter().map(|c| format!("{}@{}", c.name, c.folder)).collect()
    }

    #[test]
    fn tree_puts_folders_first() {
        let mut p = project_with(&[("a", ""), ("b", "fun"), ("c", "gone")], &["fun"]);
        assert_eq!(tree(&p), vec![tree_item::folder(0), tree_item::command(1), tree_item::command(0), tree_item::command(2)]);
        p.folders[0].collapsed = true;
        assert_eq!(tree(&p), vec![tree_item::folder(0), tree_item::command(0), tree_item::command(2)]);
    }

    #[test]
    fn hit_testing() {
        let p = project_with(&[("a", ""), ("b", "fun")], &["fun"]);
        // folder (0..36), b (36..92), a (92..148)
        assert_eq!(target_at(&p, 10.0), (drop_target::into_folder(0), 0, "into"));
        assert_eq!(target_at(&p, 40.0), (drop_target::beside { command: 1, after: false }, 1, "above"));
        assert_eq!(target_at(&p, 140.0), (drop_target::beside { command: 0, after: true }, 2, "below"));
        assert_eq!(target_at(&p, 500.0), (drop_target::end, 3, "end"));
    }

    #[test]
    fn dropping_into_a_folder() {
        let mut p = project_with(&[("a", ""), ("b", "fun"), ("c", "")], &["fun"]);
        let moved = apply_drop(&mut p, 2, &drop_target::into_folder(0));
        assert_eq!(names(&p), vec!["a@", "b@fun", "c@fun"]);
        assert_eq!(moved, vec![0, 1, 2]);
        let moved = apply_drop(&mut p, 0, &drop_target::into_folder(0));
        assert_eq!(names(&p), vec!["b@fun", "c@fun", "a@fun"]);
        assert_eq!(moved, vec![2, 0, 1]);
    }

    #[test]
    fn dropping_beside_reorders() {
        let mut p = project_with(&[("a", ""), ("b", ""), ("c", "")], &[]);
        apply_drop(&mut p, 2, &drop_target::beside { command: 0, after: false });
        assert_eq!(names(&p), vec!["c@", "a@", "b@"]);
        apply_drop(&mut p, 0, &drop_target::beside { command: 2, after: true });
        assert_eq!(names(&p), vec!["a@", "b@", "c@"]);
    }

    #[test]
    fn dropping_at_the_end_leaves_folders() {
        let mut p = project_with(&[("a", "fun"), ("b", "")], &["fun"]);
        apply_drop(&mut p, 0, &drop_target::end);
        assert_eq!(names(&p), vec!["b@", "a@"]);
    }

    #[test]
    fn rename_and_delete_keep_commands() {
        let mut p = project_with(&[("a", "fun")], &["fun", "admin"]);
        assert!(!rename_folder(&mut p, 0, "admin"));
        assert!(rename_folder(&mut p, 0, "games"));
        assert_eq!(p.commands[0].folder, "games");
        delete_folder(&mut p, 0);
        assert_eq!(p.commands[0].folder, "");
        assert_eq!(p.commands.len(), 1);
        assert_eq!(unique_folder_name(&p, "admin"), "admin 2");
    }
}
