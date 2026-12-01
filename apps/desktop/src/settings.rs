// @author: yangtaiwei
//! The settings model: which pages exist, what each holds, and how a change reaches disk.
//!
//! IDEAs settings are a tree of pages, each a list of dotted keys. The values themselves are
//! `ide_core::settings::Settings`, and the layered read/write is `ide_workspace::SettingsStore`,
//! which already merges defaults → global → project and keeps the user's TOML comments. This
//! module is only the shape the view draws: which pages, in which order, holding which keys.

use ide_core::settings::Settings;
use ide_workspace::settings::{SettingsScope, SettingsStore};

use crate::app::App;

/// What kind of control a setting gets.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A checkbox.
    Bool,
    /// A text field holding a string.
    Text,
    /// A number field.
    Number,
    /// A list of choices, one of which is current.
    Choice,
}

/// One row of a settings page: a dotted key in `Settings`, and how to edit it.
pub struct Field {
    /// IDEA's camelCase path, e.g. `editor.fontSize`.
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
    /// For `Kind::Choice`, the values the user can pick. The empty choice means the default.
    pub choices: &'static [&'static str],
    /// What the setting does, shown under the label in muted text.
    pub hint: &'static str,
    /// Whether the key belongs to the project layer only (project structure, for instance).
    pub project_only: bool,
}

/// One page of the settings tree.
pub struct Page {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub fields: &'static [Field],
}

/// Every page the shell shows, in the tree's order.
///
/// The set is IDEA's, narrowed to what GitRune still has: the code-development pages
/// (inspections, language servers, debugger, terminal) went with the rest of the IDE.
pub const PAGES: &[Page] = &[
    Page {
        id: "general",
        title: "General",
        group: "",
        fields: &[
            Field {
                key: "general.reopenLastProject",
                label: "Reopen the last project",
                kind: Kind::Bool,
                choices: &[],
                hint: "Start where the last session ended.",
                project_only: false,
            },
            Field {
                key: "general.confirmExit",
                label: "Confirm before exiting",
                kind: Kind::Bool,
                choices: &[],
                hint: "Ask before closing the window.",
                project_only: false,
            },
            Field {
                key: "general.openProjectIn",
                label: "Open projects in",
                kind: Kind::Choice,
                choices: &["", "new window", "current window"],
                hint: "Where a newly opened project goes.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "appearance",
        title: "Appearance",
        group: "",
        fields: &[
            Field {
                key: "appearance.theme",
                label: "Theme",
                kind: Kind::Choice,
                choices: &["", "Dark", "Light"],
                hint: "The window's colours.",
                project_only: false,
            },
            Field {
                key: "appearance.locale",
                label: "Language",
                kind: Kind::Choice,
                choices: &["", "en", "zh"],
                hint: "The shell's interface language.",
                project_only: false,
            },
            Field {
                key: "appearance.uiFontSize",
                label: "UI font size",
                kind: Kind::Number,
                choices: &[],
                hint: "Points.",
                project_only: false,
            },
            Field {
                key: "appearance.syncWithOs",
                label: "Sync with the system appearance",
                kind: Kind::Bool,
                choices: &[],
                hint: "Follow the OS light/dark switch.",
                project_only: false,
            },
            Field {
                key: "appearance.accent",
                label: "Accent colour",
                kind: Kind::Text,
                choices: &[],
                hint: "A hex colour, or empty for the theme's own.",
                project_only: false,
            },
            Field {
                key: "appearance.zoom",
                label: "Zoom",
                kind: Kind::Number,
                choices: &[],
                hint: "Scales the whole window; 100 is unzoomed.",
                project_only: false,
            },
            Field {
                key: "appearance.useCustomFont",
                label: "Use a custom UI font",
                kind: Kind::Bool,
                choices: &[],
                hint: "Needs the family below.",
                project_only: false,
            },
            Field {
                key: "appearance.uiFontFamily",
                label: "UI font family",
                kind: Kind::Text,
                choices: &[],
                hint: "Empty keeps the bundled one.",
                project_only: false,
            },
            Field {
                key: "appearance.compactMode",
                label: "Compact mode",
                kind: Kind::Bool,
                choices: &[],
                hint: "Tighter rows and paddings, for a small window.",
                project_only: false,
            },
            Field {
                key: "appearance.contrastScrollbars",
                label: "Contrast scrollbars",
                kind: Kind::Bool,
                choices: &[],
                hint: "Easier to see against a dark background.",
                project_only: false,
            },
            Field {
                key: "appearance.redGreenVision",
                label: "Red-green colour-blind friendly",
                kind: Kind::Bool,
                choices: &[],
                hint: "Moves the change marks away from red and green.",
                project_only: false,
            },
            Field {
                key: "appearance.differentToolWindowBackground",
                label: "Tint tool windows",
                kind: Kind::Bool,
                choices: &[],
                hint: "Gives them a background of their own.",
                project_only: false,
            },
            Field {
                key: "appearance.smallTreeIndents",
                label: "Small tree indents",
                kind: Kind::Bool,
                choices: &[],
                hint: "Narrows the per-level indent in trees.",
                project_only: false,
            },
            Field {
                key: "appearance.fullPathInTitle",
                label: "Full path in the title",
                kind: Kind::Bool,
                choices: &[],
                hint: "The window title shows the project's whole path.",
                project_only: false,
            },
            Field {
                key: "appearance.showToolWindowBars",
                label: "Show tool window bars",
                kind: Kind::Bool,
                choices: &[],
                hint: "The edge strips that open a tool window.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "editor",
        title: "Editor",
        group: "",
        fields: &[
            Field {
                key: "editor.fontFamily",
                label: "Font family",
                kind: Kind::Text,
                choices: &[],
                hint: "Empty uses the bundled mono face.",
                project_only: false,
            },
            Field {
                key: "editor.fontSize",
                label: "Font size",
                kind: Kind::Number,
                choices: &[],
                hint: "Points.",
                project_only: false,
            },
            Field {
                key: "editor.tabSize",
                label: "Tab size",
                kind: Kind::Number,
                choices: &[],
                hint: "Spaces per tab.",
                project_only: false,
            },
            Field {
                key: "editor.softWrap",
                label: "Soft wrap",
                kind: Kind::Bool,
                choices: &[],
                hint: "Wrap long lines at the pane's edge.",
                project_only: false,
            },
            Field {
                key: "editor.showWhitespace",
                label: "Show whitespace",
                kind: Kind::Bool,
                choices: &[],
                hint: "Draw spaces and tabs.",
                project_only: false,
            },
            Field {
                key: "editor.ligatures",
                label: "Ligatures",
                kind: Kind::Bool,
                choices: &[],
                hint: "Needs a font that has them.",
                project_only: false,
            },
            Field {
                key: "editor.rainbowBrackets",
                label: "Rainbow brackets",
                kind: Kind::Bool,
                choices: &[],
                hint: "Colours nested brackets by depth.",
                project_only: false,
            },
            Field {
                key: "editor.stickyScroll",
                label: "Sticky scroll",
                kind: Kind::Bool,
                choices: &[],
                hint: "Keeps the enclosing block's title at the top.",
                project_only: false,
            },
            Field {
                key: "editor.semanticHighlighting",
                label: "Semantic highlighting",
                kind: Kind::Bool,
                choices: &[],
                hint: "Colour by what a name means, not only by its syntax.",
                project_only: false,
            },
            Field {
                key: "editor.inlayHints",
                label: "Inlay hints",
                kind: Kind::Bool,
                choices: &[],
                hint: "Show inferred types inline.",
                project_only: false,
            },
            Field {
                key: "editor.formatOnSave",
                label: "Format on save",
                kind: Kind::Bool,
                choices: &[],
                hint: "Runs the formatter when the file is written.",
                project_only: false,
            },
            Field {
                key: "editor.insertSpaces",
                label: "Insert spaces",
                kind: Kind::Bool,
                choices: &[],
                hint: "Tab presses insert spaces rather than a tab.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "vcs.git",
        title: "Git",
        group: "Version Control",
        fields: &[
            Field {
                key: "vcs.git.executable",
                label: "Git executable",
                kind: Kind::Text,
                choices: &[],
                hint: "Empty finds git on the PATH.",
                project_only: false,
            },
            Field {
                key: "vcs.git.updateMethod",
                label: "Update method",
                kind: Kind::Choice,
                choices: &["", "merge", "rebase"],
                hint: "Used by Update Project.",
                project_only: false,
            },
            Field {
                key: "vcs.git.inlineBlame",
                label: "Inline blame",
                kind: Kind::Bool,
                choices: &[],
                hint: "Show who last touched a line.",
                project_only: false,
            },
            Field {
                key: "vcs.git.warnDetachedHead",
                label: "Warn on a detached HEAD",
                kind: Kind::Bool,
                choices: &[],
                hint: "Commits made there are easy to lose.",
                project_only: false,
            },
            Field {
                key: "vcs.git.incomingCheck",
                label: "Check for incoming commits",
                kind: Kind::Choice,
                choices: &["", "auto", "always", "never"],
                hint: "When to look for commits to pull.",
                project_only: false,
            },
            Field {
                key: "vcs.git.autoUpdateOnPushRejected",
                label: "Update on a rejected push",
                kind: Kind::Bool,
                choices: &[],
                hint: "A non-fast-forward push updates the branch and tries again.",
                project_only: false,
            },
            Field {
                key: "vcs.git.protectedBranches",
                label: "Protected branches",
                kind: Kind::Text,
                choices: &[],
                hint: "Globs, separated by ; or ,. Force push to them is refused.",
                project_only: false,
            },
            Field {
                key: "vcs.git.signOff",
                label: "Sign off commits",
                kind: Kind::Bool,
                choices: &[],
                hint: "Add a Signed-off-by line, as the repository may require.",
                project_only: false,
            },
            Field {
                key: "vcs.git.showPushDialog",
                label: "Show the Push dialog",
                kind: Kind::Bool,
                choices: &[],
                hint: "Off pushes as soon as Commit and Push is chosen.",
                project_only: false,
            },
            Field {
                key: "vcs.git.pushDialogOnlyProtected",
                label: "The dialog only for protected branches",
                kind: Kind::Bool,
                choices: &[],
                hint: "Needs Show the Push dialog. Elsewhere a push goes straight out.",
                project_only: false,
            },
            Field {
                key: "vcs.git.combineStashAndShelf",
                label: "One tab for stashes and shelves",
                kind: Kind::Bool,
                choices: &[],
                hint: "Off keeps them apart, as IDEA does by default.",
                project_only: false,
            },
            Field {
                key: "vcs.git.warnCrlf",
                label: "Warn about line endings",
                kind: Kind::Bool,
                choices: &[],
                hint: "A file whose endings differ from the repository's is worth a word.",
                project_only: false,
            },
            Field {
                key: "vcs.git.warnLargeFiles",
                label: "Warn about large files",
                kind: Kind::Bool,
                choices: &[],
                hint: "Ask before committing above the size below.",
                project_only: false,
            },
            Field {
                key: "vcs.git.largeFileMb",
                label: "Large file size (MB)",
                kind: Kind::Number,
                choices: &[],
                hint: "The threshold the warning uses.",
                project_only: false,
            },
            Field {
                key: "vcs.git.warnBadFileNames",
                label: "Warn about bad file names",
                kind: Kind::Bool,
                choices: &[],
                hint: "Names Windows rejects, or that differ only in case.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "vcs.commit",
        title: "Commit",
        group: "Version Control",
        fields: &[
            Field {
                key: "vcs.commit.limitSubject",
                label: "Limit the subject length",
                kind: Kind::Bool,
                choices: &[],
                hint: "Warn when the subject line is too long.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.subjectLimit",
                label: "Subject limit",
                kind: Kind::Number,
                choices: &[],
                hint: "Characters, counted rather than bytes.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.blankLineAfterSubject",
                label: "Require a blank line after the subject",
                kind: Kind::Bool,
                choices: &[],
                hint: "IDEA's convention for a message with a body.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.nonModal",
                label: "Commit from a non-modal window",
                kind: Kind::Bool,
                choices: &[],
                hint: "Leave the commit window open while doing other work.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.clearInitialMessage",
                label: "Clear the message after committing",
                kind: Kind::Bool,
                choices: &[],
                hint: "Start the next commit with an empty field.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.analyzeCode",
                label: "Analyze code",
                kind: Kind::Bool,
                choices: &[],
                hint: "Run the inspection before committing.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.checkTodo",
                label: "Check TODO",
                kind: Kind::Bool,
                choices: &[],
                hint: "Look for leftover TODO comments in the change.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.reformat",
                label: "Reformat code",
                kind: Kind::Bool,
                choices: &[],
                hint: "Format what the commit touches.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.optimizeImports",
                label: "Optimize imports",
                kind: Kind::Bool,
                choices: &[],
                hint: "Drop unused ones before committing.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.cleanup",
                label: "Clean up",
                kind: Kind::Bool,
                choices: &[],
                hint: "Apply the code cleanup profile.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.limitBody",
                label: "Limit the body length",
                kind: Kind::Bool,
                choices: &[],
                hint: "Warn when the message body runs past the line count below.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.bodyLimit",
                label: "Body line limit",
                kind: Kind::Number,
                choices: &[],
                hint: "The line count the warning uses.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.showRightMargin",
                label: "Show the right margin",
                kind: Kind::Bool,
                choices: &[],
                hint: "Draw the limit while typing.",
                project_only: false,
            },
            Field {
                key: "vcs.commit.wrapAtMargin",
                label: "Wrap at the margin",
                kind: Kind::Bool,
                choices: &[],
                hint: "Break long lines instead of letting them run past.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "vcs.confirmation",
        title: "Confirmation",
        group: "Version Control",
        fields: &[
            Field {
                key: "vcs.confirmation.showUpdateOptions",
                label: "Ask which update method to use",
                kind: Kind::Bool,
                choices: &[],
                hint: "Show the merge/rebase choice on Update Project.",
                project_only: false,
            },
            Field {
                key: "vcs.confirmation.confirmDropCommits",
                label: "Confirm before dropping commits",
                kind: Kind::Bool,
                choices: &[],
                hint: "A reset or rebase can lose work.",
                project_only: false,
            },
            Field {
                key: "vcs.confirmation.onCreate",
                label: "On file creation",
                kind: Kind::Choice,
                choices: &["", "ask", "add", "none"],
                hint: "Whether to offer adding a new file to Git.",
                project_only: false,
            },
            Field {
                key: "vcs.confirmation.onDelete",
                label: "On file deletion",
                kind: Kind::Choice,
                choices: &["", "ask", "remove", "none"],
                hint: "Whether to offer removing a deleted file from Git.",
                project_only: false,
            },
            Field {
                key: "vcs.confirmation.onPatchCreated",
                label: "On patch creation",
                kind: Kind::Choice,
                choices: &["", "ask", "add", "none"],
                hint: "Whether to offer adding a created patch to Git.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "vcs.shelf",
        title: "Shelf",
        group: "Version Control",
        fields: &[Field {
            key: "vcs.shelf.removeApplied",
            label: "Remove a shelf after unshelving it",
            kind: Kind::Bool,
            choices: &[],
            hint: "Apply and delete in one step.",
            project_only: false,
        }],
    },
    Page {
        id: "vcs",
        title: "Version Control",
        group: "",
        fields: &[
            Field {
                key: "vcs.showDirtyDirectories",
                label: "Show changed folders in the tree",
                kind: Kind::Bool,
                choices: &[],
                hint: "Colour a folder that holds changed files.",
                project_only: false,
            },
            Field {
                key: "vcs.limitHistory",
                label: "Limit the number of history entries",
                kind: Kind::Bool,
                choices: &[],
                hint: "Stop a file's history after the limit.",
                project_only: false,
            },
            Field {
                key: "vcs.historyLimit",
                label: "History limit",
                kind: Kind::Number,
                choices: &[],
                hint: "Commits shown for one file.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "files",
        title: "Files",
        group: "",
        fields: &[
            Field {
                key: "files.autoSave",
                label: "Auto-save",
                kind: Kind::Bool,
                choices: &[],
                hint: "Write unsaved files as you work.",
                project_only: false,
            },
            Field {
                key: "files.syncOnFocus",
                label: "Save when the window loses focus",
                kind: Kind::Bool,
                choices: &[],
                hint: "Only with auto-save on.",
                project_only: false,
            },
            Field {
                key: "files.trimTrailingWhitespace",
                label: "Trim trailing whitespace on save",
                kind: Kind::Bool,
                choices: &[],
                hint: "Removes whitespace at the end of lines.",
                project_only: false,
            },
            Field {
                key: "files.ensureFinalNewline",
                label: "Ensure a final newline on save",
                kind: Kind::Bool,
                choices: &[],
                hint: "POSIX text files end with one.",
                project_only: false,
            },
            Field {
                key: "files.localHistoryDays",
                label: "Keep local history (days)",
                kind: Kind::Number,
                choices: &[],
                hint: "How long a file's own revisions are kept.",
                project_only: false,
            },
            Field {
                key: "files.localHistoryMaxMb",
                label: "Local history size (MB)",
                kind: Kind::Number,
                choices: &[],
                hint: "The cap on what that history may use.",
                project_only: false,
            },
        ],
    },
    Page {
        id: "notifications",
        title: "Notifications",
        group: "",
        fields: &[
            Field {
                key: "notifications.balloons",
                label: "Show notifications",
                kind: Kind::Bool,
                choices: &[],
                hint: "Results of background operations.",
                project_only: false,
            },
            Field {
                key: "notifications.sound",
                label: "Play a sound",
                kind: Kind::Bool,
                choices: &[],
                hint: "With each notification.",
                project_only: false,
            },
        ],
    },
];

/// Every page's parent chain, for the tree the settings window draws: a page whose id extends
/// another's goes under it, the way IDEA nests `vcs.commit` under `vcs`.
pub fn parent_of(id: &str) -> Option<&'static str> {
    PAGES.iter().map(|p| p.id).filter(|candidate| id.starts_with(candidate) && *candidate != id).max_by_key(|c| c.len())
}

/// The pages whose title contains `needle`, or whose fields' labels do — IDEA's settings search
/// finds a page by one of its settings, not only by its name.
pub fn search(needle: &str) -> Vec<&'static Page> {
    let needle = needle.to_ascii_lowercase();
    PAGES
        .iter()
        .filter(|p| {
            p.title.to_ascii_lowercase().contains(&needle)
                || p.fields.iter().any(|f| {
                    f.label.to_ascii_lowercase().contains(&needle) || f.key.to_ascii_lowercase().contains(&needle)
                })
        })
        .collect()
}

/// Reads one setting's current value as text, for a field to show.
pub fn value_text(settings: &Settings, key: &str) -> String {
    let json = serde_json::to_value(settings).unwrap_or_default();
    let mut cursor = &json;
    for part in key.split('.') {
        match cursor.get(part) {
            Some(next) => cursor = next,
            None => return String::new(),
        }
    }
    match cursor {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl App {
    /// Opens the settings window on `page`, reading the effective settings first.
    pub fn open_settings(&mut self, page: &'static str) {
        self.settings_page = Some(page.to_string());
        self.settings_filter.clear();
        self.settings_error = None;
        self.reload_settings();
        self.seed_edits();
    }

    /// Fills the edit buffers from the current values, for every field a text control shows.
    pub(crate) fn seed_edits(&mut self) {
        let Some(values) = &self.settings else {
            return;
        };
        let mut edits = std::collections::BTreeMap::new();
        for page in PAGES {
            for field in page.fields {
                if matches!(field.kind, Kind::Text | Kind::Number) {
                    edits.insert(field.key.to_string(), rune::TextEdit::new(value_text(values, field.key)));
                }
            }
        }
        self.settings_edits = edits;
    }

    /// Commits a text or number field's buffer to the store.
    ///
    /// It runs on submit (Return) rather than per keystroke: a half-typed font size or port is
    /// not a value, and `SettingsStore::set` validates types.
    pub fn commit_edit(&mut self, key: &str, number: bool) {
        let Some(edit) = self.settings_edits.get(key) else {
            return;
        };
        let text = edit.text.trim().to_string();
        if number {
            match text.parse::<f64>() {
                Ok(n) => self.set_setting(key, serde_json::json!(n)),
                Err(_) => self.settings_error = Some(format!("{text:?} is not a number")),
            }
        } else {
            self.set_setting(key, serde_json::Value::String(text));
        }
    }

    pub fn close_settings(&mut self) {
        self.settings_page = None;
        self.settings_filter.clear();
        self.settings_error = None;
    }

    /// Reads the merged settings through the store the shell holds.
    pub fn reload_settings(&mut self) {
        let Some(store) = &self.settings_store else {
            return;
        };
        let effective = store.effective();
        // The commit checks are derived state: they read the same file this just read, so
        // deriving them here is what makes the Commit page's switches take effect at once
        // rather than at the next start.
        self.rules = crate::git::MessageRules::from_settings(&effective);
        self.settings = Some(effective);
    }

    /// Switches which layer writes go to.
    pub fn set_settings_scope(&mut self, scope: SettingsScope) {
        self.settings_scope = scope;
        self.reload_settings();
        self.seed_edits();
    }

    /// Writes one dotted key and re-reads what the store now resolves.
    pub fn set_setting(&mut self, key: &str, value: serde_json::Value) {
        let Some(store) = &self.settings_store else {
            return;
        };
        // A project that is not open has no project layer; the store rejects the write and the
        // error lands under the field.
        match store.set(self.settings_scope, key, value) {
            Ok(effective) => {
                self.settings = Some(effective);
                self.settings_error = None;
            }
            Err(e) => self.settings_error = Some(e.to_string()),
        }
    }
}

/// Builds the shell's settings store for `root`, if a config directory can be found.
///
/// The store is layered, so it must know both the user's config directory and the project; a
/// shell with no writable config directory simply goes without settings rather than guessing.
pub fn open_store(root: Option<&std::path::Path>) -> Option<SettingsStore> {
    let config = config_dir()?;
    Some(SettingsStore::load(&config, root))
}

/// The config directory, for the trust store that lives beside the settings.
pub fn config_dir_for_trust() -> Option<std::path::PathBuf> {
    config_dir()
}

/// The user's GitRune config directory: the platform's config root plus the app's identifier.
fn config_dir() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))?;
    Some(base.join("dev.gitrune.app"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every page id is unique: the tree and the search both key on it.
    #[test]
    fn page_ids_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for p in PAGES {
            assert!(seen.insert(p.id), "duplicate page id {}", p.id);
        }
    }

    /// And every field key is unique across pages, since a key names exactly one setting.
    #[test]
    fn field_keys_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for p in PAGES {
            for f in p.fields {
                assert!(seen.insert(f.key), "duplicate field key {}", f.key);
            }
        }
    }

    /// A choice field has something to choose; a text or number field does not.
    #[test]
    fn choice_fields_have_choices() {
        for p in PAGES {
            for f in p.fields {
                if f.kind == Kind::Choice {
                    assert!(!f.choices.is_empty(), "{} is a choice with no choices", f.key);
                } else {
                    assert!(f.choices.is_empty(), "{} is not a choice but lists some", f.key);
                }
            }
        }
    }

    /// A page whose id extends another's nests under it: `vcs.commit` under `vcs`.
    #[test]
    fn a_page_nests_under_the_page_its_id_extends() {
        assert_eq!(parent_of("vcs.commit"), Some("vcs"));
        assert_eq!(parent_of("vcs.git"), Some("vcs"));
        assert_eq!(parent_of("appearance"), None, "a top-level page has no parent");
    }

    /// Every field's key exists in `Settings`; a key the store does not know is rejected at write
    /// time with "unknown setting", which is how the first version of this page was wrong.
    #[test]
    fn every_field_key_exists_in_settings() {
        let json = serde_json::to_value(Settings::default()).expect("settings serialize");
        for page in PAGES {
            for field in page.fields {
                let mut cursor = &json;
                let mut found = true;
                for part in field.key.split('.') {
                    match cursor.get(part) {
                        Some(next) => cursor = next,
                        None => {
                            found = false;
                            break;
                        }
                    }
                }
                assert!(found, "{} on page {} is not a Settings key", field.key, page.id);
            }
        }
    }

    /// The search finds a page by its own title and by one of its settings' labels.
    #[test]
    fn search_matches_titles_and_field_labels() {
        assert!(search("appearance").iter().any(|p| p.id == "appearance"));
        let by_field = search("subject");
        assert!(by_field.iter().any(|p| p.id == "vcs.commit"), "a field label should find its page");
        assert!(search("zzzz").is_empty());
    }

    /// Reading a value out of the settings follows the dotted key.
    #[test]
    fn value_text_reads_a_dotted_key() {
        let settings = Settings::default();
        // A default that always exists, so the test does not depend on one page's default.
        let text = value_text(&settings, "editor.fontSize");
        assert!(!text.is_empty(), "fontSize has a default");
        assert_eq!(value_text(&settings, "no.such.key"), "");
    }
}
