// @author: yangtaiwei
//! Key bindings: the keymap preset, the per-action overrides, and the table the settings page
//! draws.
//!
//! `ide_core::settings::Settings` holds a preset name (`keymap`) and overrides
//! (`keymapOverrides`: action id → chords, an empty list unbinding). This module joins those with
//! the command registry, so the page lists every action the shell has with the binding that is
//! actually in force.

use ide_core::settings::Settings;

use crate::commands::{self, Command, Shortcut};

/// One action's binding as the page shows it.
pub struct Binding {
    pub command: &'static Command,
    /// The chords in force: the override when the user set one, else the command's default.
    pub chords: Vec<String>,
    /// Whether an override is set, which is what "Reset" removes.
    pub overridden: bool,
}

/// The bindings `settings` resolves to, one per command, in the registry's order.
pub fn bindings(settings: &Settings) -> Vec<Binding> {
    commands::COMMANDS
        .iter()
        .map(|command| {
            let override_chords = settings.keymap_overrides.get(command.name);
            let overridden = override_chords.is_some();
            let chords = match override_chords {
                Some(list) => list.clone(),
                None => command.shortcut.map(|s| vec![s.label()]).unwrap_or_default(),
            };
            Binding { command, chords, overridden }
        })
        .collect()
}

/// The presets IDEA offers. Only the two the shell knows how to honour.
pub const PRESETS: &[&str] = &["intellij", "eclipse"];

/// A shortcut's chord text, as `keymapOverrides` stores it (`Meta+Shift+O`, space-separated for a
/// two-stroke chord).
pub fn chord_of(shortcut: Shortcut) -> String {
    match shortcut {
        Shortcut::Command(c) => format!("Meta+{}", c.to_ascii_uppercase()),
        Shortcut::CommandEnter => String::from("Meta+Enter"),
        Shortcut::Up => String::from("Up"),
        Shortcut::Down => String::from("Down"),
    }
}

/// The bindings whose action title contains `needle`, for the page's search.
pub fn search<'a>(bindings: &'a [Binding], needle: &str) -> Vec<&'a Binding> {
    let needle = needle.to_ascii_lowercase();
    bindings
        .iter()
        .filter(|b| {
            b.command.title.to_ascii_lowercase().contains(&needle)
                || b.chords.iter().any(|c| c.to_ascii_lowercase().contains(&needle))
        })
        .collect()
}

impl crate::app::App {
    /// Unbinds an action: the override becomes an empty list, which `Settings` documents as
    /// "unbound".
    pub fn clear_binding(&mut self, action: &str) {
        self.set_setting(action_key(action).as_str(), serde_json::json!([]));
        self.reload_settings();
    }

    /// Restores an action's binding to the command's default by removing its override.
    ///
    /// The store's dotted-key writer splits on every `.`, and an action id contains dots
    /// (`vcs.commit`), so `keymapOverrides.vcs.commit` would become four path segments rather
    /// than one map entry. Removing an override therefore edits the file directly: the layer is
    /// read, the one entry dropped, and the table written back. It costs the comments on that
    /// one table, which is the honest trade for a correct restore.
    pub fn reset_binding(&mut self, action: &str) {
        let Some(store) = &self.settings_store else {
            return;
        };
        let Some(file) = store.file(self.settings_scope) else {
            return;
        };
        match remove_override(file, action) {
            Ok(()) => {
                self.reload_settings();
                self.seed_edits();
                self.settings_error = None;
            }
            Err(e) => self.settings_error = Some(e),
        }
    }
}

/// Drops `keymapOverrides.<action>` from a settings file, leaving the rest alone.
fn remove_override(file: &std::path::Path, action: &str) -> Result<(), String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let mut doc: toml_edit::DocumentMut =
        text.parse().map_err(|e| format!("{} is not valid TOML: {e}", file.display()))?;
    let Some(overrides) = doc.get_mut("keymapOverrides").and_then(|i| i.as_table_like_mut()) else {
        return Ok(());
    };
    overrides.remove(action);
    // An empty table is noise; drop it so the file reads as it did before the override.
    if overrides.is_empty() {
        doc.remove("keymapOverrides");
    }
    std::fs::write(file, doc.to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(())
}

/// The dotted settings key for one action's override.
fn action_key(action: &str) -> String {
    format!("keymapOverrides.{action}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_with_a_default_shows_its_label() {
        let settings = Settings::default();
        let all = bindings(&settings);
        let commit = all.iter().find(|b| b.command.name == "vcs.commit").expect("commit is registered");
        assert_eq!(commit.chords, vec![String::from("⌘↩")]);
        assert!(!commit.overridden);
    }

    /// An override replaces the default rather than adding to it.
    #[test]
    fn an_override_replaces_the_default() {
        let mut settings = Settings::default();
        settings.keymap_overrides.insert("vcs.commit".into(), vec!["Meta+Shift+C".into()]);
        let all = bindings(&settings);
        let commit = all.iter().find(|b| b.command.name == "vcs.commit").expect("registered");
        assert_eq!(commit.chords, vec![String::from("Meta+Shift+C")]);
        assert!(commit.overridden);
    }

    /// An empty override is "unbound", which the table shows as no chords rather than as the
    /// default.
    #[test]
    fn an_empty_override_unbinds() {
        let mut settings = Settings::default();
        settings.keymap_overrides.insert("vcs.push".into(), Vec::new());
        let all = bindings(&settings);
        let push = all.iter().find(|b| b.command.name == "vcs.push").expect("registered");
        assert!(push.chords.is_empty());
        assert!(push.overridden);
    }

    /// Every command appears once, so the page lists the whole registry.
    #[test]
    fn every_command_is_listed() {
        let all = bindings(&Settings::default());
        assert_eq!(all.len(), commands::COMMANDS.len());
    }

    #[test]
    fn chord_text_matches_the_settings_shape() {
        assert_eq!(chord_of(Shortcut::Command('r')), "Meta+R");
        assert_eq!(chord_of(Shortcut::CommandEnter), "Meta+Enter");
        assert_eq!(chord_of(Shortcut::Down), "Down");
    }

    #[test]
    fn search_matches_titles_and_chords() {
        let all = bindings(&Settings::default());
        assert!(search(&all, "commit").iter().any(|b| b.command.name == "vcs.commit"));
        assert!(!search(&all, "⌘R").is_empty(), "a chord finds its action");
        assert!(search(&all, "zzz").is_empty());
    }
}
