// @author: yangtaiwei
//! What a commit does to the files it stages, before they are staged.
//!
//! IDEA's Commit panel has Reformat, Optimize imports, Clean up and the file-level "Trim trailing
//! whitespace" / "Ensure a final newline". This shell has no formatter, so the two that need only
//! the bytes are here: a text file's trailing spaces and its final newline.
//!
//! Nothing here decides *whether* to change a file — the settings do — and nothing rewrites a
//! file it cannot read as text: a binary or undecodable file is left exactly as it is.

use std::path::Path;

/// What a cleanup did to one file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The bytes are what they were.
    Unchanged,
    /// Trailing whitespace was removed from at least one line.
    Trimmed,
    /// A final newline was added.
    AddedNewline,
    /// Both.
    Both,
}

impl Change {
    pub fn happened(self) -> bool {
        self != Change::Unchanged
    }

    /// The word the status line uses.
    pub fn label(self) -> &'static str {
        match self {
            Change::Unchanged => "unchanged",
            Change::Trimmed => "trimmed trailing whitespace",
            Change::AddedNewline => "added a final newline",
            Change::Both => "trimmed whitespace and added a final newline",
        }
    }
}

/// The rules a commit applies, from the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    pub trim_trailing_whitespace: bool,
    pub ensure_final_newline: bool,
}

impl Rules {
    pub fn from_settings(settings: &ide_core::settings::Settings) -> Self {
        Self {
            trim_trailing_whitespace: settings.files.trim_trailing_whitespace,
            ensure_final_newline: settings.files.ensure_final_newline,
        }
    }

    /// Whether there is anything to do at all, so a commit with both off reads no files.
    pub fn is_empty(self) -> bool {
        !self.trim_trailing_whitespace && !self.ensure_final_newline
    }
}

/// Applies `rules` to `text`, returning the new text and what changed.
///
/// The line endings are kept: a file with CRLF keeps CRLF, because converting them would be a
/// much larger change than the one that was asked for.
pub fn clean_text(text: &str, rules: Rules) -> (String, Change) {
    let crlf = text.contains("\r\n");
    let (newline, body) = if crlf { ("\r\n", text.replace("\r\n", "\n")) } else { ("\n", text.to_string()) };

    // An empty text has no lines at all. `"".split('\n')` yields one empty string, and calling
    // that a line would make "ensure a final newline" turn an empty file into a single newline.
    if body.is_empty() {
        return (String::new(), Change::Unchanged);
    }

    let mut trimmed = false;
    let mut lines: Vec<String> = body
        .split('\n')
        .map(|line| {
            if rules.trim_trailing_whitespace {
                let cut = line.trim_end();
                if cut.len() != line.len() {
                    trimmed = true;
                }
                cut.to_string()
            } else {
                line.to_string()
            }
        })
        .collect();

    // `split` on a text ending in a newline leaves one empty last line; that line is the
    // newline, not content, so it is dropped before the final-newline rule looks at the text.
    let had_final_newline = body.ends_with('\n');
    if had_final_newline {
        lines.pop();
    }

    let mut added = false;
    let mut out = lines.join(newline);
    let want_final_newline = rules.ensure_final_newline && !lines.is_empty();
    if want_final_newline {
        if !had_final_newline {
            added = true;
        }
        out.push_str(newline);
    } else if had_final_newline {
        // Not asked to ensure one, but the file had one: keep it.
        out.push_str(newline);
    }

    let change = match (trimmed, added) {
        (true, true) => Change::Both,
        (true, false) => Change::Trimmed,
        (false, true) => Change::AddedNewline,
        (false, false) => Change::Unchanged,
    };
    (out, change)
}

/// Applies `rules` to one file on disk.
///
/// A file that cannot be read as UTF-8 is left alone: editing bytes we cannot decode would
/// corrupt it, and a commit should not be the place that happens.
pub fn clean_file(path: &Path, rules: Rules) -> Result<Change, String> {
    if rules.is_empty() {
        return Ok(Change::Unchanged);
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(Change::Unchanged);
    };
    let Ok(text) = std::str::from_utf8(&bytes) else {
        return Ok(Change::Unchanged);
    };
    let (out, change) = clean_text(text, rules);
    if change.happened() {
        std::fs::write(path, out).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(change)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trim_only() -> Rules {
        Rules { trim_trailing_whitespace: true, ensure_final_newline: false }
    }

    fn newline_only() -> Rules {
        Rules { trim_trailing_whitespace: false, ensure_final_newline: true }
    }

    fn both() -> Rules {
        Rules { trim_trailing_whitespace: true, ensure_final_newline: true }
    }

    /// Trailing spaces and tabs go; a line's own indentation stays.
    #[test]
    fn trailing_whitespace_is_removed_not_indentation() {
        let (out, change) = clean_text("  indented  \n\ttabbed\t\nplain\n", trim_only());
        assert_eq!(out, "  indented\n\ttabbed\nplain\n");
        assert_eq!(change, Change::Trimmed);
    }

    /// The final-newline rule adds one when it is missing and never doubles it.
    #[test]
    fn a_final_newline_is_added_once() {
        let (out, change) = clean_text("a\nb", newline_only());
        assert_eq!(out, "a\nb\n");
        assert_eq!(change, Change::AddedNewline);

        let (again, change) = clean_text(&out, newline_only());
        assert_eq!(again, "a\nb\n");
        assert_eq!(change, Change::Unchanged, "a file that already ends in a newline is left alone");
    }

    /// A file that already obeys the rules comes back byte for byte, so the commit does not
    /// touch files it has nothing to say about.
    #[test]
    fn a_clean_file_is_unchanged() {
        let (out, change) = clean_text("a\nb\n", both());
        assert_eq!(out, "a\nb\n");
        assert_eq!(change, Change::Unchanged);
    }

    /// CRLF stays CRLF: converting the line endings would be a much bigger change than trimming.
    #[test]
    fn crlf_is_kept() {
        let (out, change) = clean_text("a  \r\nb\r\n", both());
        assert_eq!(out, "a\r\nb\r\n");
        assert_eq!(change, Change::Trimmed);
    }

    /// Both rules at once report both, so the status line can say what happened.
    #[test]
    fn both_rules_report_both() {
        let (out, change) = clean_text("a \nb", both());
        assert_eq!(out, "a\nb\n");
        assert_eq!(change, Change::Both);
    }

    /// An empty file stays empty: "ensure a final newline" is not a request to create a line.
    #[test]
    fn an_empty_file_stays_empty() {
        let (out, change) = clean_text("", both());
        assert_eq!(out, "");
        assert_eq!(change, Change::Unchanged);
    }

    /// A blank last line that the user wrote is kept; only the one the newline itself creates is
    /// dropped before the rule looks at the text.
    #[test]
    fn an_intentional_blank_line_at_the_end_is_kept() {
        let (out, change) = clean_text("a\n\n", trim_only());
        assert_eq!(out, "a\n\n");
        assert_eq!(change, Change::Unchanged);
    }

    /// With both rules off nothing is even read, so a commit cannot be slowed by a switch that
    /// is not on.
    #[test]
    fn nothing_to_do_reads_nothing() {
        assert!(Rules::default().is_empty());
        assert!(!both().is_empty());

        let dir = std::env::temp_dir().join(format!("gitrune-cleanup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join("a.txt");
        std::fs::write(&file, "a  \n").expect("write");

        assert_eq!(clean_file(&file, Rules::default()).unwrap(), Change::Unchanged);
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "a  \n");

        assert_eq!(clean_file(&file, trim_only()).unwrap(), Change::Trimmed);
        assert_eq!(std::fs::read_to_string(&file).expect("read"), "a\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file that is not UTF-8 is left alone rather than corrupted by a lossy rewrite.
    #[test]
    fn a_binary_file_is_left_alone() {
        let dir = std::env::temp_dir().join(format!("gitrune-cleanup-bin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join("a.bin");
        let bytes = [0xff, 0xfe, 0x00, 0x20, 0x20];
        std::fs::write(&file, bytes).expect("write");

        assert_eq!(clean_file(&file, both()).unwrap(), Change::Unchanged);
        assert_eq!(std::fs::read(&file).expect("read"), bytes, "the bytes must not move");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The rules come from the settings, so the Files page is what decides.
    #[test]
    fn the_rules_follow_the_settings() {
        let mut settings = ide_core::settings::Settings::default();
        settings.files.trim_trailing_whitespace = true;
        settings.files.ensure_final_newline = true;
        assert_eq!(
            Rules::from_settings(&settings),
            Rules { trim_trailing_whitespace: true, ensure_final_newline: true }
        );

        settings.files.trim_trailing_whitespace = false;
        assert!(!Rules::from_settings(&settings).trim_trailing_whitespace);
    }
}
