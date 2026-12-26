//! V5 W2/W3: the central action registry + the main-menu model, ported from the reference's
//! native menu spec (`src-tauri/src/menu.rs:177-846`, mirrored by `src/workbench/MainMenu.tsx`
//! via `commands.menuModel()`), with labels from `src/platform/locales/en.json` (`menu.<id>`) and
//! shortcut hints from `src/platform/keymaps/intellij-windows.ts` (model::keymap_shortcut).
//!
//! Parity notes:
//! * ids are exactly the reference's action ids (g16/g03); clicking a row dispatches through
//!   [`dispatch`]; ids with no implementation toast "not yet implemented" — the reference itself
//!   no-ops for every unregistered id (`Menu.tsx resolveMenuItems` drops them, and ~176 ids in
//!   this branch are never registered), so a toast is the honest, visible equivalent for a native
//!   shell (NOTE in coverage.md).
//! * The Windows/Linux menu model (`MenuNode`, menu.rs:876-899) has four node kinds:
//!   `submenu` / `action` (with optional `hint` + `arg`) / `placeholder` (always disabled) /
//!   `separator`; `native.*` role items exist on macOS only, so they never appear here.
//! * `app.checkForUpdates` is dropped from the spec when no update endpoint is configured
//!   (`prepared_spec`, menu.rs:1122-1128) — this build has none (g03-25), so [`spec`] omits it.

use crate::model;

/// One menu row: mirrors `Entry` (menu.rs:130-153) for the frontend-drawn (Windows) model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Submenu {
        id: &'static str,
        label: &'static str,
        children: Vec<Node>,
    },
    /// An IDE action; `hint` is the spec's fallback shortcut text (`hinted`, menu.rs:164) shown
    /// only when the keymap has none for the id.
    Action {
        id: &'static str,
        label: &'static str,
        hint: Option<&'static str>,
        /// Fixed argument (Open Recent routes carry the path; the static spec does not).
        arg: Option<&'static str>,
    },
    /// Open Recent entries, filled dynamically (menu.rs `Entry::RecentProjects`).
    RecentProjects,
    /// Frontend-listed slots (tool windows, layouts, plugin tools).
    Dynamic(&'static str),
    Separator,
}

fn sub(id: &'static str, label: &'static str, children: Vec<Node>) -> Node {
    Node::Submenu { id, label, children }
}
fn act(id: &'static str, label: &'static str) -> Node {
    Node::Action { id, label, hint: None, arg: None }
}
/// `accel(...)`: the reference gives `app.quit` a native accelerator on Win/Linux (menu.rs:256,
/// "Ctrl+Q"); its label is NOT taken from the keymap then (render_items skips `item_text` for
/// accel rows) — modelled by the hint marker below.
fn accel(id: &'static str, label: &'static str, _accel: &'static str) -> Node {
    Node::Action { id, label, hint: None, arg: None }
}
fn hinted(id: &'static str, label: &'static str, hint: &'static str) -> Node {
    Node::Action { id, label, hint: Some(hint), arg: None }
}
const SEP: Node = Node::Separator;

/// `menu.rs:170-173`: the dynamic slots the frontend fills.
pub const DYNAMIC_TOOL_WINDOWS: &str = "toolWindows";
pub const DYNAMIC_LAYOUTS: &str = "toolWindowLayouts";
pub const DYNAMIC_PLUGIN_TOOLS: &str = "pluginTools";

/// The menu bar for Windows/Linux (g02-101, order asserted by menu.rs:1628):
/// File, Edit, View, Navigate, Code, Refactor, Build, Run, Git, Tools, Window, Help.
/// The macOS app menu and `native.*` roles are absent by construction (menu.rs:186 `if mac`).
pub fn spec() -> Vec<Node> {
    let mut file = vec![
        act("file.newProject", "New Project…"),
        act("workspace.create", "New Workspace…"),
        act("workspace.open", "Open Workspace…"),
        act("workspace.manage", "Manage Workspace…"),
        act("file.new", "New…"),
        act("file.newScratchFile", "New Scratch File…"),
        act("file.openProject", "Open…"),
        act("file.openFile", "Open File…"),
        act("file.openInNewWindow", "Open in New Window…"),
        sub(
            "openRecent",
            "Open Recent",
            vec![Node::RecentProjects, SEP, act("welcome.recentProjects", "Manage Projects…")],
        ),
        act("file.closeProject", "Close Project"),
        act("file.renameProject", "Rename Project…"),
        SEP,
        act("remote.connect", "Remote Development…"),
        act("remote.reopenInContainer", "Reopen in Container"),
        act("remote.disconnect", "Disconnect from Remote Host"),
        act("remote.reloadEnvironment", "Reload Environment"),
        SEP,
        act("file.save", "Save All"),
        act("file.reloadAllFromDisk", "Reload All from Disk"),
        sub("fileProperties", "File Properties", vec![act("file.toggleReadOnly", "Make File Read-only / Writable")]),
        SEP,
        act("file.projectStructure", "Project Structure…"),
        SEP,
        act("file.invalidateCaches", "Invalidate Caches…"),
        SEP,
        sub(
            "manageIdeSettings",
            "Manage IDE Settings",
            vec![act("file.exportSettings", "Export Settings…"), act("file.importSettings", "Import Settings…")],
        ),
        sub(
            "newProjectsSetup",
            "New Projects Setup",
            vec![act("file.newProjectsSettings", "Settings for New Projects…")],
        ),
        SEP,
        act("file.togglePowerSave", "Power Save Mode"),
        // !mac: settings + quit live in File (menu.rs:254-257).
        SEP,
        act("file.settings", "Settings…"),
        SEP,
        accel("app.quit", "Exit", "Ctrl+Q"),
    ];
    let _ = &mut file;
    let find = sub(
        "find",
        "Find",
        vec![
            act("find.inFile", "Find…"),
            act("find.replaceInFile", "Replace…"),
            SEP,
            act("find.inPath", "Find in Files…"),
            act("find.replaceInPath", "Replace in Files…"),
            act("find.structural", "Search Structurally…"),
            act("find.replaceStructural", "Replace Structurally…"),
            SEP,
            act("find.usages", "Find Usages"),
            act("find.showUsages", "Show Usages"),
        ],
    );
    let macros = sub(
        "macros",
        "Macros",
        vec![
            act("macro.startRecording", "Start Macro Recording"),
            act("macro.stopRecording", "Stop Macro Recording"),
            act("macro.playBack", "Play Back Last Macro"),
            SEP,
            act("macro.playSaved", "Play Saved Macros…"),
            act("macro.edit", "Edit Macros…"),
        ],
    );
    let bookmarks = sub(
        "bookmarks",
        "Bookmarks",
        vec![
            act("navigate.toggleBookmark", "Toggle Bookmark"),
            act("navigate.toggleBookmarkWithMnemonic", "Toggle Bookmark with Mnemonic"),
            SEP,
            act("navigate.showBookmarks", "Show All Bookmarks…"),
            act("navigate.nextBookmark", "Next Bookmark"),
            act("navigate.prevBookmark", "Previous Bookmark"),
        ],
    );
    // The Win/Linux Edit menu (menu.rs:329-355): plain items with *hinted* shortcuts, because the
    // clipboard/undo rows route to the frontend, and the keymap binds none of them.
    let edit = vec![
        hinted("edit.undo", "Undo", "Ctrl+Z"),
        hinted("edit.redo", "Redo", "Ctrl+Shift+Z"),
        SEP,
        hinted("edit.cut", "Cut", "Ctrl+X"),
        hinted("edit.copy", "Copy", "Ctrl+C"),
        hinted("edit.paste", "Paste", "Ctrl+V"),
        act("code.pasteFromHistory", "Paste from History…"),
        act("code.pasteAsPlainText", "Paste as Plain Text"),
        hinted("edit.selectAll", "Select All", "Ctrl+A"),
        SEP,
        find,
        SEP,
        act("editor.copyPath", "Copy Path"),
        act("editor.copyReference", "Copy Reference"),
        SEP,
        act("code.sortLines", "Sort Lines"),
        act("code.reverseLines", "Reverse Lines"),
        SEP,
        act("editor.toggleColumnSelection", "Column Selection Mode"),
        SEP,
        macros,
        bookmarks,
    ];
    let view = sub(
        "view",
        "View",
        vec![
            sub(
                "toolWindows",
                "Tool Windows",
                vec![Node::Dynamic(DYNAMIC_TOOL_WINDOWS), SEP, act("toolwindow.hideAll", "Hide All Tool Windows")],
            ),
            sub(
                "appearance",
                "Appearance",
                vec![
                    act("editor.toggleZen", "Enter Distraction Free Mode"),
                    act("window.toggleFullScreen", "Toggle Full Screen"),
                    act("view.toggleCompactMode", "Compact Mode"),
                    SEP,
                    act("view.zoomIn", "Zoom In IDE"),
                    act("view.zoomOut", "Zoom Out IDE"),
                    act("view.resetZoom", "Reset IDE Zoom"),
                    SEP,
                    act("view.toggleTheme", "Toggle Light/Dark Theme"),
                    act("toolbar.customize", "Customize Main Toolbar…"),
                ],
            ),
            SEP,
            act("code.quickDefinition", "Quick Definition"),
            act("code.quickTypeDefinition", "Quick Type Definition"),
            SEP,
            act("navigate.recentLocations", "Recent Locations"),
            act("navigate.recentFiles", "Recent Files"),
            act("localHistory.recentChanges", "Recent Changes"),
            SEP,
            act("diff.compareWithClipboard", "Compare with Clipboard"),
            SEP,
            act("view.quickSwitchScheme", "Quick Switch Scheme…"),
            SEP,
            act("editor.resetFontSize", "Reset Font Size in All Editors"),
            SEP,
            act("view.notifications", "Notifications"),
        ],
    );
    let navigate = sub(
        "navigate",
        "Navigate",
        vec![
            act("navigate.searchEverywhere", "Search Everywhere"),
            act("navigate.gotoClass", "Class…"),
            act("navigate.gotoFile", "File…"),
            act("navigate.gotoSymbol", "Symbol…"),
            act("navigate.gotoLine", "Line/Column…"),
            SEP,
            act("navigate.back", "Back"),
            act("navigate.forward", "Forward"),
            act("navigate.lastEditLocation", "Last Edit Location"),
            act("navigate.nextEditLocation", "Next Edit Location"),
            SEP,
            act("navigate.declaration", "Declaration or Usages"),
            act("navigate.implementation", "Implementation(s)"),
            act("navigate.typeDeclaration", "Type Declaration"),
            act("navigate.superMethod", "Super Method"),
            act("navigate.gotoTest", "Test"),
            SEP,
            act("navigate.fileStructure", "File Structure"),
            act("navigate.showFilePath", "File Path"),
            act("navigate.callHierarchy", "Call Hierarchy"),
            act("navigate.typeHierarchy", "Type Hierarchy"),
            act("navigate.customRegion", "Custom Folding…"),
            SEP,
            act("navigate.nextMethod", "Next Method"),
            act("navigate.previousMethod", "Previous Method"),
            SEP,
            act("navigate.nextError", "Next Highlighted Error"),
            act("navigate.prevError", "Previous Highlighted Error"),
            SEP,
            act("navigate.selectIn", "Select In…"),
        ],
    );
    let code = sub(
        "code",
        "Code",
        vec![
            sub(
                "completion",
                "Code Completion",
                vec![
                    act("code.completion", "Basic"),
                    SEP,
                    act("code.cyclicExpandWord", "Cyclic Expand Word"),
                    act("code.cyclicExpandWordBackward", "Cyclic Expand Word (Backward)"),
                ],
            ),
            act("code.parameterInfo", "Parameter Info"),
            act("code.quickDocumentation", "Quick Documentation"),
            act("code.expressionTypeInfo", "Expression Type Info"),
            act("code.showErrorDescription", "Error Description"),
            act("editor.contextInfo", "Context Info"),
            act("code.showIntentions", "Show Context Actions"),
            act("code.generate", "Generate…"),
            act("code.overrideMethods", "Override Methods…"),
            act("code.implementMethods", "Implement Methods…"),
            SEP,
            act("code.insertLiveTemplate", "Insert Live Template…"),
            act("code.surroundWith", "Surround With…"),
            act("code.surroundWithLiveTemplate", "Surround with Live Template…"),
            act("code.unwrap", "Unwrap/Remove…"),
            SEP,
            act("code.reformat", "Reformat Code"),
            act("code.autoIndentLines", "Auto-Indent Lines"),
            act("code.optimizeImports", "Optimize Imports"),
            act("code.cleanup", "Code Cleanup…"),
            SEP,
            act("code.commentLine", "Comment with Line Comment"),
            act("code.commentBlock", "Comment with Block Comment"),
            SEP,
            act("code.extendSelection", "Extend Selection"),
            act("code.shrinkSelection", "Shrink Selection"),
            act("code.duplicateLine", "Duplicate Line or Selection"),
            act("code.deleteLine", "Delete Line"),
            act("code.moveStatementUp", "Move Statement Up"),
            act("code.moveStatementDown", "Move Statement Down"),
            act("code.moveElementLeft", "Move Element Left"),
            act("code.moveElementRight", "Move Element Right"),
            act("code.moveLineUp", "Move Line Up"),
            act("code.moveLineDown", "Move Line Down"),
            SEP,
            sub(
                "folding",
                "Folding",
                vec![
                    act("code.foldToggle", "Expand/Collapse"),
                    act("code.foldAll", "Collapse All"),
                    act("code.unfoldAll", "Expand All"),
                    sub(
                        "expandToLevel",
                        "Expand to Level",
                        (1..=5u8).map(|n| act(level_id(n, false), level_label(n))).collect::<Vec<_>>(),
                    ),
                    sub(
                        "expandAllToLevel",
                        "Expand All to Level",
                        (1..=5u8).map(|n| act(level_id(n, true), level_label(n))).collect::<Vec<_>>(),
                    ),
                    SEP,
                    act("code.collapseBlock", "Fold Code Block"),
                    act("code.foldSelection", "Fold Selection / Remove Region"),
                ],
            ),
            SEP,
            act("analyze.inspectCode", "Inspect Code…"),
            sub(
                "analyzeCode",
                "Analyze Code",
                vec![
                    act("analyze.inspectFile", "Inspect Current File"),
                    act("analyze.locateDuplicates", "Locate Duplicates…"),
                ],
            ),
            act("analyze.stackTrace", "Analyze Stack Trace or Thread Dump…"),
        ],
    );
    let refactor = sub(
        "refactor",
        "Refactor",
        vec![
            act("refactor.thisMenu", "Refactor This…"),
            SEP,
            act("refactor.rename", "Rename…"),
            act("refactor.changeSignature", "Change Signature…"),
            SEP,
            act("refactor.extractVariable", "Introduce Variable…"),
            act("refactor.extractConstant", "Introduce Constant…"),
            act("refactor.extractField", "Introduce Field…"),
            act("refactor.extractParameter", "Introduce Parameter…"),
            act("refactor.extractMethod", "Extract Method…"),
            act("refactor.inline", "Inline…"),
            SEP,
            act("refactor.pullMembersUp", "Pull Members Up…"),
            act("refactor.pushMembersDown", "Push Members Down…"),
            SEP,
            act("refactor.move", "Move…"),
            act("project.copyElement", "Copy…"),
            act("refactor.safeDelete", "Safe Delete…"),
        ],
    );
    let build = sub(
        "build",
        "Build",
        vec![
            act("build.buildProject", "Build Project"),
            act("build.buildModule", "Build Module"),
            act("build.rebuildProject", "Rebuild Project"),
            SEP,
            act("build.buildArtifacts", "Build Artifacts"),
        ],
    );
    let run = sub(
        "run",
        "Run",
        vec![
            act("run.run", "Run"),
            act("run.debug", "Debug"),
            act("run.runContext", "Run Context Configuration"),
            act("run.debugContext", "Debug Context Configuration"),
            act("run.coverage", "Run with Coverage"),
            act("run.profile", "Profile"),
            act("run.stop", "Stop"),
            SEP,
            act("run.chooseConfig", "Run…"),
            act("run.chooseDebugConfig", "Debug…"),
            act("runAnything.show", "Run Anything…"),
            act("run.editConfigs", "Edit Configurations…"),
            act("run.updateApplication", "Update Application"),
            act("debug.attachToProcess", "Attach to Process…"),
            SEP,
            act("debug.resume", "Resume Program"),
            act("debug.pause", "Pause Program"),
            act("debug.stepOver", "Step Over"),
            act("debug.forceStepOver", "Force Step Over"),
            act("debug.stepInto", "Step Into"),
            act("debug.forceStepInto", "Force Step Into"),
            act("debug.smartStepInto", "Smart Step Into"),
            act("debug.stepOut", "Step Out"),
            act("debug.runToCursor", "Run to Cursor"),
            act("debug.forceRunToCursor", "Force Run to Cursor"),
            act("debug.showExecutionPoint", "Show Execution Point"),
            act("debug.resetFrame", "Reset Frame"),
            act("debug.evaluate", "Evaluate Expression…"),
            act("debug.quickEvaluate", "Quick Evaluate Expression"),
            sub(
                "debuggingActions",
                "Debugging Actions",
                vec![act("debug.reloadChangedClasses", "Reload Changed Classes")],
            ),
            SEP,
            act("coverage.hide", "Hide Coverage"),
            SEP,
            act("debug.toggleBreakpoint", "Toggle Line Breakpoint"),
            act("debug.toggleTemporaryBreakpoint", "Toggle Temporary Line Breakpoint"),
            act("debug.toggleMethodBreakpoint", "Toggle Method Breakpoint"),
            act("debug.toggleFieldWatchpoint", "Toggle Field Watchpoint"),
            act("debug.viewBreakpoints", "View Breakpoints…"),
        ],
    );
    let git = sub(
        "git",
        "Git",
        vec![
            act("vcs.commit", "Commit…"),
            act("vcs.push", "Push…"),
            act("vcs.update", "Update Project…"),
            act("vcs.pull", "Pull…"),
            act("vcs.fetch", "Fetch"),
            SEP,
            act("vcs.merge", "Merge…"),
            act("vcs.merge.abort", "Abort Merge"),
            act("vcs.rebase", "Rebase…"),
            act("vcs.rebase.abort", "Abort Rebase"),
            act("vcs.rebase.continue", "Continue Rebase"),
            act("vcs.rebase.skip", "Skip Commit"),
            act("vcs.resolveConflicts", "Resolve Conflicts…"),
            SEP,
            act("vcs.branches", "Branches…"),
            act("vcs.newBranch", "New Branch…"),
            act("vcs.newTag", "New Tag…"),
            act("vcs.resetHead", "Reset HEAD…"),
            SEP,
            act("vcs.newWorktree", "New Worktree…"),
            act("vcs.worktrees", "Worktrees…"),
            SEP,
            act("vcs.showLog", "Show Git Log"),
            sub(
                "gitPatch",
                "Patch",
                vec![
                    act("vcs.createPatch", "Create Patch…"),
                    act("vcs.applyPatch", "Apply Patch…"),
                    act("vcs.applyPatchFromClipboard", "Apply Patch from Clipboard…"),
                ],
            ),
            sub(
                "gitUncommittedChanges",
                "Uncommitted Changes",
                vec![
                    act("vcs.shelve", "Shelve Changes…"),
                    act("vcs.showShelf", "Show Shelf"),
                    act("vcs.stash", "Stash Changes…"),
                    act("vcs.unstash", "Unstash Changes…"),
                    act("vcs.rollback", "Rollback…"),
                ],
            ),
            sub(
                "gitCurrentFile",
                "Current File",
                vec![
                    act("vcs.addToVcs", "Add to VCS"),
                    SEP,
                    act("vcs.annotate", "Annotate with Git Blame"),
                    act("vcs.showDiff", "Show Diff"),
                    act("vcs.compareWithBranch", "Compare with Branch or Revision…"),
                    act("vcs.showHistory", "Show History"),
                    act("vcs.showHistoryForSelection", "Show History for Selection"),
                    SEP,
                    act("vcs.localHistory", "Local History"),
                    act("localHistory.putLabel", "Put Label…"),
                ],
            ),
            SEP,
            sub(
                "gitHub",
                "GitHub",
                vec![
                    act("github.pullRequests", "View Pull Requests"),
                    act("github.createPullRequest", "Create Pull Request…"),
                    act("github.checkoutPullRequest", "Checkout Pull Request…"),
                    act("github.openInBrowser", "Open on GitHub"),
                ],
            ),
            act("vcs.manageRemotes", "Manage Remotes…"),
            act("vcs.clone", "Clone…"),
            SEP,
            act("vcs.operations", "VCS Operations Popup…"),
            SEP,
            act("vcs.revert.continue", "Continue Revert"),
            act("vcs.revert.abort", "Abort Revert"),
            act("vcs.cherryPick.continue", "Continue Cherry-Pick"),
            act("vcs.cherryPick.abort", "Abort Cherry-Pick"),
        ],
    );
    let tools = sub(
        "tools",
        "Tools",
        vec![
            act("http.newRequest", "New HTTP Request"),
            act("http.showToolWindow", "HTTP Client"),
            SEP,
            act("db.showToolWindow", "Database"),
            act("db.newDataSource", "New Data Source…"),
            act("db.openConsole", "Open Query Console"),
            SEP,
            act("ssh.startSession", "Start SSH Session…"),
            act("ssh.configurations", "SSH Configurations…"),
            sub(
                "deployment",
                "Deployment",
                vec![
                    act("deployment.uploadToDefault", "Upload to Default Server"),
                    act("deployment.uploadTo", "Upload to…"),
                    act("deployment.downloadFromDefault", "Download from Default Server"),
                    act("deployment.downloadFrom", "Download from…"),
                    act("deployment.syncWith", "Sync with Deployed…"),
                    act("deployment.deleteFromServer", "Delete from Server"),
                    SEP,
                    act("deployment.toggleAutoUpload", "Automatic Upload"),
                    act("deployment.browseRemoteHost", "Browse Remote Host"),
                    act("deployment.openInBrowser", "Open in Browser"),
                    act("deployment.configure", "Configuration…"),
                ],
            ),
            SEP,
            act("vim.toggle", "Vim"),
            Node::Dynamic(DYNAMIC_PLUGIN_TOOLS),
            // !mac (menu.rs:739-745):
            SEP,
            act("app.installCli", "Install 'gitrune' Command"),
            act("app.uninstallCli", "Uninstall 'openidea' Command"),
        ],
    );
    let window = sub(
        "window",
        "Window",
        vec![
            sub(
                "toolWindowLayouts",
                "Tool Window Layouts",
                vec![
                    act("layout.save", "Save Current Layout as…"),
                    act("layout.restoreDefault", "Restore Default Layout"),
                    SEP,
                    Node::Dynamic(DYNAMIC_LAYOUTS),
                    SEP,
                    act("layout.rename", "Rename Layout…"),
                    act("layout.delete", "Delete Layout…"),
                ],
            ),
            SEP,
            sub(
                "activeToolWindow",
                "Active Tool Window",
                vec![
                    act("toolwindow.hideActive", "Hide Active Tool Window"),
                    act("toolwindow.maximize", "Maximize Tool Window"),
                    act("toolwindow.closeContent", "Close Active Tab"),
                    sub(
                        "resizeToolWindow",
                        "Resize",
                        vec![
                            act("toolwindow.resizeLeft", "Stretch to Left"),
                            act("toolwindow.resizeRight", "Stretch to Right"),
                            act("toolwindow.resizeUp", "Stretch to Top"),
                            act("toolwindow.resizeDown", "Stretch to Bottom"),
                        ],
                    ),
                    SEP,
                    act("toolwindow.jumpToLast", "Jump to Last Tool Window"),
                    act("toolwindow.focusEditor", "Focus Editor"),
                ],
            ),
            sub(
                "editorTabs",
                "Editor Tabs",
                vec![
                    act("editor.nextTab", "Select Next Tab"),
                    act("editor.prevTab", "Select Previous Tab"),
                    SEP,
                    act("editor.pinTab", "Pin Tab"),
                    act("editor.closeTab", "Close Tab"),
                    act("editor.closeOtherTabs", "Close Other Tabs"),
                    act("editor.closeAllTabs", "Close All Tabs"),
                    act("editor.reopenClosedTab", "Reopen Closed Tab"),
                    SEP,
                    act("editor.splitRight", "Split Right"),
                    act("editor.splitDown", "Split Down"),
                    act("editor.unsplit", "Unsplit"),
                    act("editor.moveToOppositeGroup", "Move to Opposite Group"),
                    act("editor.openInOppositeGroup", "Open in Opposite Group"),
                    act("editor.changeSplitOrientation", "Change Splitter Orientation"),
                    act("editor.unsplitAll", "Unsplit All"),
                    act("editor.nextSplitter", "Go to Next Splitter"),
                    act("editor.prevSplitter", "Go to Previous Splitter"),
                ],
            ),
            SEP,
            act("window.new", "New Window"),
            act("window.mergeAllWindows", "Merge All Project Windows"),
            act("window.detachTab", "Move Tab to New Window"),
            act("window.nextTab", "Next Project Tab"),
            act("window.previousTab", "Previous Project Tab"),
            act("window.next", "Next Project Window"),
            act("window.previous", "Previous Project Window"),
        ],
    );
    let help = sub(
        "help",
        "Help",
        vec![
            act("navigate.findAction", "Find Action…"),
            act("help.keymapReference", "Keymap Reference"),
            SEP,
            act("help.showLog", "Show Log in Explorer"),
            // !mac (menu.rs:841-843). `app.checkForUpdates` would follow, dropped here exactly as
            // `prepared_spec` drops it when no update endpoint is configured (g03-25).
            SEP,
            act("app.about", "About GitRune"),
        ],
    );
    // The `expandToLevel`/`Expand All to Level` rows carry literal labels "1".."5" (menu.rs
    // passes them inline as the entry label).
    vec![
        sub("file", "File", file),
        sub("edit", "Edit", edit),
        view,
        navigate,
        code,
        refactor,
        build,
        run,
        git,
        tools,
        window,
        help,
    ]
}

fn level_label(n: u8) -> &'static str {
    match n {
        1 => "1",
        2 => "2",
        3 => "3",
        4 => "4",
        5 => "5",
        _ => "",
    }
}

/// `code.expandToLevelN` / `code.expandAllToLevelN` (menu.rs:494-515).
fn level_id(n: u8, all: bool) -> &'static str {
    match (n, all) {
        (1, false) => "code.expandToLevel1",
        (2, false) => "code.expandToLevel2",
        (3, false) => "code.expandToLevel3",
        (4, false) => "code.expandToLevel4",
        (5, false) => "code.expandToLevel5",
        (1, true) => "code.expandAllToLevel1",
        (2, true) => "code.expandAllToLevel2",
        (3, true) => "code.expandAllToLevel3",
        (4, true) => "code.expandAllToLevel4",
        (5, true) => "code.expandAllToLevel5",
        _ => "",
    }
}

/// Every action id reachable from the spec (menu.rs `action_ids`, duplicates kept).
pub fn action_ids(menus: &[Node]) -> Vec<&'static str> {
    fn walk(entries: &[Node], out: &mut Vec<&'static str>) {
        for e in entries {
            match e {
                Node::Submenu { children, .. } => walk(children, out),
                Node::Action { id, .. } => out.push(id),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(menus, &mut out);
    out
}

/// The `menu.<id>` catalog (`src/platform/locales/en.json`, the keys g16 cites). IDs whose entry
/// is an ICU `select` resolve with the shell's context: `os = windows` (this build) and
/// `distractionFree = on|off` (`MainMenu.tsx:13-17 label()` + menu.rs `MenuConfig::label`).
pub fn locale_label(id: &str, distraction_free: bool) -> Option<String> {
    let raw = MENU_LABELS.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)?;
    Some(resolve_select(raw, distraction_free))
}

/// The two `select` strings the Windows chrome shows: `menu.app.quit` / `menu.help.showLog`
/// (`{os, select, …}`) and `menu.editor.toggleZen` (`{distractionFree, select, …}` — g02-92).
/// Grammar is flat: `name, select, key {value} key {value} …`; this build is `windows`, and
/// `other` is the fallback arm (`MainMenu.tsx:13-17`).
fn resolve_select(raw: &str, distraction_free: bool) -> String {
    let Some(rest) = raw.trim().strip_prefix('{').and_then(|r| r.strip_suffix('}')) else { return raw.to_string() };
    let Some(comma) = rest.find(',') else { return raw.to_string() };
    let var = rest[..comma].trim();
    let want = match var {
        "os" => "windows",
        "distractionFree" if distraction_free => "on",
        _ => "other",
    };
    // Skip "select," and parse `key {value}` arms.
    let after = rest[comma + 1..].trim_start();
    let Some(comma2) = after.find(',') else { return raw.to_string() };
    let mut arms = after[comma2 + 1..].trim_start();
    let mut fallback: Option<String> = None;
    while let Some(sp) = arms.find('{') {
        let key = arms[..sp].trim();
        let Some(end) = arms[sp..].find('}') else { break };
        let value = arms[sp + 1..sp + end].to_string();
        if key == want {
            return value;
        }
        if key == "other" {
            fallback = Some(value);
        }
        arms = arms[sp + end + 1..].trim_start();
    }
    fallback.unwrap_or_else(|| raw.to_string())
}

/// The label a menu row displays: the `menu.<id>` locale string when present, else the spec's
/// English default (`MainMenu.tsx:13-17` / menu.rs `MenuConfig::label(id, default)`).
pub fn label(id: &str, default: &str, distraction_free: bool) -> String {
    locale_label(id, distraction_free).unwrap_or_else(|| default.to_string())
}

/// The shortcut hint column: the keymap's primary binding, else the spec's `hint` (menu.rs
/// `item_text`: shortcuts.get(id).or(hint)) — never both, and unbound ids show nothing.
pub fn hint_for(id: &str, node_hint: Option<&'static str>) -> Option<&'static str> {
    // accel rows (File › Exit) render the bare label in the reference (render_items: config.label
    // without the tab-appended shortcut), so no hint is consulted for them.
    if id == "app.quit" {
        return None;
    }
    model::keymap_shortcut(id).or(node_hint)
}

// ---------------------------------------------------------------------------
// The action registry: id -> what the shell does with it.
//
// Reference parity: `src/platform/actions.ts` keeps a registry of registered actions; the menu
// drops ids that are absent and `executeAction` on an unregistered id is a silent no-op (~176 ids
// in this branch are listed by the menu/keymap but never registered — g16 gaps). A native shell
// has no console toast, so an unimplemented id here answers with a visible
// "not yet implemented" status line + `eprintln!` — the honest equivalent, and it keeps every row
// clickable (g03: "all rows clickable").
// ---------------------------------------------------------------------------

/// Where a dispatched action id goes. Pure: the routing table is unit-testable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Quit the app (`app.quit`; the reference's Ctrl+Q + File › Exit).
    AppQuit,
    /// `view.toggleTheme` (theme.rs switches dark/light).
    ToggleTheme,
    /// Settings… — the Settings window is W15; a stub toast for now (NOTE).
    Settings,
    /// File › Open… — native folder picker, then open the project (window_open_project).
    OpenProject,
    /// `file.closeProject` — back to the Welcome route (shellActions.ts:64-78, close_project).
    CloseProject,
    /// Back / Forward over the nav history stack (editor-core actions; stub until W4).
    NavBack,
    NavForward,
    /// New Window (`window.new`; multi-window spawn is not wired — no-op + NOTE).
    WindowNew,
    /// Git operations that run through the engine facade for real.
    VcsFetch,
    VcsUpdate,
    VcsPush,
    /// `vcs.newBranch` — opens the New Branch prompt (a real create follows).
    VcsNewBranch,
    /// `vcs.checkoutRevision` — unbound chooser; opens a revision prompt (checkout runs real).
    VcsCheckoutRevision,
    /// Checkout a named branch (branch popup row / argument).
    VcsCheckout,
    /// `vcs.commit` — opens the Commit tool window (the commit form itself is W8).
    ShowCommitToolWindow,
    /// W9 (G11): the stash dialogs' action ids (`vcs.stash` / `vcs.unstash` — the
    /// reference registers both, unbound, actions.tsx:535-548).
    VcsStash,
    /// W9 (G11/G12): the stash toolbar/menu ops + the console's Clear All — panel-owned
    /// ids consumed by the stash dispatch (the reference runs them through components
    /// rather than registered actions; registered here so the ids are first-class).
    VcsStashOp,
    /// W6: a diff action id (DiffNavigator surface, compare.tsx:153-218). Consumed against the
    /// focused viewer; the unfocused fallback is a no-op (reference `when: "diffEditorFocus"`).
    DiffNav,
    /// `toolwindow.<id>` (and the View › Tool Windows rows): tri-state activation.
    #[allow(dead_code)]
    ToggleToolWindow(&'static str),
    /// A caption/window op that this slice cannot perform yet: reported, not silently dropped.
    /// The gear menu / View mode rows use it (fullscreen, plugins, run anything…).
    Stub(&'static str),
    /// View › Appearance › Compact Mode (g02-0): flips the 40→32px chrome (setting key
    /// appearance.compactMode).
    ToggleCompact,
    // ---- W12 (G16/G17): ids wired from toast-parity to real dispatch ----
    /// `vcs.merge` / `vcs.rebase`: the branch picker card (logview reuses the same engine ops).
    VcsMerge,
    VcsRebase,
    /// `vcs.newTag`: the W7 tag dialog against HEAD (vcs_create_tag runs for real).
    VcsNewTag,
    /// `vcs.branches`: opens the branch popup (the checkout surface).
    VcsBranches,
    /// `welcome.recentProjects`: File › Open Recent › Manage Projects… → the Welcome page.
    WelcomeProjects,
    /// `file.reloadFromDisk` / `file.reloadAllFromDisk`: Documents sync + tree/listing reload.
    ReloadFromDisk,
    /// W13 (G21): Git > Pull… opens the Pull dialog (vcs_remote PullFrom), distinct from
    /// vcs.update's Update Project dialog (gitMenuDialogs.tsx:126).
    VcsPull,
    /// W13 (G21): Manage Remotes dialog (gitMenuDialogs.tsx:391).
    VcsManageRemotes,
    /// W13 (G21): Reset HEAD dialog (operations.tsx:352).
    VcsResetHead,
    /// W13: "Settings for New Projects" mode of the same card (file.newProjectsSettings).
    SettingsNewProjects,
    /// W13 (G21): File > New Project… opens the New Project dialog card.
    NewProject,
    /// W13: Git > Clone… routes to the Welcome clone card (the reference's action opens
    /// the same dialog the welcome page embeds, g01-38).
    VcsClone,
    /// `file.openFile`: the single-file picker, the picked file opens in the editor
    /// (windows.ts:389 openFiles(pickFiles(...)) — LightEdit is the reference's other half, D-55).
    OpenFile,
    /// `file.toggleReadOnly`: flips the writable attribute of the active document (statusw card).
    ToggleReadOnly,
    /// `editor.copyPath` / `editor.copyReference` / `editor.copyPathReference`: clipboard copy
    /// of the active document path (or `path:line` for the reference form).
    CopyPathRef,
    /// `editor.nextSplitter` / `editor.prevSplitter`: cycle the active editor pane.
    SplitterFocus,
    /// `navigate.lastEditLocation`: jump to the newest recorded edit place.
    LastEditLocation,
    /// `help.showLog`: reveal the app log directory (the gear row's engine, now an action).
    ShowLog,
    /// `app.about`: the About panel (version line; the gear row's engine).
    AppAbout,
    /// `workbench.stopBackgroundProcesses`: the tasks popup / cancel lane.
    StopTasks,
    /// `layout.restoreDefault`: reset the tool-window layout to the default (g02-63).
    LayoutRestore,
    /// `toolwindow.jumpToLast` / `toolwindow.hideActive` / `toolwindow.maximize` /
    /// `toolwindow.focusEditor`: the active-window chrome ops on the W2 store.
    ToolWindowJumpLast,
    ToolWindowHideActive,
    ToolWindowMaximize,
    ToolWindowFocusEditor,
    /// `navigate.toggleBookmark` / `navigate.showBookmarks`: the shell's flat bookmark list
    /// (reference keeps gutter marks — D-48).
    ToggleBookmark,
    ShowBookmarks,
    /// `vcs.annotate`: the blame card for the tree selection / active document (menu.rs
    /// blame_path lane).
    VcsAnnotate,
    /// `toolwindow.resize{Left,Right,Up,Down}`: stretch the anchor (store size step).
    ToolWindowResize(&'static str),
    /// A declared gap with a named owner slice (menutable::classify -> Blocked): the row is
    /// present + enabled like the reference, the toast states who owns the screen.
    Blocked(&'static str),
    /// Registered-but-unimplemented ids and everything the reference leaves unregistered.
    NotImplemented,
}

/// Resolves one action id (with the menu's optional arg) to its outcome. The ids are exactly the
/// reference's; unknown ids fall through to [`Outcome::NotImplemented`] like the reference's
/// no-op registry.
pub fn route(id: &str) -> Outcome {
    match id {
        "app.quit" => Outcome::AppQuit,
        "view.toggleTheme" => Outcome::ToggleTheme,
        // W13: all three open the real Settings card (settings.rs); dispatch resolves the
        // initial page (appearance / keymap presets, DEFAULT_PAGE otherwise).
        "file.settings" | "settings.appearance" | "settings.keymap" => Outcome::Settings,
        "file.openProject" | "file.openProjectPath" => Outcome::OpenProject,
        "file.closeProject" => Outcome::CloseProject,
        "navigate.back" => Outcome::NavBack,
        "navigate.forward" => Outcome::NavForward,
        "window.new" => Outcome::WindowNew,
        "vcs.fetch" => Outcome::VcsFetch,
        "vcs.update" => Outcome::VcsUpdate,
        // W13: Pull… runs its own dialog now (W2's ledger pinned it to VcsUpdate because
        // showUpdateDialog was unimplemented; w13_pull_routes_its_own_dialog pins the change).
        "vcs.pull" => Outcome::VcsPull,
        "vcs.push" => Outcome::VcsPush,
        "vcs.newBranch" => Outcome::VcsNewBranch,
        "vcs.checkoutRevision" => Outcome::VcsCheckoutRevision,
        "vcs.checkout" => Outcome::VcsCheckout,
        "vcs.commit" => Outcome::ShowCommitToolWindow,
        // W5 (G7/G8): the commit-screen ids resolve against the commit panel in app::dispatch
        // before this table is consulted; routing them here keeps `route` total (the panel
        // consumes them first, so these arms are the no-selection fallback = the reference's
        // "action disabled when the window is closed" behaviour).
        "vcs.commitAndPush"
        | "vcs.toggleAmend"
        | "vcs.showMessageHistory"
        | "vcs.stage"
        | "vcs.unstage"
        | "vcs.changelist.new"
        | "vcs.changelist.edit"
        | "vcs.changelist.delete"
        | "vcs.changelist.setActive"
        | "vcs.changelist.move"
        | "vcs.changelist.commit" => Outcome::ShowCommitToolWindow,
        "toolwindow.project" => Outcome::ToggleToolWindow("project"),
        "toolwindow.commit" => Outcome::ToggleToolWindow("commit"),
        "toolwindow.git" => Outcome::ToggleToolWindow("git"),
        "toolwindow.notifications" | "view.notifications" => Outcome::ToggleToolWindow("notifications"),
        // ---- W12 (G16): ids whose backing exists since W3–W11 — wired instead of toasting ----
        "vcs.merge" => Outcome::VcsMerge,
        "vcs.rebase" => Outcome::VcsRebase,
        "vcs.newTag" => Outcome::VcsNewTag,
        "vcs.branches" => Outcome::VcsBranches,
        "welcome.recentProjects" => Outcome::WelcomeProjects,
        "file.reloadFromDisk" | "file.reloadAllFromDisk" => Outcome::ReloadFromDisk,
        "file.openFile" => Outcome::OpenFile,
        "file.toggleReadOnly" => Outcome::ToggleReadOnly,
        "editor.copyPath" | "editor.copyReference" | "editor.copyPathReference" => Outcome::CopyPathRef,
        "editor.nextSplitter" | "editor.prevSplitter" => Outcome::SplitterFocus,
        "navigate.lastEditLocation" => Outcome::LastEditLocation,
        "help.showLog" => Outcome::ShowLog,
        "app.about" => Outcome::AppAbout,
        "workbench.stopBackgroundProcesses" => Outcome::StopTasks,
        "layout.restoreDefault" => Outcome::LayoutRestore,
        "toolwindow.resizeLeft" => Outcome::ToolWindowResize("left"),
        "toolwindow.resizeRight" => Outcome::ToolWindowResize("right"),
        "toolwindow.resizeUp" => Outcome::ToolWindowResize("top"),
        "toolwindow.resizeDown" => Outcome::ToolWindowResize("bottom"),
        "toolwindow.jumpToLast" => Outcome::ToolWindowJumpLast,
        "toolwindow.hideActive" | "toolwindow.closeContent" => Outcome::ToolWindowHideActive,
        "toolwindow.maximize" => Outcome::ToolWindowMaximize,
        "toolwindow.focusEditor" => Outcome::ToolWindowFocusEditor,
        "navigate.toggleBookmark" => Outcome::ToggleBookmark,
        "navigate.showBookmarks" => Outcome::ShowBookmarks,
        // W12: the Edit-menu clipboard family. The reference registers these ids (appActions.ts:
        // 99-104, hidden actions) and runs them through document.execCommand on the focused web
        // field; a rune-native shell has no execCommand lane yet — declared Blocked (W15), the
        // rows render present + enabled exactly like the reference.
        "edit.undo" | "edit.redo" | "edit.cut" | "edit.copy" | "edit.paste" | "edit.selectAll" => {
            Outcome::Blocked("W15 clipboard/undo bridge (the reference runs document.execCommand)")
        }
        // vcs.annotate (actions.tsx:454): the shell's blame lane exists (menu.rs blame_path used
        // by the tree menu); the menu row runs the same lane for the selection / active file.
        "vcs.annotate" => Outcome::VcsAnnotate,
        // ---- W12 (G16): declared gaps — the reference REGISTERS these ids (its row is live),
        // this shell has no subsystem yet; the row stays present + enabled and the toast names
        // the owner slice (menutable::Class::Blocked is the ledger source; ids that already have
        // a Settings/Stub/WindowNew arm above keep that behaviour and are NOT repeated here).
        // W13: newProjectsSettings opens the SAME card in "Settings for New Projects" mode
        // (settingsTitle, staging.ts:184). Project Structure has no settings-page contribution
        // in the reference dialog (g20 row 189) -> honest Blocked, three-questioned (D-61).
        "file.newProjectsSettings" => Outcome::SettingsNewProjects,
        "file.projectStructure" => {
            Outcome::Blocked("W14 Project Structure screen (no settings page in the reference tree)")
        }
        "file.exportSettings"
        | "file.importSettings"
        | "file.invalidateCaches"
        | "file.togglePowerSave"
        | "file.openInNewWindow"
        | "help.keymapReference" => Outcome::Blocked("W15 owns this screen"),
        // W13 (G21): the New Project dialog card (NewProject.tsx:111-155).
        "file.newProject" => Outcome::NewProject,
        "vcs.operations" | "view.quickSwitchScheme" | "localHistory.recentChanges" | "vcs.showHistoryForSelection" => {
            Outcome::Blocked("W14 owns this surface")
        }
        "find.inPath" | "find.replaceInPath" => Outcome::NotImplemented,
        "navigate.selectIn" => Outcome::Blocked("W14 Select In targets"),
        "view.zoomIn" | "view.zoomOut" | "view.resetZoom" => Outcome::Blocked("W14 IDE zoom"),
        "editor.increaseFontSize" | "editor.decreaseFontSize" | "editor.resetFontSize" => {
            Outcome::Blocked("W14 editor font zoom")
        }
        "code.pasteFromHistory" => Outcome::Blocked("W14 paste-history popup"),
        "vcs.shelve"
        | "vcs.showShelf"
        | "vcs.createPatch"
        | "vcs.applyPatch"
        | "vcs.applyPatchFromClipboard"
        | "vcs.manageRemotes" => Outcome::VcsManageRemotes,
        // W13: routes to the Welcome clone card (the reference's action opens the same
        // dialog; the shell shows it on the welcome route, g01-38..45).
        "vcs.clone" => Outcome::VcsClone,
        "layout.save" | "layout.rename" | "layout.delete" => Outcome::Blocked("W14 layout manager screens"),
        "window.mergeAllWindows"
        | "window.detachTab"
        | "window.next"
        | "window.previous"
        | "window.nextTab"
        | "window.previousTab" => Outcome::Blocked("W15 multi-window host"),
        "workspace.create" | "workspace.open" | "workspace.manage" => Outcome::Blocked("W15 workspace screens"),
        "app.installCli" | "app.uninstallCli" => Outcome::Blocked("W15 CLI installer (PATH is a host op)"),
        "file.renameProject" => Outcome::Blocked("W15 rename-project flow (fs_rename of the root)"),
        "editor.moveToOppositeGroup" | "editor.openInOppositeGroup" | "editor.changeSplitOrientation" => {
            Outcome::Blocked("W14 editor split groups")
        }
        "diff.compareWithClipboard" => Outcome::Blocked("W14 clipboard comparison"),
        "vcs.resetHead" => Outcome::VcsResetHead,
        // Ids the reference lists but never registers in this branch (g03-18/20/24/25, g16): the
        // honest visible answer is a stub line naming the reference behaviour.
        "runAnything.show" => Outcome::Stub("Run Anything is not registered by the reference either (g03-18)"),
        "plugins.settings" => Outcome::Stub("Plugins settings is not registered by the reference (g03-20)"),
        "navigate.searchEverywhere" => Outcome::Stub("Search Everywhere arrives with W15 (no subsystem registered)"),
        "navigate.findAction" => Outcome::Stub("Find Action palette arrives with W15 (no subsystem registered)"),
        "editor.toggleZen" => Outcome::Stub("Distraction Free Mode arrives with W14"),
        "window.toggleFullScreen" => Outcome::Stub("Full screen is a host-window op outside this slice"),
        "toolbar.customize" => Outcome::Stub("The Customize Main Toolbar dialog arrives with W15"),
        "view.toggleCompactMode" => Outcome::ToggleCompact,
        // W6 (G10): the DiffNavigator surface (compare.tsx:153-218). app::dispatch consumes
        // these FIRST while a diff instance is focused (the reference's `when: "diffEditorFocus"`);
        // this arm is the unfocused fallback = `focusedDiffNavigator()?` no-ops in the reference.
        // Registered (19:2x lead directive) so the ids are first-class, never ghost rows.
        "diff.nextDifference"
        | "diff.prevDifference"
        | "diff.nextFile"
        | "diff.prevFile"
        | "diff.showSettings"
        | "diff.jumpToSource"
        | "diff.applyLeftSide"
        | "diff.applyRightSide" => Outcome::DiffNav,
        // W9 (G11/G12): the stash-family ids (the reference registers vcs.stash /
        // vcs.unstash with NO keybinding — g11 [action] rows 33/34; the toolbar/menu rows
        // and git-console Clear All run through the same dispatch). The stash panel and
        // the console store consume them in app::dispatch before this table (like the
        // W5/W7 screen-owned ids); this arm keeps the table total.
        "vcs.stash" | "vcs.unstash" => Outcome::VcsStash,
        "vcs.stash.apply" | "vcs.stash.pop" | "vcs.stash.drop" | "vcs.stash.refresh" | "git.console.clear" => {
            Outcome::VcsStashOp
        }
        _ => Outcome::NotImplemented,
    }
}

/// The ids this slice implements for real (coverage reporting + tests).
pub const IMPLEMENTED: &[&str] = &[
    "app.quit",
    "view.toggleTheme",
    "file.openProject",
    "file.closeProject",
    "navigate.back",
    "navigate.forward",
    "vcs.fetch",
    "vcs.update",
    "vcs.pull",
    "vcs.push",
    "vcs.newBranch",
    "vcs.checkoutRevision",
    "vcs.checkout",
    "vcs.commit",
    "toolwindow.project",
    "toolwindow.commit",
    "toolwindow.git",
    // W9 (G11): the stash dialog actions are REAL now (Stash Changes… / Unstash Changes…
    // open the W9 dialogs; the reference registers both ids, unbound — actions.tsx:535-548).
    "vcs.stash",
    "vcs.unstash",
    // W13 (G20/G21): the settings card + dialog fills now run real screens.
    "file.settings",
    "settings.appearance",
    "settings.keymap",
    "file.newProjectsSettings",
    "file.newProject",
    "vcs.pull",
    "vcs.manageRemotes",
    "vcs.resetHead",
    "vcs.clone",
    // The reference's notifications row is `view.notifications` (shellActions.ts:109); there is no
    // `toolwindow.notifications` keymap entry at all (g03-34: unbound).
    "view.notifications",
];

/// Every action id the Windows menu spec reaches (deduped, sorted) — for the coverage table.
pub fn spec_action_ids() -> Vec<&'static str> {
    let mut ids = action_ids(&spec());
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// `menu.<id>` -> label, from `src/platform/locales/en.json` (the catalog MainMenu.tsx and
/// menu.rs resolve through). ICU `select` strings are resolved by [`resolve_select`] with
/// `os = windows` (this build).
const MENU_LABELS: &[(&str, &str)] = &[
    ("app.about", "About GitRune"),
    ("app.installCli", "Install 'gitrune' Command"),
    ("app.uninstallCli", "Uninstall 'gitrune' Command"),
    // g16 label_drift: the locale catalog owns the Quit label (ICU select; windows arm =
    // "Exit" — the File-menu default already matches, but the key exists in en.json).
    ("app.quit", "{os, select, macos {Quit GitRune} other {Exit}}"),
    ("file.newProject", "New Project…"),
    ("file.new", "New…"),
    ("file.newScratchFile", "New Scratch File…"),
    ("file.openProject", "Open…"),
    ("file.openInNewWindow", "Open in New Window…"),
    ("welcome.recentProjects", "Manage Projects…"),
    ("file.closeProject", "Close Project"),
    ("file.renameProject", "Rename Project…"),
    ("remote.reopenInContainer", "Reopen in Container"),
    ("remote.reloadEnvironment", "Reload Environment"),
    ("file.save", "Save All"),
    ("file.reloadAllFromDisk", "Reload All from Disk"),
    ("file.toggleReadOnly", "Make File Read-only / Writable"),
    ("file.projectStructure", "Project Structure…"),
    ("file.invalidateCaches", "Invalidate Caches…"),
    ("file.exportSettings", "Export Settings…"),
    ("file.importSettings", "Import Settings…"),
    ("file.newProjectsSettings", "Settings for New Projects…"),
    ("file.togglePowerSave", "Power Save Mode"),
    ("file.settings", "Settings…"),
    ("code.pasteFromHistory", "Paste from History…"),
    ("code.pasteAsPlainText", "Paste as Plain Text"),
    ("find.inFile", "Find…"),
    ("find.replaceInFile", "Replace…"),
    ("find.inPath", "Find in Files…"),
    ("find.replaceInPath", "Replace in Files…"),
    ("find.structural", "Search Structurally…"),
    ("find.replaceStructural", "Replace Structurally…"),
    ("find.usages", "Find Usages"),
    ("find.showUsages", "Show Usages"),
    ("editor.copyPath", "Copy Path"),
    ("editor.copyReference", "Copy Reference"),
    ("code.sortLines", "Sort Lines"),
    ("code.reverseLines", "Reverse Lines"),
    ("editor.toggleColumnSelection", "Column Selection Mode"),
    ("macro.startRecording", "Start Macro Recording"),
    ("macro.stopRecording", "Stop Macro Recording"),
    ("macro.playBack", "Play Back Last Macro"),
    ("macro.playSaved", "Play Saved Macros…"),
    ("macro.edit", "Edit Macros…"),
    ("navigate.toggleBookmark", "Toggle Bookmark"),
    ("navigate.toggleBookmarkWithMnemonic", "Toggle Bookmark with Mnemonic"),
    ("navigate.showBookmarks", "Show Bookmarks"),
    ("navigate.nextBookmark", "Next Bookmark"),
    ("navigate.prevBookmark", "Previous Bookmark"),
    (
        "editor.toggleZen",
        "{distractionFree, select, on {Exit Distraction Free Mode} other {Enter Distraction Free Mode}}",
    ),
    ("window.toggleFullScreen", "Toggle Full Screen"),
    ("view.toggleCompactMode", "Compact Mode"),
    ("view.zoomIn", "Zoom In IDE"),
    ("view.zoomOut", "Zoom Out IDE"),
    ("view.resetZoom", "Reset IDE Zoom"),
    ("view.toggleTheme", "Toggle Light/Dark Theme"),
    ("toolbar.customize", "Customize Main Toolbar…"),
    ("code.quickDefinition", "Quick Definition"),
    ("code.quickTypeDefinition", "Quick Type Definition"),
    ("navigate.recentLocations", "Recent Locations"),
    ("navigate.recentFiles", "Recent Files"),
    ("localHistory.recentChanges", "Recent Changes"),
    ("diff.compareWithClipboard", "Compare with Clipboard"),
    ("view.quickSwitchScheme", "Quick Switch Scheme…"),
    ("editor.resetFontSize", "Reset Font Size in All Editors"),
    ("view.notifications", "Notifications"),
    ("navigate.searchEverywhere", "Search Everywhere"),
    ("navigate.gotoClass", "Class…"),
    ("navigate.gotoFile", "File…"),
    ("navigate.gotoSymbol", "Symbol…"),
    ("navigate.gotoLine", "Line/Column…"),
    ("navigate.back", "Back"),
    ("navigate.forward", "Forward"),
    ("navigate.lastEditLocation", "Last Edit Location"),
    ("navigate.nextEditLocation", "Next Edit Location"),
    ("navigate.declaration", "Declaration or Usages"),
    ("navigate.implementation", "Implementation(s)"),
    ("navigate.typeDeclaration", "Type Declaration"),
    ("navigate.superMethod", "Super Method"),
    ("navigate.gotoTest", "Test"),
    ("navigate.fileStructure", "File Structure"),
    ("navigate.showFilePath", "File Path"),
    ("navigate.callHierarchy", "Call Hierarchy"),
    ("navigate.typeHierarchy", "Type Hierarchy"),
    ("navigate.customRegion", "Custom Folding…"),
    ("navigate.nextMethod", "Next Method"),
    ("navigate.previousMethod", "Previous Method"),
    ("navigate.nextError", "Next Highlighted Error"),
    ("navigate.prevError", "Previous Highlighted Error"),
    ("navigate.selectIn", "Select In…"),
    ("code.completion", "Basic"),
    ("code.cyclicExpandWord", "Cyclic Expand Word"),
    ("code.cyclicExpandWordBackward", "Cyclic Expand Word (Backward)"),
    ("code.parameterInfo", "Parameter Info"),
    ("code.quickDocumentation", "Quick Documentation"),
    ("code.expressionTypeInfo", "Expression Type Info"),
    ("code.showErrorDescription", "Error Description"),
    ("editor.contextInfo", "Context Info"),
    ("code.showIntentions", "Show Context Actions"),
    ("code.generate", "Generate…"),
    ("code.overrideMethods", "Override Methods…"),
    ("code.implementMethods", "Implement Methods…"),
    ("code.insertLiveTemplate", "Insert Live Template…"),
    ("code.surroundWith", "Surround With…"),
    ("code.surroundWithLiveTemplate", "Surround with Live Template…"),
    ("code.unwrap", "Unwrap/Remove…"),
    ("code.reformat", "Reformat Code"),
    ("code.autoIndentLines", "Auto-Indent Lines"),
    ("code.optimizeImports", "Optimize Imports"),
    ("code.cleanup", "Code Cleanup…"),
    ("code.commentLine", "Comment with Line Comment"),
    ("code.commentBlock", "Comment with Block Comment"),
    ("code.extendSelection", "Extend Selection"),
    ("code.shrinkSelection", "Shrink Selection"),
    ("code.duplicateLine", "Duplicate Line or Selection"),
    ("code.deleteLine", "Delete Line"),
    ("code.moveStatementUp", "Move Statement Up"),
    ("code.moveStatementDown", "Move Statement Down"),
    ("code.moveElementLeft", "Move Element Left"),
    ("code.moveElementRight", "Move Element Right"),
    ("code.moveLineUp", "Move Line Up"),
    ("code.moveLineDown", "Move Line Down"),
    ("code.foldToggle", "Expand/Collapse"),
    ("code.foldAll", "Collapse All"),
    ("code.unfoldAll", "Expand All"),
    ("code.collapseBlock", "Fold Code Block"),
    ("code.foldSelection", "Fold Selection / Remove Region"),
    ("analyze.inspectCode", "Inspect Code…"),
    ("analyze.inspectFile", "Inspect Current File"),
    ("analyze.locateDuplicates", "Locate Duplicates…"),
    ("analyze.stackTrace", "Analyze Stack Trace or Thread Dump…"),
    ("refactor.thisMenu", "Refactor This…"),
    ("refactor.rename", "Rename…"),
    ("refactor.changeSignature", "Change Signature…"),
    ("refactor.extractVariable", "Introduce Variable…"),
    ("refactor.extractConstant", "Introduce Constant…"),
    ("refactor.extractField", "Introduce Field…"),
    ("refactor.extractParameter", "Introduce Parameter…"),
    ("refactor.extractMethod", "Extract Method…"),
    ("refactor.inline", "Inline…"),
    ("refactor.pullMembersUp", "Pull Members Up…"),
    ("refactor.pushMembersDown", "Push Members Down…"),
    ("refactor.move", "Move…"),
    ("project.copyElement", "Copy…"),
    ("refactor.safeDelete", "Safe Delete…"),
    ("build.buildProject", "Build Project"),
    ("build.buildModule", "Build Module"),
    ("build.rebuildProject", "Rebuild Project"),
    ("build.buildArtifacts", "Build Artifacts"),
    ("run.run", "Run"),
    ("run.debug", "Debug"),
    ("run.runContext", "Run Context Configuration"),
    ("run.debugContext", "Debug Context Configuration"),
    ("run.coverage", "Run with Coverage"),
    ("run.profile", "Profile"),
    ("run.stop", "Stop"),
    ("run.chooseConfig", "Run…"),
    ("run.chooseDebugConfig", "Debug…"),
    ("runAnything.show", "Run Anything…"),
    ("run.editConfigs", "Edit Configurations…"),
    ("debug.attachToProcess", "Attach to Process…"),
    ("debug.resume", "Resume Program"),
    ("debug.pause", "Pause Program"),
    ("debug.stepOver", "Step Over"),
    ("debug.forceStepOver", "Force Step Over"),
    ("debug.stepInto", "Step Into"),
    ("debug.forceStepInto", "Force Step Into"),
    ("debug.smartStepInto", "Smart Step Into"),
    ("debug.stepOut", "Step Out"),
    ("debug.runToCursor", "Run to Cursor"),
    ("debug.forceRunToCursor", "Force Run to Cursor"),
    ("debug.showExecutionPoint", "Show Execution Point"),
    ("debug.resetFrame", "Reset Frame"),
    ("debug.evaluate", "Evaluate Expression…"),
    ("debug.quickEvaluate", "Quick Evaluate Expression"),
    ("debug.reloadChangedClasses", "Reload Changed Classes"),
    ("coverage.hide", "Hide Coverage"),
    ("debug.toggleBreakpoint", "Toggle Line Breakpoint"),
    ("debug.toggleTemporaryBreakpoint", "Toggle Temporary Line Breakpoint"),
    ("debug.toggleMethodBreakpoint", "Toggle Method Breakpoint"),
    ("debug.toggleFieldWatchpoint", "Toggle Field Watchpoint"),
    ("debug.viewBreakpoints", "View Breakpoints…"),
    ("vcs.commit", "Commit…"),
    ("vcs.push", "Push…"),
    ("vcs.update", "Update Project…"),
    ("vcs.pull", "Pull…"),
    ("vcs.fetch", "Fetch"),
    ("vcs.merge", "Merge…"),
    ("vcs.merge.abort", "Abort Merge"),
    ("vcs.rebase", "Rebase…"),
    ("vcs.rebase.abort", "Abort Rebase"),
    ("vcs.rebase.continue", "Continue Rebase"),
    ("vcs.rebase.skip", "Skip Commit"),
    ("vcs.resolveConflicts", "Resolve Conflicts…"),
    ("vcs.branches", "Branches…"),
    ("vcs.newBranch", "New Branch…"),
    ("vcs.newTag", "New Tag…"),
    ("vcs.resetHead", "Reset HEAD…"),
    ("vcs.newWorktree", "New Worktree…"),
    ("vcs.worktrees", "Worktrees…"),
    ("vcs.showLog", "Show Git Log"),
    ("vcs.createPatch", "Create Patch…"),
    ("vcs.applyPatch", "Apply Patch…"),
    ("vcs.applyPatchFromClipboard", "Apply Patch from Clipboard…"),
    ("vcs.shelve", "Shelve Changes…"),
    ("vcs.showShelf", "Show Shelf"),
    ("vcs.stash", "Stash Changes…"),
    ("vcs.unstash", "Unstash Changes…"),
    ("vcs.rollback", "Rollback…"),
    ("vcs.addToVcs", "Add to VCS"),
    ("vcs.annotate", "Annotate with Git Blame"),
    ("vcs.showDiff", "Show Diff"),
    ("vcs.compareWithBranch", "Compare with Branch or Revision…"),
    ("vcs.showHistory", "Show History"),
    ("vcs.showHistoryForSelection", "Show History for Selection"),
    ("vcs.localHistory", "Local History"),
    ("localHistory.putLabel", "Put Label…"),
    ("github.pullRequests", "View Pull Requests"),
    ("github.createPullRequest", "Create Pull Request…"),
    ("github.checkoutPullRequest", "Checkout Pull Request…"),
    ("github.openInBrowser", "Open on GitHub"),
    ("vcs.manageRemotes", "Manage Remotes…"),
    ("vcs.clone", "Clone…"),
    ("vcs.operations", "VCS Operations Popup…"),
    ("vcs.revert.continue", "Continue Revert"),
    ("vcs.revert.abort", "Abort Revert"),
    ("vcs.cherryPick.continue", "Continue Cherry-Pick"),
    ("vcs.cherryPick.abort", "Abort Cherry-Pick"),
    ("http.newRequest", "New HTTP Request"),
    ("http.showToolWindow", "HTTP Client"),
    ("db.showToolWindow", "Database"),
    ("db.newDataSource", "New Data Source…"),
    ("db.openConsole", "Open Query Console"),
    ("vim.toggle", "Vim"),
    ("layout.save", "Save Current Layout as…"),
    ("layout.restoreDefault", "Restore Default Layout"),
    ("layout.rename", "Rename Layout…"),
    ("layout.delete", "Delete Layout…"),
    ("toolwindow.hideActive", "Hide Active Tool Window"),
    ("toolwindow.maximize", "Maximize Tool Window"),
    ("toolwindow.closeContent", "Close Active Tab"),
    ("toolwindow.resizeLeft", "Stretch to Left"),
    ("toolwindow.resizeRight", "Stretch to Right"),
    ("toolwindow.resizeUp", "Stretch to Top"),
    ("toolwindow.resizeDown", "Stretch to Bottom"),
    ("toolwindow.jumpToLast", "Jump to Last Tool Window"),
    ("toolwindow.focusEditor", "Focus Editor"),
    ("editor.nextTab", "Select Next Tab"),
    ("editor.prevTab", "Select Previous Tab"),
    ("editor.pinTab", "Pin Tab"),
    ("editor.closeTab", "Close Tab"),
    ("editor.closeOtherTabs", "Close Other Tabs"),
    ("editor.closeAllTabs", "Close All Tabs"),
    ("editor.reopenClosedTab", "Reopen Closed Tab"),
    ("editor.splitRight", "Split Right"),
    ("editor.splitDown", "Split Down"),
    ("editor.unsplit", "Unsplit"),
    ("editor.moveToOppositeGroup", "Move to Opposite Group"),
    ("editor.openInOppositeGroup", "Open in Opposite Group"),
    ("editor.changeSplitOrientation", "Change Splitter Orientation"),
    ("editor.unsplitAll", "Unsplit All"),
    ("editor.nextSplitter", "Go to Next Splitter"),
    ("editor.prevSplitter", "Go to Previous Splitter"),
    ("window.new", "New Window"),
    ("window.next", "Next Project Window"),
    ("window.previous", "Previous Project Window"),
    ("navigate.findAction", "Find Action…"),
    ("help.keymapReference", "Keymap Reference"),
    (
        "help.showLog",
        "{os, select, macos {Show Log in Finder} windows {Show Log in Explorer} other {Show Log in Files}}",
    ),
    ("toolwindow.hideAll", "Hide All Tool Windows"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_level_order_is_the_menu_rs_assertion() {
        // menu.rs:1628 / g02-101: File Edit View Navigate Code Refactor Build Run Git Tools
        // Window Help — 12 menus on Windows, no app menu.
        let menus = spec();
        let ids: Vec<&str> = menus
            .iter()
            .map(|m| match m {
                Node::Submenu { id, .. } => *id,
                _ => "?",
            })
            .collect();
        assert_eq!(
            ids,
            vec![
                "file", "edit", "view", "navigate", "code", "refactor", "build", "run", "git", "tools", "window",
                "help"
            ]
        );
        let titles: Vec<String> = menus
            .iter()
            .map(|m| match m {
                Node::Submenu { id, label: default, .. } => label(id, default, false),
                _ => String::new(),
            })
            .collect();
        assert_eq!(
            titles,
            vec![
                "File", "Edit", "View", "Navigate", "Code", "Refactor", "Build", "Run", "Git", "Tools", "Window",
                "Help"
            ]
        );
    }

    #[test]
    fn locale_labels_win_over_spec_defaults() {
        // g16/g02-13: labels come from `menu.<id>`; two differ from the Rust defaults.
        assert_eq!(label("navigate.showBookmarks", "Show All Bookmarks…", false), "Show Bookmarks");
        assert_eq!(label("vcs.showLog", "Show Git Log", false), "Show Git Log");
        // An id with no menu.* key keeps the spec default (MainMenu.tsx:13-17).
        assert_eq!(label("workspace.create", "New Workspace…", false), "New Workspace…");
    }

    #[test]
    fn icu_selects_resolve_for_windows_state() {
        // g02-92: the toggleZen label flips with the distractionFree context.
        assert_eq!(label("editor.toggleZen", "Enter Distraction Free Mode", false), "Enter Distraction Free Mode");
        assert_eq!(label("editor.toggleZen", "Enter Distraction Free Mode", true), "Exit Distraction Free Mode");
        // menu.rs show_log: "Show Log in Explorer" on Windows.
        assert_eq!(label("help.showLog", "Show Log in Finder", false), "Show Log in Explorer");
        assert_eq!(label("app.quit", "Exit", false), "Exit");
    }

    #[test]
    fn hint_column_prefers_keymap_then_spec_hint() {
        // menu.rs item_text: shortcuts.get(id).or(hint).
        assert_eq!(hint_for("vcs.commit", None), Some("Ctrl+K"));
        assert_eq!(hint_for("edit.undo", Some("Ctrl+Z")), Some("Ctrl+Z")); // unbound in the keymap
        assert_eq!(hint_for("vcs.checkoutRevision", None), None);
        // File › Exit keeps its native accelerator (menu.rs:256 `accel("app.quit", "Exit",
        // "Ctrl+Q")`): the row renders the bare label — no keymap binding exists for it.
        assert_eq!(hint_for("app.quit", None), None);
        assert_eq!(model::keymap_shortcut("app.quit"), None);
    }

    #[test]
    fn file_menu_matches_the_winlinux_spec() {
        let menus = spec();
        let Node::Submenu { children: file, .. } = &menus[0] else { panic!("file first") };
        // Open Recent renders the recents list, a separator and Manage Projects… (menu.rs:220-224).
        let Node::Submenu { id: "openRecent", children: recent, .. } = &file[9] else { panic!("open recent at 9") };
        assert!(matches!(recent[0], Node::RecentProjects));
        assert!(matches!(recent[1], Node::Separator));
        assert_eq!(recent.len(), 3);
        // Close Project / Save All / Settings / Exit exist with their ids.
        let ids: Vec<&str> = file
            .iter()
            .filter_map(|e| match e {
                Node::Action { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert!(ids.contains(&"file.closeProject"));
        assert!(ids.contains(&"file.save"));
        assert!(ids.contains(&"file.settings"));
        assert!(ids.contains(&"app.quit"));
        assert!(!ids.contains(&"app.checkForUpdates"), "prepared_spec drops it without an endpoint");
    }

    #[test]
    fn git_menu_rows_cover_the_branch_actions() {
        let menus = spec();
        let Node::Submenu { children: git, .. } = &menus[8] else { panic!("git menu") };
        let ids: Vec<&str> = git
            .iter()
            .filter_map(|e| match e {
                Node::Action { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        assert_eq!(&ids[..5], &["vcs.commit", "vcs.push", "vcs.update", "vcs.pull", "vcs.fetch"]);
        assert!(ids.contains(&"vcs.branches"));
        assert!(ids.contains(&"vcs.newBranch"));
    }

    #[test]
    fn routing_table_covers_the_wired_actions() {
        assert_eq!(route("app.quit"), Outcome::AppQuit);
        assert_eq!(route("view.toggleTheme"), Outcome::ToggleTheme);
        assert_eq!(route("vcs.update"), Outcome::VcsUpdate);
        // W13 changed this arm: Pull… opens its own dialog now (ops.ts showUpdateDialog is
        // the vcs.update lane; menu.vcs.pull is gitMenuDialogs showPullDialog).
        assert_eq!(route("vcs.pull"), Outcome::VcsPull, "Pull… opens the Pull dialog (W13)");
        assert_eq!(route("toolwindow.project"), Outcome::ToggleToolWindow("project"));
        assert_eq!(route("view.notifications"), Outcome::ToggleToolWindow("notifications"));
        assert_eq!(route("file.nope"), Outcome::NotImplemented);
        // W6: the DiffNavigator ids resolve (registered per lead 19:2x, compare.tsx:153-218).
        assert_eq!(route("diff.nextDifference"), Outcome::DiffNav);
        assert_eq!(route("diff.applyRightSide"), Outcome::DiffNav);
        assert_eq!(
            route("runAnything.show"),
            Outcome::Stub("Run Anything is not registered by the reference either (g03-18)")
        );
    }

    #[test]
    fn every_routed_spec_id_is_known() {
        // Implemented ids must exist in the spec (typos fail here), and the spec's ids all resolve.
        let ids = spec_action_ids();
        for id in IMPLEMENTED {
            // Branch-popup-routed ids (checkout / checkoutRevision) come from branchMenu.ts and
            // BranchWidget.tsx:133, not from the menu spec; the registered windows' rows arrive
            // through View › Tool Windows (`Entry::Dynamic(DYNAMIC_TOOL_WINDOWS)`).
            if matches!(
                *id,
                "vcs.checkoutRevision"
                    | "vcs.checkout"
                    | "toolwindow.project"
                    | "toolwindow.commit"
                    | "toolwindow.git"
                    // W13: the two deep-link ids come from the View menu's contributed rows
                    // (SettingsDialog window_open page args), not the static Windows spec.
                    | "settings.appearance"
                    | "settings.keymap"
            ) {
                continue;
            }
            assert!(ids.iter().any(|s| s == id), "implemented id {id} is not in the menu spec");
        }
        for id in &ids {
            let _ = route(id);
        }
        // 176-ish ids stay unimplemented, matching the reference (g16). Just count coverage.
        let implemented = ids.iter().filter(|id| !matches!(route(id), Outcome::NotImplemented)).count();
        assert!(implemented >= 20 && implemented < ids.len(), "mixed coverage: {implemented}/{}", ids.len());
    }
}
