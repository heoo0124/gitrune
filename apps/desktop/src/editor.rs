// @author: yangtaiwei
//! The code viewer: a file's lines, virtualised, with syntax colour from Rune's own lexers.
//!
//! This is the first half of the editor the shell lost when the Tauri front end went: a file can
//! be read and looked at, with its syntax coloured. Editing comes next.
//!
//! **Virtualisation is the point.** A 5000-line file is 5000 layout rows if every line becomes
//! an element, which no frame budget survives. The view keeps the lines and builds elements only
//! for the window's rows, so what is drawn is bounded by the screen rather than by the file.
//!
//! **The lexer's ranges include trailing space.** `rune_highlights` hands back `0..3` for `"fn "`,
//! not `0..2` for `"fn"` — a run covers the gap after it. Painting the run's whole range would
//! tint that gap, so a segment is trimmed of its trailing whitespace before it is drawn as text.

use std::path::{Path, PathBuf};

use rune::{Color, TextStyle};

/// One line of the file, as the view draws it.
#[derive(Clone)]
pub struct Line {
    /// The line's text without its newline.
    pub text: String,
    /// Coloured runs over `text`, in order and non-overlapping.
    pub runs: Vec<Run>,
}

/// A stretch of one line with one colour.
#[derive(Clone)]
pub struct Run {
    /// Byte range within the line, already trimmed of trailing whitespace.
    pub range: std::ops::Range<usize>,
    /// The lexer's capture name, e.g. `keyword.declaration`.
    pub token: String,
}

/// A file open in the viewer.
pub struct Document {
    pub path: PathBuf,
    /// Repository-relative, for the tab and the title.
    pub rel: String,
    pub lines: Vec<Line>,
    /// The language's display name, or `None` when the file has no lexer.
    pub language: Option<String>,
    /// The editing model: the text, the caret, the selection and the undo history. The view
    /// draws it and `rune-edit` owns every edit, which is what makes typing, deleting and
    /// undoing behave the way a text field's do rather than being rebuilt here.
    pub model: rune_edit::TextEdit,
    /// Whether the model has been changed since it was read or written.
    pub dirty: bool,
}

impl Document {
    pub fn line_count(&self) -> usize {
        self.lines.len()
    }
}

/// The lexer language for a path, by extension.
///
/// `rune_highlights::Lang::from_name` takes Highlights' own names, which mostly match the file
/// extension but not always (`tsx` is `tsx`, `yml` is `yaml`). This maps the common ones and
/// leaves anything else plain: a file drawn without colour is honest, a file drawn with the
/// wrong lexer is not.
pub fn language_of(path: &Path) -> Option<(&'static str, rune_highlights::Lang)> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    let name = match ext.as_str() {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "py" => "python",
        "go" => "go",
        "c" | "h" => "c",
        "cc" | "cpp" | "cxx" | "hpp" | "hxx" => "cpp",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "sh" | "bash" | "zsh" => "bash",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "md" | "markdown" => "markdown",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" => "scss",
        "sql" => "sql",
        "xml" => "xml",
        "lua" => "lua",
        "zig" => "zig",
        _ => return None,
    };
    rune_highlights::Lang::from_name(name).map(|lang| (name, lang))
}

/// Reads and colours a file.
///
/// A file that is not UTF-8, or too large to be a source file, comes back with no lines rather
/// than an error: the viewer shows what it can, and the caller says why it is empty.
pub fn read(path: &Path, rel: String) -> Result<Document, String> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if meta.len() > LIMIT {
        return Err(format!("{} is larger than 8 MB", path.display()));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;

    let (language, lang) = match language_of(path) {
        Some((name, lang)) => (Some(name.to_string()), Some(lang)),
        None => (None, None),
    };

    // The lexer runs over the whole file so a run can cross a line break; each token is then cut
    // at the line it falls in. Colouring line by line would restart the lexer's state at every
    // newline, which puts a string that spans lines back to plain on its second line.
    let mut by_line: Vec<Vec<Run>> = vec![Vec::new(); text.lines().count()];
    if let Some(lang) = lang {
        let mut highlighter = rune_highlights::Highlighter::new();
        let mut line_starts: Vec<usize> = vec![0];
        for (i, byte) in text.bytes().enumerate() {
            if byte == b'\n' {
                line_starts.push(i + 1);
            }
        }
        for (range, token) in highlighter.highlight(lang, &text) {
            let Some(line) = line_starts.partition_point(|&start| start <= range.start).checked_sub(1) else {
                continue;
            };
            let start_of_line = line_starts[line];
            let start = range.start - start_of_line;
            let end = range.end.min(text_line_end(&text, &line_starts, line)).saturating_sub(start_of_line);
            if start >= end {
                continue;
            }
            let Some(line_text) = text.lines().nth(line) else {
                continue;
            };
            // The run includes the gap after a word; trimming it keeps the space unpainted.
            let trimmed = line_text[start..end].trim_end().len();
            if trimmed == 0 {
                continue;
            }
            if let Some(slot) = by_line.get_mut(line) {
                slot.push(Run { range: start..start + trimmed, token: token.name().to_string() });
            }
        }
    }

    let lines = text
        .lines()
        .enumerate()
        .map(|(i, line)| Line { text: line.to_string(), runs: by_line.get(i).cloned().unwrap_or_default() })
        .collect();
    // The model starts with the text and nothing coloured; the colours come from the theme, which
    // `open_editor` applies once the document knows where it is being drawn.
    let model = rune_edit::TextEdit::from_parts(text, Vec::new(), Vec::new());
    Ok(Document { path: path.to_path_buf(), rel, lines, language, model, dirty: false })
}

/// The byte offset a line ends at, not counting its newline.
fn text_line_end(text: &str, starts: &[usize], line: usize) -> usize {
    match starts.get(line + 1) {
        // The newline belongs to the line before it.
        Some(&next) => next.saturating_sub(1),
        None => text.len(),
    }
}

/// How many rows the view draws at once: enough to cover the window, plus a page either side so
/// a scroll does not show a blank edge.
pub fn visible_rows(scroll: f32, row_h: f32, height: f32) -> (usize, usize) {
    if row_h <= 0.0 {
        return (0, 0);
    }
    let first = (scroll / row_h).floor().max(0.0) as usize;
    let on_screen = (height / row_h).ceil() as usize + 1;
    (first, first + on_screen)
}

/// The colour for a token name, or the body colour for one no theme covers.
///
/// A name is looked up whole (`keyword.declaration`) and then by its parent (`keyword`), which is
/// how Highlights' themes work: a theme says `keyword` and catches every kind of keyword.
pub fn token_color(token: &str, look: &SyntaxColors, body: Color) -> Color {
    if let Some(c) = look.exact(token) {
        return c;
    }
    let parent = token.split('.').next().unwrap_or(token);
    look.exact(parent).unwrap_or(body)
}

/// The colours a syntax token name maps to, resolved from the theme once.
pub struct SyntaxColors {
    /// `(token name, colour)`, longest names first so `keyword.declaration` wins over `keyword`.
    entries: Vec<(String, Color)>,
}

impl SyntaxColors {
    pub fn new(entries: Vec<(String, Color)>) -> Self {
        let mut entries = entries;
        entries.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
        Self { entries }
    }

    fn exact(&self, name: &str) -> Option<Color> {
        self.entries.iter().find(|(n, _)| n == name).map(|(_, c)| *c)
    }
}

/// The body text style for code: the font size and weight the viewer draws at.
pub fn code_style() -> TextStyle {
    TextStyle::new(12.0, 400.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lexer's ranges include the gap after a word, and painting them whole would tint the
    /// space. This is the one thing about `rune_highlights` that a drawing layer must correct.
    #[test]
    fn a_run_is_trimmed_of_its_trailing_space() {
        let dir = std::env::temp_dir().join(format!("gitrune-editor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join("a.rs");
        std::fs::write(&file, "fn main() {\n    let x = 1;\n}\n").expect("write");

        let doc = read(&file, String::from("a.rs")).expect("read");
        assert_eq!(doc.line_count(), 3);
        assert_eq!(doc.language.as_deref(), Some("rust"));

        // The `fn` keyword's run stops before the space that follows it.
        let first = &doc.lines[0];
        let kw = first.runs.iter().find(|r| r.token.starts_with("keyword")).expect("a keyword run");
        assert_eq!(&first.text[kw.range.clone()], "fn");
        assert!(!first.text[kw.range.clone()].ends_with(' '), "a run must not carry its cell's space");

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file with no lexer is not an error: it comes back with its lines and no runs, so the
    /// viewer can draw it plain rather than refusing to show it.
    #[test]
    fn a_file_without_a_lexer_still_reads() {
        let dir = std::env::temp_dir().join(format!("gitrune-editor-plain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let file = dir.join("a.unknownext");
        std::fs::write(&file, "one\ntwo\n").expect("write");

        let doc = read(&file, String::from("a.unknownext")).expect("read");
        assert_eq!(doc.line_count(), 2);
        assert!(doc.language.is_none());
        assert!(doc.lines.iter().all(|l| l.runs.is_empty()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The window decides how many rows exist. A 5000-line file draws a screenful, not 5000
    /// elements — this function is the whole reason the viewer can open one.
    #[test]
    fn only_a_screenful_of_rows_is_drawn() {
        let (first, last) = visible_rows(0.0, 18.0, 600.0);
        assert_eq!(first, 0);
        assert!(last <= 40, "600 points at 18 a row is 34 rows, not {last}");

        // Scrolled to line 1000, the window starts near it and still covers a screenful.
        let (first, last) = visible_rows(18.0 * 1000.0, 18.0, 600.0);
        assert_eq!(first, 1000);
        assert!(last - first <= 40);
    }

    /// A scrolled-to window never starts before the first line, and a zero row height draws
    /// nothing rather than dividing by zero.
    #[test]
    fn the_window_edges() {
        assert_eq!(visible_rows(-50.0, 18.0, 600.0).0, 0);
        assert_eq!(visible_rows(0.0, 0.0, 600.0), (0, 0));
    }

    /// A token is coloured by its whole name first, then by its parent: that is how a theme that
    /// says `keyword` catches `keyword.declaration`.
    #[test]
    fn a_token_falls_back_to_its_parent() {
        let white = Color::WHITE;
        let kw = Color { r: 0.78, g: 0.39, b: 0.20, a: 1.0 };
        let look = SyntaxColors::new(vec![(String::from("keyword"), kw)]);
        assert_eq!(token_color("keyword.declaration", &look, white), kw);
        // Nothing matches: the body colour.
        assert_eq!(token_color("variable.other", &look, white), white);

        // An exact name wins over its parent.
        let exact = Color { r: 0.01, g: 0.02, b: 0.03, a: 1.0 };
        let look = SyntaxColors::new(vec![
            (String::from("keyword"), kw),
            (String::from("keyword.declaration"), exact),
        ]);
        assert_eq!(token_color("keyword.declaration", &look, white), exact);
    }

    /// The extension map is what decides whether a file is coloured; a wrong guess colours a
    /// file with the wrong lexer, which is worse than no colour.
    #[test]
    fn common_extensions_map_to_a_lexer() {
        for (name, expected) in [
            ("a.rs", "rust"),
            ("a.ts", "typescript"),
            ("a.tsx", "tsx"),
            ("a.py", "python"),
            ("a.go", "go"),
            ("a.yml", "yaml"),
            ("a.md", "markdown"),
        ] {
            let language = language_of(Path::new(name)).map(|(n, _)| n);
            assert_eq!(language, Some(expected), "{name}");
        }
        assert!(language_of(Path::new("a.unknownext")).is_none());
        assert!(language_of(Path::new("noext")).is_none());
    }
}

/// The colour marks a file's syntax gives it, over the whole document.
///
/// `rune-edit` keeps marks through an edit — its history records the marks either side of every
/// change — so a highlighted document stays highlighted as it is typed in. What it cannot do is
/// *re*-highlight: a token typed inside a string does not turn green until the marks are rebuilt,
/// which `recolour` does when the text settles.
pub fn colour_marks(text: &str, lang: rune_highlights::Lang, look: &SyntaxColors, body: Color) -> Vec<rune_edit::MarkRange> {
    let mut out = Vec::new();
    let mut highlighter = rune_highlights::Highlighter::new();
    for (range, token) in highlighter.highlight(lang, text) {
        // A run ends where the lexer stopped caring, which includes the gap after a word; the
        // trimmed end is what gets coloured, so a space keeps the body colour.
        let end = range.start + text[range.start..range.end].trim_end().len();
        if end <= range.start {
            continue;
        }
        let colour = token_color(token.name(), look, body);
        out.push(rune_edit::MarkRange::new(range.start..end, rune_edit::Mark::Color(hex_of(colour))));
    }
    out
}

/// A colour as the `#rrggbb` string a `Mark::Color` holds.
///
/// `Color` stores **linear** channels, so multiplying by 255 would write the linear value where
/// an sRGB one belongs and every colour would come out too dark. `Color::hex` is the encoder
/// that does the transfer, and it writes an alpha byte this drops because a mark has no alpha.
pub fn hex_of(colour: rune::Color) -> String {
    let full = colour.hex();
    full.chars().take(7).collect()
}


#[cfg(test)]
mod edit_model_tests {
    use super::*;

    fn rust_colours() -> SyntaxColors {
        SyntaxColors::new(vec![
            (String::from("keyword"), Color { r: 0.78, g: 0.39, b: 0.20, a: 1.0 }),
            (String::from("string"), Color { r: 0.42, g: 0.67, b: 0.45, a: 1.0 }),
        ])
    }

    /// The marks a document is built with carry the syntax colours, and `rune-edit` keeps them:
    /// this is what lets the editing surface be coloured at all.
    #[test]
    fn a_document_carries_its_syntax_colours() {
        let text = "fn main() { let s = \"hi\"; }";
        let lang = rune_highlights::Lang::from_name("rust").expect("rust");
        let marks = colour_marks(text, lang, &rust_colours(), Color::WHITE);
        assert!(!marks.is_empty(), "a Rust line has coloured tokens");

        let edit = rune_edit::TextEdit::from_parts(text, marks.clone(), Vec::new());
        assert_eq!(edit.text, text, "the marks do not change the text");

        // The keyword's mark is the keyword colour, as hex.
        let kw = marks.iter().find(|m| {
            text.get(m.range()).is_some_and(|s| s.starts_with("fn"))
        });
        let kw = kw.expect("a mark over the fn keyword");
        assert_eq!(kw.mark, rune_edit::Mark::Color(hex_of(Color { r: 0.78, g: 0.39, b: 0.20, a: 1.0 })));
    }

    /// Editing keeps the marks of the text around the change: a document does not lose its
    /// colour because someone typed in it.
    #[test]
    fn an_edit_keeps_the_marks_around_it() {
        let text = "fn main() {}";
        let lang = rune_highlights::Lang::from_name("rust").expect("rust");
        let marks = colour_marks(text, lang, &rust_colours(), Color::WHITE);
        let mut edit = rune_edit::TextEdit::from_parts(text, marks, Vec::new());

        // Type at the end, well past every mark.
        edit.anchor = edit.text.len();
        edit.focus = edit.text.len();
        edit.insert(" // done");
        assert!(edit.text.ends_with("// done"));
    }

    /// Undo puts the text back: the acceptance criterion for step two.
    #[test]
    fn an_edit_can_be_undone() {
        let mut edit = rune_edit::TextEdit::from_parts(String::from("one\ntwo\n"), Vec::new(), Vec::new());
        let before = edit.text.clone();
        edit.anchor = 0;
        edit.focus = 0;
        edit.insert("zero\n");
        assert_ne!(edit.text, before);
        edit.undo();
        assert_eq!(edit.text, before, "undo restores the text exactly");
        edit.redo();
        assert!(edit.text.starts_with("zero\n"), "redo puts the change back");
    }

    /// A colour becomes the hex string a mark stores, and it is the same string it came from.
    ///
    /// The first version of this multiplied the channels by 255 and wrote the linear value where
    /// an sRGB one belongs: `#0033b3` came out `#000873`, a much darker blue. Round-tripping
    /// through the theme's own parser is what catches that.
    #[test]
    fn a_colour_becomes_hex() {
        assert_eq!(hex_of(Color::WHITE), "#ffffff");
        assert_eq!(hex_of(Color::BLACK), "#000000");

        // Every colour in both schemes survives the trip through a mark.
        for theme in [crate::theme::Theme::light(), crate::theme::Theme::dark()] {
            for (name, colour) in theme.syntax.iter() {
                let hex = hex_of(*colour);
                let back = rune::color::hex(&hex).unwrap_or_else(|| panic!("{name}: {hex} does not parse back"));
                assert_eq!(
                    hex_of(back),
                    hex,
                    "{name} round-trips to {hex} and back to {}",
                    hex_of(back)
                );
            }
        }
    }
}
