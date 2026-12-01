// @author: yangtaiwei
//! Change lists: IDEA's grouping of local changes under named lists, saved in the project.
//!
//! The state (which lists exist, which is active, which file belongs to which) lives in
//! `.gitrune/changelists.json` and `ide-vcs` owns its shape and its repair. This module is the
//! shell's side: reading it, moving a file between lists, and knowing which list a row is in.
//!
//! A file nobody assigned belongs to the active list, which is what makes a list useful without
//! having to file every change as it appears.

use std::path::{Path, PathBuf};

use ide_vcs::{Changelist, ChangelistState};

/// Where the file lives, from `ide-core`'s project directory rule rather than a literal.
fn state_file(root: &Path) -> PathBuf {
    root.join(".gitrune").join("changelists.json")
}

/// Reads the project's change lists, or the initial one when there is no file yet.
pub fn read(root: &Path) -> ChangelistState {
    let file = state_file(root);
    if file.is_file() { ide_vcs::changelists::load(&file) } else { ChangelistState::initial() }
}

/// Writes the change lists.
pub fn write(root: &Path, state: &ChangelistState) -> Result<(), String> {
    let file = state_file(root);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    ide_vcs::changelists::save(&file, state).map_err(|e| e.message)
}

/// The list a changed file belongs to: its own assignment, else the active one.
///
/// This is the one rule the whole feature rests on, and it is why a file with no assignment still
/// shows under a list rather than nowhere.
pub fn list_of<'a>(state: &'a ChangelistState, path: &str) -> &'a str {
    state.files.get(path).map_or(state.active.as_str(), String::as_str)
}

/// A new list, with an id derived from its name and made unique against the ones that exist.
///
/// The id is what the file records, so it has to stay stable when the name is edited later; two
/// lists with one id would move each other's files.
pub fn new_list(existing: &[Changelist], name: &str) -> Option<Changelist> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let base: String = name.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let mut id = base.clone();
    let mut n = 2;
    while existing.iter().any(|l| l.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    Some(Changelist { id, name: name.to_string(), comment: String::new() })
}

impl crate::app::App {
    /// Reads the project's change lists.
    pub fn reload_changelists(&mut self) {
        self.changelists = match &self.open {
            Some(open) => crate::changelists::read(&open.root),
            None => ChangelistState::initial(),
        };
    }

    /// Adds a list and writes the file.
    pub fn add_changelist(&mut self, name: String) {
        let Some(open) = &self.open else {
            return;
        };
        let Some(list) = crate::changelists::new_list(&self.changelists.lists, &name) else {
            self.fail(String::from("A list needs a name"));
            return;
        };
        let name = list.name.clone();
        self.changelists.lists.push(list);
        match crate::changelists::write(&open.root, &self.changelists) {
            Ok(()) => self.say(format!("Added the list {name}")),
            Err(e) => self.fail(e),
        }
    }

    /// Moves one file into another list.
    pub fn move_to_changelist(&mut self, path: String, list: String) {
        let Some(open) = &self.open else {
            return;
        };
        // A file in the active list records nothing: that is what "unassigned" means, and storing
        // the active id would keep the file there after the active list moved on.
        if list == self.changelists.active {
            self.changelists.files.remove(&path);
        } else {
            self.changelists.files.insert(path.clone(), list);
        }
        match crate::changelists::write(&open.root, &self.changelists) {
            Ok(()) => self.say(format!("Moved {path}")),
            Err(e) => self.fail(e),
        }
    }

    /// Makes a list the one that receives new changes.
    pub fn activate_changelist(&mut self, id: String) {
        let Some(open) = &self.open else {
            return;
        };
        self.changelists.active = id;
        if let Err(e) = crate::changelists::write(&open.root, &self.changelists) {
            self.fail(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(id: &str, name: &str) -> Changelist {
        Changelist { id: id.into(), name: name.into(), comment: String::new() }
    }

    /// A file with no assignment belongs to the active list — the rule that lets a list be useful
    /// without filing every change the moment it appears.
    #[test]
    fn an_unassigned_file_is_in_the_active_list() {
        let mut state = ChangelistState::initial();
        state.lists.push(list("feature", "Feature"));
        state.active = "feature".into();
        assert_eq!(list_of(&state, "src/main.rs"), "feature");

        state.files.insert("src/main.rs".into(), "default".into());
        assert_eq!(list_of(&state, "src/main.rs"), "default", "an assignment wins over active");
    }

    /// Two lists cannot share an id: they would move each other's files.
    #[test]
    fn a_new_list_gets_a_unique_id() {
        let existing = vec![list("bugfix", "Bugfix")];
        let second = new_list(&existing, "Bugfix").expect("a list");
        assert_eq!(second.name, "Bugfix", "the name may repeat");
        assert_ne!(second.id, "bugfix", "the id may not");
        assert_eq!(second.id, "bugfix-2");
    }

    /// A name becomes a slug for its id, so the id survives the name being edited later.
    #[test]
    fn a_name_becomes_an_id() {
        let none: Vec<Changelist> = Vec::new();
        assert_eq!(new_list(&none, "Work in Progress").expect("list").id, "work-in-progress");
        assert_eq!(new_list(&none, "  spaced  ").expect("list").id, "spaced");
    }

    /// A blank name is no list at all rather than a list called "".
    #[test]
    fn a_blank_name_makes_no_list() {
        let none: Vec<Changelist> = Vec::new();
        assert!(new_list(&none, "").is_none());
        assert!(new_list(&none, "   ").is_none());
    }

    /// The file is read back as written, through the project directory the app uses.
    #[test]
    fn the_state_round_trips_on_disk() {
        let dir = std::env::temp_dir().join(format!("gitrune-changelists-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        let mut state = read(&dir);
        assert_eq!(state.lists.len(), 1, "a project with no file has the default list");
        state.lists.push(list("feature", "Feature"));
        state.files.insert("a.rs".into(), "feature".into());
        write(&dir, &state).expect("write");

        let back = read(&dir);
        assert_eq!(back.lists.len(), 2);
        assert_eq!(back.files.get("a.rs").map(String::as_str), Some("feature"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
