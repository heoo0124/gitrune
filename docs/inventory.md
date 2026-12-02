# 功能清点：`main` → Rune 版（397 项全覆盖）

**这份清单等你审过才动代码。**

## 数据来源

```sh
git ls-tree -r --name-only main | grep "^src/" \
  | while read f; do git show "main:$f"; done \
  | grep -oE 'id: "[a-z]+\.[a-zA-Z.]+"' | sort -u
```

404 个 id，去掉 7 个测试夹具（`a.b`、`hidden.one`、`my.action`、`not.registered`、
`index.ts`、`late.ts`、`util.ts`）后剩 **397 个，下面每一个都点名列出**。

## 三档处置

| 标记 | 含义 | 数量 |
|---|---|---:|
| **P** | 移植：真功能，Rune 版要有 | **309** |
| **N** | 架构上不需要：存在只因为 Tauri 把前端和 Rust 分成两个进程 | **49** |
| **X** | 明确不做：代码开发面，README「What this is」写明剥离 | **39** |

`N` 和 `X` 都需要你确认。**如果你认为某个 N 或 X 应该算 P，告诉我**——这正是上一轮出错的
地方（我自己定了范围，把 IDE 壳整个判成范围外）。

---

## vcs —— 版本控制（128 项 · P 122 / N 6 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `vcs.acceptBoth` | **P** |  |
| `vcs.acceptTheirs` | **P** |  |
| `vcs.acceptYours` | **P** |  |
| `vcs.addToVcs` | **P** |  |
| `vcs.annotate` | **P** |  |
| `vcs.applyPatch` | **P** |  |
| `vcs.applyPatchFromClipboard` | **P** |  |
| `vcs.bookmarks` | **P** |  |
| `vcs.branch` | **P** |  |
| `vcs.branches` | **P** |  |
| `vcs.changeMarkers` | **P** |  |
| `vcs.changelist.commit` | **P** |  |
| `vcs.changelist.delete` | **P** |  |
| `vcs.changelist.edit` | **P** |  |
| `vcs.changelist.move` | **P** |  |
| `vcs.changelist.new` | **P** |  |
| `vcs.changelist.setActive` | **P** |  |
| `vcs.checkoutRevision` | **P** |  |
| `vcs.cherryPick.abort` | **P** |  |
| `vcs.cherryPick.continue` | **P** |  |
| `vcs.clone` | **P** |  |
| `vcs.commit` | **P** |  |
| `vcs.commitAndPush` | **P** |  |
| `vcs.compareWithBranch` | **P** |  |
| `vcs.confirmation` | **N** |  |
| `vcs.conflict` | **P** |  |
| `vcs.createPatch` | **P** |  |
| `vcs.dialogs` | **N** |  |
| `vcs.fetch` | **P** |  |
| `vcs.git` | **N** |  |
| `vcs.github` | **N** |  |
| `vcs.gutter` | **P** |  |
| `vcs.issueNavigation` | **P** |  |
| `vcs.localHistory` | **P** |  |
| `vcs.log` | **P** |  |
| `vcs.log.branches.delete` | **P** |  |
| `vcs.log.branches.navigate` | **P** |  |
| `vcs.log.branches.new` | **P** |  |
| `vcs.log.branches.toggleFavorite` | **P** |  |
| `vcs.log.branches.update` | **P** |  |
| `vcs.log.changes.compareBeforeWithLocal` | **P** |  |
| `vcs.log.changes.compareWithLocal` | **P** |  |
| `vcs.log.changes.diffPreview` | **P** |  |
| `vcs.log.changes.getFromRevision` | **P** |  |
| `vcs.log.changes.groupByDirectory` | **P** |  |
| `vcs.log.changes.jumpToSource` | **P** |  |
| `vcs.log.changes.revert` | **P** |  |
| `vcs.log.changes.showDiff` | **P** |  |
| `vcs.log.checkoutRevision` | **P** |  |
| `vcs.log.cherryPick` | **P** |  |
| `vcs.log.collapseLinear` | **P** |  |
| `vcs.log.compareVersions` | **P** |  |
| `vcs.log.compareWithLocal` | **P** |  |
| `vcs.log.copyRevision` | **P** |  |
| `vcs.log.createPatch` | **P** |  |
| `vcs.log.dropCommit` | **P** |  |
| `vcs.log.editMessage` | **P** |  |
| `vcs.log.expandLinear` | **P** |  |
| `vcs.log.fixup` | **P** |  |
| `vcs.log.goToChild` | **P** |  |
| `vcs.log.goToParent` | **P** |  |
| `vcs.log.goToRef` | **P** |  |
| `vcs.log.interactiveRebase` | **P** |  |
| `vcs.log.newBranch` | **P** |  |
| `vcs.log.newTag` | **P** |  |
| `vcs.log.openExternal` | **P** |  |
| `vcs.log.openInBrowser` | **P** |  |
| `vcs.log.pushUpToHere` | **P** |  |
| `vcs.log.rebaseOntoCommit` | **P** |  |
| `vcs.log.resetToHere` | **P** |  |
| `vcs.log.revealBookmark` | **P** |  |
| `vcs.log.revert` | **P** |  |
| `vcs.log.showBranches` | **P** |  |
| `vcs.log.squashCommits` | **P** |  |
| `vcs.log.squashInto` | **P** |  |
| `vcs.log.undoCommit` | **P** |  |
| `vcs.manageRemotes` | **P** |  |
| `vcs.mappings` | **N** |  |
| `vcs.marks` | **P** |  |
| `vcs.merge` | **P** |  |
| `vcs.merge.abort` | **P** |  |
| `vcs.mergeRebase` | **P** |  |
| `vcs.newBranch` | **P** |  |
| `vcs.newTag` | **P** |  |
| `vcs.newWorktree` | **P** |  |
| `vcs.nextChange` | **P** |  |
| `vcs.nextConflict` | **P** |  |
| `vcs.openDiff` | **P** |  |
| `vcs.operations` | **N** |  |
| `vcs.prevChange` | **P** |  |
| `vcs.prevConflict` | **P** |  |
| `vcs.pull` | **P** |  |
| `vcs.push` | **P** |  |
| `vcs.rebase` | **P** |  |
| `vcs.rebase.abort` | **P** |  |
| `vcs.rebase.continue` | **P** |  |
| `vcs.rebase.skip` | **P** |  |
| `vcs.refresh` | **P** |  |
| `vcs.resetHead` | **P** |  |
| `vcs.resolveConflicts` | **P** |  |
| `vcs.revert.abort` | **P** |  |
| `vcs.revert.continue` | **P** |  |
| `vcs.rollback` | **P** |  |
| `vcs.shelf` | **P** |  |
| `vcs.shelf.compareLocal` | **P** |  |
| `vcs.shelf.copyPatch` | **P** |  |
| `vcs.shelf.createPatch` | **P** |  |
| `vcs.shelf.delete` | **P** |  |
| `vcs.shelf.importPatches` | **P** |  |
| `vcs.shelf.refresh` | **P** |  |
| `vcs.shelf.rename` | **P** |  |
| `vcs.shelf.showDiff` | **P** |  |
| `vcs.shelf.showDiffNewTab` | **P** |  |
| `vcs.shelve` | **P** |  |
| `vcs.showCommit` | **P** |  |
| `vcs.showDiff` | **P** |  |
| `vcs.showHistory` | **P** |  |
| `vcs.showHistoryForSelection` | **P** |  |
| `vcs.showLog` | **P** |  |
| `vcs.showMessageHistory` | **P** |  |
| `vcs.showShelf` | **P** |  |
| `vcs.stash` | **P** |  |
| `vcs.status` | **P** |  |
| `vcs.toggleAmend` | **P** |  |
| `vcs.unshelve` | **P** |  |
| `vcs.unstash` | **P** |  |
| `vcs.update` | **P** |  |
| `vcs.worktrees` | **P** |  |

## editor —— 编辑器（58 项 · P 37 / N 12 / X 9）

| action | 处置 | 说明 |
|---|---|---|
| `editor.addOrRemoveCaret` | **P** |  |
| `editor.breadcrumbs` | **P** |  |
| `editor.caret` | **X** |  |
| `editor.changeSplitOrientation` | **N** |  |
| `editor.closeAllTabs` | **P** |  |
| `editor.closeOtherTabs` | **P** |  |
| `editor.closeTab` | **P** |  |
| `editor.codeEditing` | **X** |  |
| `editor.colorScheme` | **N** |  |
| `editor.colorScheme.debugger` | **N** |  |
| `editor.colorScheme.general` | **N** |  |
| `editor.copyPath` | **P** |  |
| `editor.copyPathReference` | **P** |  |
| `editor.copyPathWithLineNumber` | **P** |  |
| `editor.copyReference` | **P** |  |
| `editor.decreaseFontSize` | **P** |  |
| `editor.document` | **P** |  |
| `editor.encoding` | **P** |  |
| `editor.files` | **P** |  |
| `editor.font` | **P** |  |
| `editor.formatDocument` | **X** |  |
| `editor.general` | **P** |  |
| `editor.general.appearance` | **P** |  |
| `editor.general.autoImport` | **X** |  |
| `editor.general.breadcrumbs` | **P** |  |
| `editor.general.codeCompletion` | **X** |  |
| `editor.general.codeFolding` | **P** |  |
| `editor.general.editorTabs` | **P** |  |
| `editor.general.gutterIcons` | **P** |  |
| `editor.general.inlineCompletion` | **X** |  |
| `editor.general.richTextCopy` | **P** |  |
| `editor.general.smartKeys` | **X** |  |
| `editor.general.stickyLines` | **X** |  |
| `editor.gotoLine` | **P** |  |
| `editor.increaseFontSize` | **P** |  |
| `editor.indent` | **P** |  |
| `editor.inlayHints` | **X** |  |
| `editor.lineEnding` | **P** |  |
| `editor.moveToOppositeGroup` | **N** |  |
| `editor.navigationBar` | **P** |  |
| `editor.nextSplitter` | **N** |  |
| `editor.nextTab` | **P** |  |
| `editor.openInOppositeGroup` | **N** |  |
| `editor.pasteHistory` | **P** |  |
| `editor.pasteHistory.paste` | **P** |  |
| `editor.pasteHistory.remove` | **P** |  |
| `editor.pinTab` | **P** |  |
| `editor.prevSplitter` | **N** |  |
| `editor.prevTab` | **P** |  |
| `editor.readOnly` | **P** |  |
| `editor.reopenClosedTab` | **P** |  |
| `editor.resetFontSize` | **P** |  |
| `editor.splitDown` | **N** |  |
| `editor.splitRight` | **N** |  |
| `editor.toggleColumnSelection` | **P** |  |
| `editor.toggleSoftWrap` | **P** |  |
| `editor.unsplit` | **N** |  |
| `editor.unsplitAll` | **N** |  |

## project —— 项目树（39 项 · P 34 / N 1 / X 4）

| action | 处置 | 说明 |
|---|---|---|
| `project.collapseAll` | **P** |  |
| `project.compareWith` | **P** |  |
| `project.copy` | **P** |  |
| `project.copyAbsolutePath` | **P** |  |
| `project.copyElement` | **P** |  |
| `project.copyFileName` | **P** |  |
| `project.copyPath` | **P** |  |
| `project.copyRelativePath` | **P** |  |
| `project.copySourceRootPath` | **P** |  |
| `project.cut` | **P** |  |
| `project.delete` | **P** |  |
| `project.dontOpen` | **N** |  |
| `project.expandAll` | **P** |  |
| `project.findInFolder` | **P** |  |
| `project.findUsages` | **X** |  |
| `project.move` | **P** |  |
| `project.newFile` | **P** |  |
| `project.newFolder` | **P** |  |
| `project.newInThisDirectory` | **P** |  |
| `project.newPopup` | **P** |  |
| `project.open` | **P** |  |
| `project.openInTerminal` | **X** |  |
| `project.optimizeImports` | **X** |  |
| `project.paste` | **P** |  |
| `project.previewRestricted` | **P** |  |
| `project.reformatCode` | **X** |  |
| `project.refresh` | **P** |  |
| `project.reloadFromDisk` | **P** |  |
| `project.removeTrustedLocation` | **P** |  |
| `project.rename` | **P** |  |
| `project.renameInline` | **P** |  |
| `project.restrictedMode` | **P** |  |
| `project.reveal` | **P** |  |
| `project.revealInFinder` | **P** |  |
| `project.revokeTrust` | **P** |  |
| `project.showHistory` | **P** |  |
| `project.trust` | **P** |  |
| `project.trustDialog` | **P** |  |
| `project.undoMove` | **P** |  |

## github —— GitHub（35 项 · P 33 / N 2 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `github.addMultilineReviewComment` | **P** |  |
| `github.addReviewComment` | **P** |  |
| `github.changeRepository` | **P** |  |
| `github.checkoutPullRequest` | **P** |  |
| `github.createPullRequest` | **P** |  |
| `github.dialogs` | **N** |  |
| `github.openInBrowser` | **P** |  |
| `github.pullRequest` | **P** |  |
| `github.pullRequest.checkoutBranch` | **P** |  |
| `github.pullRequest.copyUrl` | **P** |  |
| `github.pullRequest.deleteMergedBranch` | **P** |  |
| `github.pullRequest.diff.addComment` | **P** |  |
| `github.pullRequest.diff.addMultilineComment` | **P** |  |
| `github.pullRequest.diff.nextComment` | **P** |  |
| `github.pullRequest.diff.previousComment` | **P** |  |
| `github.pullRequest.diff.refreshReview` | **P** |  |
| `github.pullRequest.openInBrowser` | **P** |  |
| `github.pullRequest.openInWorktree` | **N** |  |
| `github.pullRequest.refresh` | **P** |  |
| `github.pullRequest.reviewMode` | **P** |  |
| `github.pullRequest.reviewMode.showDiff` | **P** |  |
| `github.pullRequest.show` | **P** |  |
| `github.pullRequest.showInToolWindow` | **P** |  |
| `github.pullRequest.showTimeline` | **P** |  |
| `github.pullRequest.submitReview` | **P** |  |
| `github.pullRequest.timeline.refresh` | **P** |  |
| `github.pullRequest.toggleViewed` | **P** |  |
| `github.pullRequest.updateBranch` | **P** |  |
| `github.pullRequests` | **P** |  |
| `github.refresh` | **P** |  |
| `github.review` | **P** |  |
| `github.reviewMode` | **P** |  |
| `github.reviewThreads` | **P** |  |
| `github.selectOpenedPullRequest` | **P** |  |
| `github.toggleViewed` | **P** |  |

## file —— 文件与项目（22 项 · P 18 / N 4 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `file.closeProject` | **P** |  |
| `file.exportSettings` | **P** |  |
| `file.importSettings` | **P** |  |
| `file.invalidateCaches` | **N** |  |
| `file.new` | **P** |  |
| `file.newProject` | **P** |  |
| `file.newProjectsSettings` | **N** |  |
| `file.openFile` | **P** |  |
| `file.openInNewWindow` | **N** |  |
| `file.openPaths` | **P** |  |
| `file.openProject` | **P** |  |
| `file.openProjectPath` | **P** |  |
| `file.openRecent` | **P** |  |
| `file.openRecentProject` | **P** |  |
| `file.projectStructure` | **P** |  |
| `file.reloadAllFromDisk` | **P** |  |
| `file.reloadFromDisk` | **P** |  |
| `file.renameProject` | **P** |  |
| `file.save` | **P** |  |
| `file.settings` | **P** |  |
| `file.togglePowerSave` | **N** |  |
| `file.toggleReadOnly` | **P** |  |

## window —— 窗口与标签（14 项 · P 9 / N 5 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `window.closeOtherTabs` | **P** |  |
| `window.closeTab` | **P** |  |
| `window.closeTabsToLeft` | **P** |  |
| `window.closeTabsToRight` | **P** |  |
| `window.detachTab` | **N** |  |
| `window.mergeAllWindows` | **N** |  |
| `window.new` | **N** |  |
| `window.next` | **N** |  |
| `window.nextTab` | **P** |  |
| `window.previous` | **N** |  |
| `window.previousTab` | **P** |  |
| `window.reorderTabs` | **P** |  |
| `window.selectTab` | **P** |  |
| `window.toggleFullScreen` | **P** |  |

## app —— 应用（13 项 · P 4 / N 9 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `app.about` | **P** |  |
| `app.checkForUpdates` | **N** |  |
| `app.installCli` | **N** |  |
| `app.invalidateCaches` | **N** |  |
| `app.keymapReference` | **P** |  |
| `app.lightEdit` | **N** |  |
| `app.newProject` | **P** |  |
| `app.powerSave` | **N** |  |
| `app.quit` | **P** |  |
| `app.restart` | **N** |  |
| `app.termination` | **N** |  |
| `app.uninstallCli` | **N** |  |
| `app.workspace` | **N** |  |

## diff —— 差异查看（13 项 · P 13 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `diff.applyLeftSide` | **P** |  |
| `diff.applyRightSide` | **P** |  |
| `diff.compareDirectories` | **P** |  |
| `diff.compareFiles` | **P** |  |
| `diff.compareTexts` | **P** |  |
| `diff.compareWith` | **P** |  |
| `diff.compareWithClipboard` | **P** |  |
| `diff.jumpToSource` | **P** |  |
| `diff.nextDifference` | **P** |  |
| `diff.nextFile` | **P** |  |
| `diff.prevDifference` | **P** |  |
| `diff.prevFile` | **P** |  |
| `diff.showSettings` | **P** |  |

## navigate —— 导航（11 项 · P 7 / N 0 / X 4）

| action | 处置 | 说明 |
|---|---|---|
| `navigate.back` | **P** |  |
| `navigate.forward` | **P** |  |
| `navigate.gotoLine` | **P** |  |
| `navigate.lastEditLocation` | **X** |  |
| `navigate.navigationBar` | **P** |  |
| `navigate.nextEditLocation` | **X** |  |
| `navigate.nextOccurrence` | **X** |  |
| `navigate.prevOccurrence` | **X** |  |
| `navigate.selectIn` | **P** |  |
| `navigate.selectInProjectView` | **P** |  |
| `navigate.showFilePath` | **P** |  |

## find —— 查找（9 项 · P 0 / N 0 / X 9）

| action | 处置 | 说明 |
|---|---|---|
| `find.field.newLine` | **X** | 代码开发面：查找/引用索引 |
| `find.field.recentSearches` | **X** | 代码开发面：查找/引用索引 |
| `find.inFile` | **X** | 代码开发面：查找/引用索引 |
| `find.next` | **X** | 代码开发面：查找/引用索引 |
| `find.openInWindow` | **X** | 代码开发面：查找/引用索引 |
| `find.previous` | **X** | 代码开发面：查找/引用索引 |
| `find.replaceInFile` | **X** | 代码开发面：查找/引用索引 |
| `find.scrollToResults` | **X** | 代码开发面：查找/引用索引 |
| `find.usages` | **X** | 代码开发面：查找/引用索引 |

## view —— 视图（7 项 · P 7 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `view.notifications` | **P** |  |
| `view.quickSwitchScheme` | **P** |  |
| `view.resetZoom` | **P** |  |
| `view.toggleCompactMode` | **P** |  |
| `view.toggleTheme` | **P** |  |
| `view.zoomIn` | **P** |  |
| `view.zoomOut` | **P** |  |

## toolwindow —— 工具窗（6 项 · P 6 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `toolwindow.closeContent` | **P** |  |
| `toolwindow.focusEditor` | **P** |  |
| `toolwindow.hideActive` | **P** |  |
| `toolwindow.hideAll` | **P** |  |
| `toolwindow.jumpToLast` | **P** |  |
| `toolwindow.maximize` | **P** |  |

## layout —— 布局（5 项 · P 0 / N 5 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `layout.delete` | **N** | 多套布局预设：Tauri 概念，Rune 只有一套 layout.toml |
| `layout.rename` | **N** | 多套布局预设：Tauri 概念，Rune 只有一套 layout.toml |
| `layout.restore` | **N** | 多套布局预设：Tauri 概念，Rune 只有一套 layout.toml |
| `layout.restoreDefault` | **N** | 多套布局预设：Tauri 概念，Rune 只有一套 layout.toml |
| `layout.save` | **N** | 多套布局预设：Tauri 概念，Rune 只有一套 layout.toml |

## gear —— 设置入口（4 项 · P 4 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `gear.customizeToolbar` | **P** |  |
| `gear.keymap` | **P** |  |
| `gear.theme` | **P** |  |
| `gear.viewMode` | **P** |  |

## settings —— 设置（4 项 · P 4 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `settings.appearance` | **P** |  |
| `settings.assignShortcut` | **P** |  |
| `settings.dialog` | **P** |  |
| `settings.keymap` | **P** |  |

## workbench —— 工作台（4 项 · P 3 / N 0 / X 1）

| action | 处置 | 说明 |
|---|---|---|
| `workbench.customizeToolbar` | **P** |  |
| `workbench.info` | **P** |  |
| `workbench.stopBackgroundProcesses` | **P** |  |
| `workbench.tasks` | **X** |  |

## workspace —— 工作区（4 项 · P 0 / N 4 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `workspace.create` | **N** | 多项目工作区：Tauri 概念 |
| `workspace.manage` | **N** | 多项目工作区：Tauri 概念 |
| `workspace.open` | **N** | 多项目工作区：Tauri 概念 |
| `workspace.removeProject` | **N** | 多项目工作区：Tauri 概念 |

## general —— 通用（3 项 · P 3 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `general.dateFormats` | **P** |  |
| `general.httpProxy` | **P** |  |
| `general.language` | **P** |  |

## templates —— 模板（3 项 · P 0 / N 0 / X 3）

| action | 处置 | 说明 |
|---|---|---|
| `templates.new.file` | **X** | 代码模板：代码开发面 |
| `templates.new.python` | **X** | 代码模板：代码开发面 |
| `templates.new.stylesheet` | **X** | 代码模板：代码开发面 |

## code —— 代码操作（2 项 · P 0 / N 0 / X 2）

| action | 处置 | 说明 |
|---|---|---|
| `code.fold` | **X** | 代码折行/分号：代码开发面 |
| `code.splitLine` | **X** | 代码折行/分号：代码开发面 |

## help —— 帮助（2 项 · P 2 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `help.keymapReference` | **P** |  |
| `help.showLog` | **P** |  |

## run —— 运行（2 项 · P 0 / N 0 / X 2）

| action | 处置 | 说明 |
|---|---|---|
| `run.lens` | **X** | 运行配置：代码开发面 |
| `run.widget` | **X** | 运行配置：代码开发面 |

## toolbar —— 工具栏（2 项 · P 2 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `toolbar.customize` | **P** |  |
| `toolbar.reset` | **P** |  |

## http —— HTTP（1 项 · P 0 / N 0 / X 1）

| action | 处置 | 说明 |
|---|---|---|
| `http.newRequest` | **X** | HTTP 客户端：代码开发面 |

## languages —— 语言服务（1 项 · P 0 / N 0 / X 1）

| action | 处置 | 说明 |
|---|---|---|
| `languages.servers` | **X** | 语言服务器：代码开发面 |

## perf —— 性能（1 项 · P 0 / N 0 / X 1）

| action | 处置 | 说明 |
|---|---|---|
| `perf.memory` | **X** | 性能面板：Tauri 开发工具 |

## plugin —— 插件（1 项 · P 0 / N 0 / X 1）

| action | 处置 | 说明 |
|---|---|---|
| `plugin.acme.diagram.canvas` | **X** | 插件系统：产品有意剥离 |

## recent —— 最近（1 项 · P 0 / N 1 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `recent.none` | **N** | 空态占位，非动作 |

## terminal —— 终端（1 项 · P 0 / N 0 / X 1）

| action | 处置 | 说明 |
|---|---|---|
| `terminal.openAt` | **X** | 终端：代码开发面 |

## welcome —— 欢迎页（1 项 · P 1 / N 0 / X 0）

| action | 处置 | 说明 |
|---|---|---|
| `welcome.recentProjects` | **P** |  |

---

## 需要你重点确认的四处

1. **`find.*` 9 项**（编辑器内查找替换）我判了 **X**（代码开发面）。但查找替换是编辑器的
   基本能力——**如果你要，这 9 项变 P**，工作量约 +10%。
2. **`editor.splitDown` / `splitRight` / `unsplit` 等 9 项**我判了 **N**（编辑器分屏组）。
   Rune 窗口只有一个编辑区。**如果你要分屏，这批变 P**，工作量很大。
3. **`layout.*` 5 项 + `workspace.*` 4 项**我判了 **N**（多套布局预设/多项目工作区）。
   「保存多套布局」对 IDE 是常用功能，**如果你要，变 P**。
4. **`app.installCli` / `uninstallCli`** 我判了 **N**（Rune 版是单个 .app，没有 CLI 子命令）。
   老版那个「GitRune 菜单 → Install 'gitrune' Command」就是这两项。

## 下一步

确认后我会：
1. 建 `docs/parity-v2.md` 记录你确认的版本
2. 按 P 项逐条做，每条留端到端证据（真实仓库 + 元素树/像素测量）
3. 每完成一块跑 gate-fast 并向你汇报
