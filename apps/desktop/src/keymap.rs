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
    /// Starts capturing the next press for `action`.
    pub fn capture_binding(&mut self, action: &'static str) {
        self.capturing = Some(action);
        self.settings_error = None;
    }

    pub fn cancel_capture(&mut self) {
        self.capturing = None;
    }

    /// Turns a captured press into an override for the action being captured.
    ///
    /// It writes `keymapOverrides.<action>` and re-reads; Escape cancels rather than binding,
    /// which is the only way out without clicking.
    pub fn finish_capture(&mut self, chord: Option<String>) {
        let Some(action) = self.capturing.take() else {
            return;
        };
        match chord {
            Some(chord) => {
                // The same dotted-key limit the reset works around: `keymapOverrides.vcs.commit`
                // would split into three segments, so the table is edited directly.
                match self.write_override(action, Some(chord)) {
                    Ok(()) => {
                        self.settings_error = None;
                        self.reload_settings();
                        self.seed_edits();
                    }
                    Err(e) => self.settings_error = Some(e),
                }
            }
            None => {
                self.settings_error = Some(String::from("That key cannot be a shortcut; Escape cancels."));
            }
        }
    }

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
        match edit_overrides(file, action, None) {
            Ok(()) => {
                self.reload_settings();
                self.seed_edits();
                self.settings_error = None;
            }
            Err(e) => self.settings_error = Some(e),
        }
    }
}

impl crate::app::App {
    /// Sets (`Some`) or drops (`None`) one map entry of `keymapOverrides` by editing the layer.
    fn write_override(&self, action: &str, chord: Option<String>) -> Result<(), String> {
        let Some(store) = &self.settings_store else {
            return Err(String::from("no settings store"));
        };
        let Some(file) = store.file(self.settings_scope) else {
            return Err(String::from("no settings file for this scope"));
        };
        edit_overrides(file, action, chord)
    }
}

/// Sets or drops `keymapOverrides.<action>` in a settings file.
///
/// An action id contains dots, so the store's dotted-key writer cannot address one map entry; this
/// edits the table directly and removes it when it empties.
fn edit_overrides(file: &std::path::Path, action: &str, chord: Option<String>) -> Result<(), String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let mut doc: toml_edit::DocumentMut =
        text.parse().map_err(|e| format!("{} is not valid TOML: {e}", file.display()))?;
    if doc.get("keymapOverrides").is_none() {
        doc["keymapOverrides"] = toml_edit::Item::Table(toml_edit::Table::new());
    }
    let overrides =
        doc["keymapOverrides"].as_table_like_mut().ok_or_else(|| String::from("keymapOverrides is not a table"))?;
    match chord {
        Some(chord) => {
            let mut list = toml_edit::Array::new();
            list.push(chord);
            overrides.insert(action, toml_edit::Item::Value(toml_edit::Value::Array(list)));
        }
        None => {
            overrides.remove(action);
        }
    }
    if overrides.is_empty() {
        doc.remove("keymapOverrides");
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(file, doc.to_string()).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(())
}

/// The chord text for a captured key press, in the shape `keymapOverrides` stores.
///
/// `None` for a press that cannot be a shortcut: a lone character typed without the primary
/// modifier (which would shadow typing wherever the list has focus), or a bare modifier.
pub fn chord_from_press(key: &rune::Key, mods: rune::Mods) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    if mods.cmd {
        parts.push("Meta");
    }
    if mods.ctrl && !mods.cmd {
        parts.push("Ctrl");
    }
    if mods.alt {
        parts.push("Alt");
    }
    if mods.shift {
        parts.push("Shift");
    }

    let name = match key {
        // Return and Tab arrive as text; they are keys, not characters, and writing "\r" into a
        // binding would give a chord no key can produce.
        rune::Key::Text(t) if t == "\r" => String::from("Enter"),
        rune::Key::Text(t) if t == "\t" => String::from("Tab"),
        rune::Key::Text(t) if t.chars().count() == 1 => {
            let c = t.chars().next()?;
            // A bare character with no modifier would be a shortcut for every keystroke.
            if parts.is_empty() {
                return None;
            }
            c.to_ascii_uppercase().to_string()
        }
        rune::Key::Command(c) => c.to_ascii_uppercase().to_string(),
        rune::Key::Enter => String::from("Enter"),
        rune::Key::Escape | rune::Key::Backspace => return None,
        rune::Key::Delete => String::from("Delete"),
        rune::Key::Left => String::from("Left"),
        rune::Key::Right => String::from("Right"),
        rune::Key::Up => String::from("Up"),
        rune::Key::Down => String::from("Down"),
        rune::Key::Home => String::from("Home"),
        rune::Key::End => String::from("End"),
        rune::Key::PageUp => String::from("PageUp"),
        rune::Key::PageDown => String::from("PageDown"),
        rune::Key::Tab => String::from("Tab"),
        _ => return None,
    };

    let mut chord = parts.join("+");
    if !chord.is_empty() {
        chord.push('+');
    }
    chord.push_str(&name);
    Some(chord)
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

    /// A captured press becomes the chord text the settings file stores.
    #[test]
    fn a_press_becomes_a_chord() {
        use rune::{Key, Mods};
        let with = |cmd: bool, shift: bool| Mods { shift, cmd, alt: false, ctrl: false, logo: false };
        assert_eq!(chord_from_press(&Key::Text("j".into()), with(true, true)).as_deref(), Some("Meta+Shift+J"));
        assert_eq!(chord_from_press(&Key::Text("r".into()), with(true, false)).as_deref(), Some("Meta+R"));
        assert_eq!(chord_from_press(&Key::Down, Mods::default()).as_deref(), Some("Down"));
        assert_eq!(chord_from_press(&Key::Text("\r".into()), with(true, false)).as_deref(), Some("Meta+Enter"));
    }

    /// A lone character is not a shortcut: binding `j` would make every keystroke in the list run
    /// a command. Escape and Backspace are cancels, not bindings.
    #[test]
    fn a_press_that_cannot_bind() {
        use rune::{Key, Mods};
        assert!(chord_from_press(&Key::Text("j".into()), Mods::default()).is_none());
        assert!(chord_from_press(&Key::Escape, Mods::default()).is_none());
        assert!(chord_from_press(&Key::Backspace, Mods::default()).is_none());
    }

    /// The modifiers are written in one order, so two captures of the same press compare equal.
    #[test]
    fn modifier_order_is_fixed() {
        use rune::{Key, Mods};
        let mods = Mods { shift: true, cmd: true, alt: true, ctrl: true, logo: false };
        // Meta is the primary modifier, so Ctrl is not written beside it.
        assert_eq!(chord_from_press(&Key::Text("k".into()), mods).as_deref(), Some("Meta+Alt+Shift+K"));
    }

    #[test]
    fn search_matches_titles_and_chords() {
        let all = bindings(&Settings::default());
        assert!(search(&all, "commit").iter().any(|b| b.command.name == "vcs.commit"));
        assert!(!search(&all, "⌘R").is_empty(), "a chord finds its action");
        assert!(search(&all, "zzz").is_empty());
    }
}
