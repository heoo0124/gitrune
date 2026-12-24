//! GitRune V5 desktop shell library (scaffold).
//!
//! Two modules: [`engine`] — the synchronous, UI-free facade over the Git engine crates
//! (`ide-vcs`, `ide-vfs`, `ide-workspace`), authored from scratch for V5 with its method map
//! mirroring the Tauri IPC commands (`open_project`, `vcs_branch_info`, `fs_read_dir`,
//! `recent_projects`) so the future full facade stays command-for-command aligned; [`app`] — the
//! application state, the welcome→workbench route and the view.

#![forbid(unsafe_code)]

pub mod app;
pub mod engine;

/// Version reported by `--version` and the About panel: `GITRUNE_VERSION` injected at build
/// time (the release script sets it from the same value it writes into the bundle metadata),
/// else `CARGO_PKG_VERSION`.
pub fn version() -> &'static str {
    option_env!("GITRUNE_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}
