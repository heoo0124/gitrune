// @author: yangtaiwei
//! GitRune, the Rune shell.
//!
//! Left: the working-tree status from `ide-vcs`. Right: the selected file's unified diff,
//! parsed by `opencode-code-view` and drawn by its `DiffViewer`.
//!
//!   cargo run -- <repo-path>                    interactive
//!   cargo run -- <repo-path> --snap out.png     headless still

use std::path::{Path, PathBuf};

use ide_vcs::Repo;
use opencode_code_view::data::parse_diff_entry;
use opencode_code_view::diff::{DiffDocState, DiffViewer};
use opencode_ui::palette::pal;
use rune::{App, AppSpec, Cursor, Cx, El, Key, KeyEvent, TextStyle, Tx};

#[derive(Clone)]
struct FileRow {
    rel: String,
    /// `M`, `A`, `D`, `R`, `?`, `!` — the change kind, as GitRune's change list shows it.
    mark: char,
}

struct State {
    files: Vec<FileRow>,
    /// One parsed diff per row, in the same order.
    docs: Vec<DiffDocState>,
    selected: usize,
    root: String,
}

thread_local! {
    /// `AppSpec` takes a plain `fn() -> S`, so what `main` read is handed over on the thread
    /// that creates the app.
    static INIT: std::cell::RefCell<Option<(Vec<FileRow>, Vec<DiffDocState>, String)>> =
        const { std::cell::RefCell::new(None) };
}

fn init_state() -> State {
    let (files, docs, root) =
        INIT.with(|c| c.borrow_mut().take()).unwrap_or_else(|| (Vec::new(), Vec::new(), String::new()));
    State { files, docs, selected: 0, root }
}

fn mark_of(f: &ide_vcs::FileStatus) -> char {
    use ide_vcs::ChangeKind::*;
    match f.staged.or(f.unstaged) {
        Some(Added) => 'A',
        Some(Deleted) => 'D',
        Some(Renamed) => 'R',
        Some(Untracked) => '?',
        Some(Conflict) => '!',
        _ => 'M',
    }
}

/// Parses one file's unified diff into the shape `DiffViewer` takes.
///
/// `ide-vcs` already prints git's own patch format (`--src-prefix=a/ --dst-prefix=b/`), which
/// is exactly what the viewer's parser reads, so nothing is translated here.
fn load_diff(repo: &Repo, abs: &Path) -> DiffDocState {
    let patch = repo.diff_text(abs, false, encoding_rs::UTF_8).unwrap_or_default();
    if patch.trim().is_empty() {
        return DiffDocState::new(Vec::new());
    }
    let rel = abs.strip_prefix(repo.root()).unwrap_or(abs).to_string_lossy().replace('\\', "/");
    let entry = serde_json::json!([{ "file": rel, "status": "modified", "patch": patch }]);
    let files: Vec<_> = entry.as_array().unwrap().iter().filter_map(parse_diff_entry).collect();
    DiffDocState::new(files)
}

fn load(path: &Path) -> (Vec<FileRow>, Vec<DiffDocState>, String) {
    let Some(repo) = Repo::discover(path).ok().flatten() else {
        return (Vec::new(), Vec::new(), String::from("not a git repository"));
    };
    let root = repo.root().to_path_buf();
    let mut status = repo.status().unwrap_or_default();
    status.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    let files: Vec<FileRow> = status.iter().map(|f| FileRow { rel: f.rel_path.clone(), mark: mark_of(f) }).collect();
    let docs: Vec<DiffDocState> = status.iter().map(|f| load_diff(&repo, &root.join(&f.rel_path))).collect();
    (files, docs, root.display().to_string())
}

fn change_list(s: &State, p: &opencode_ui::palette::Pal) -> El {
    let mut list = rune::col().w(280.0).h_full().py(6.0).fill(p.bg_deep);
    for (i, row) in s.files.iter().enumerate() {
        let (rel, mark) = (row.rel.clone(), row.mark);
        let selected = i == s.selected;
        list = list.child(
            rune::row()
                .key(format!("file-{i}"))
                .w_full()
                .h(24.0)
                .px(10.0)
                .gap(8.0)
                .items_center()
                .fill(if selected { p.row_active } else { p.bg_deep })
                .cursor(Cursor::Pointer)
                .on_press(move |s: &mut State| s.selected = i)
                .child(rune::text(mark.to_string()).font(TextStyle::new(11.5, 600.0)).color(if mark == '?' {
                    p.faint
                } else {
                    p.muted
                }))
                .child(rune::text(rel).font(TextStyle::new(12.0, 400.0)).color(if selected {
                    p.text
                } else {
                    p.muted
                })),
        );
    }
    list
}

fn view(s: &State, _cx: &mut Cx<State>) -> El {
    let p = pal(true);

    let header = rune::row().w_full().h(32.0).px(12.0).items_center().fill(p.bg_deep).child(
        rune::text(format!("{}  ·  {} change(s)", s.root, s.files.len()))
            .font(TextStyle::new(12.0, 400.0))
            .color(p.muted),
    );

    let body = if s.docs.is_empty() {
        rune::col()
            .w_full()
            .h_full()
            .center()
            .child(rune::text("No changes").font(TextStyle::new(12.0, 400.0)).color(p.faint))
    } else {
        DiffViewer::new(
            "diff",
            |s: &State| &s.docs[s.selected.min(s.docs.len() - 1)],
            |s: &mut State| {
                let i = s.selected.min(s.docs.len().saturating_sub(1));
                &mut s.docs[i]
            },
        )
        .sticky_headers(false)
        .whole(true)
        .build(s, p)
    };

    rune::col().w_full().h_full().fill(p.bg_base).child(header).child(
        rune::row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(change_list(s, p))
            .child(rune::col().w_full().grow(1.0).min_h(0.0).child(body)),
    )
}

fn on_key(s: &mut State, k: &KeyEvent, _tx: &mut Tx) -> bool {
    if s.files.is_empty() {
        return false;
    }
    match &k.key {
        Key::Down => {
            s.selected = (s.selected + 1).min(s.files.len() - 1);
            true
        }
        Key::Up => {
            s.selected = s.selected.saturating_sub(1);
            true
        }
        _ => false,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .iter()
        .skip(1)
        .find(|a| !a.starts_with("--") && !a.ends_with(".png"))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().expect("current directory"));
    let (files, docs, root) = load(&path);
    eprintln!("gitrune: {} change(s) in {root}", files.len());
    INIT.with(|c| *c.borrow_mut() = Some((files, docs, root)));

    let spec = AppSpec {
        fonts: rune_theme_opencode::FONTS,
        families: ("Inter", "OpenMono"),
        on_key: Some(on_key),
        ..AppSpec::new("GitRune", (1100.0, 720.0), init_state, view)
    };
    App::new(spec).gpu_backend(rune::GpuBackend::Metal).run();
}
