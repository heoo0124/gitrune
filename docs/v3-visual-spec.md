# GitRune 0.1.39 视觉与布局基准（v3 规格）

> 采集日期：2026-12-03　采集者：架构师（Qoder Ultimate）
> 用途：rune-v3 的唯一视觉/布局权威。work agent 不许自创任何颜色、尺寸、间距。

---

## 0. 这份文档的权威性

**三个来源，各有分工，不许混用：**

| 来源 | 提供什么 | 位置 |
|---|---|---|
| **① 运行中的 0.1.39（AX 树）** | 面板几何（像素级） | 本文档第 1 节，实测 |
| **② 运行中的 0.1.39（截图）** | 视觉外观、图标、间距观感 | `docs/visual-ref/*.png` |
| **③ `main:src/styles/tokens.css`** | 颜色、字号、行高、圆角 | 1,315 个 CSS 变量 |

**规则**：
- 颜色/字号 → 只准用 ③ 的变量值
- 布局几何 → 只准用 ① 的实测值
- 观感判断 → 以 ② 并排截图为准

---

## 1. 布局几何（AX 树实测）

### 1.1 窗口

```
窗口         1920 × 1050 @ (0, 30)      [逻辑点]
截图         2560 × 1514                [物理像素，2x 缩放]
```

> **注意**：截图像素是逻辑点的 1.333 倍（1920→2560）。写规格时一律用**逻辑点**。

### 1.2 主界面骨架

实测自 AX 树，`base` = WebView 根节点，共 11 个顶层区块：

| # | 角色 | 描述 | 位置 x,y | 尺寸 w×h |
|---:|---|---|---|---|
| 1 | AXGroup | （标题栏区域） | 0, 30 | 2560 × 40 |
| 2 | AXToolbar | **Tool windows**（左侧垂直条） | 0, 70 | **40** × 1440 |
| 3 | AXSplitter | Resize tool window bar | 0, 70 | 2560 × 10 |
| 4 | AXGroup | **Project**（左侧面板） | 40, 70 | **317** × 1056 |
| 5 | AXSplitter | Resize left tool window | 357, 70 | **6** × 1056 |
| 6 | AXGroup | （主区域） | 363, 70 | **2157** × 1056 |
| 7 | AXSplitter | Resize bottom tool window | 40, 1126 | 2480 × **6** |
| 8 | AXGroup | **Git**（底部工具窗） | 40, 1132 | 2480 × **378** |
| 9 | AXSplitter | Resize right tool window bar | 0, 70 | 2560 × 10 |
| 10 | AXToolbar | **Right tool windows**（右侧垂直条） | 2520, 70 | **40** × 1440 |
| 11 | AXGroup | **Status bar** | 0, 1510 | 2560 × **34** |

> 注：位置/尺寸为 AX 报告的物理像素（2x 屏）。换算逻辑点需 ÷1.333。

### 1.3 关键尺寸（换算为逻辑点）

| 元素 | 逻辑尺寸 | 说明 |
|---|---:|---|
| 左侧工具窗竖条 | **30 pt** | 40 / 1.333 |
| 左侧 Project 面板宽 | **238 pt** | 317 / 1.333 |
| 左侧分隔条 | **4.5 pt** | 6 / 1.333 |
| 主区域宽 | **1618 pt** | 2157 / 1.333 |
| 底部工具窗高 | **284 pt** | 378 / 1.333 |
| 底部工具窗分隔条 | **4.5 pt** | 6 / 1.333 |
| 右侧工具窗竖条 | **30 pt** | |
| 状态栏高 | **25.5 pt** | 34 / 1.333 |
| 标题栏高 | **30 pt** | 40 / 1.333 |

### 1.4 面板内部结构

**左侧 Project 面板（317px 宽）**
```
AXGroup  header      @ 0,40   相对面板  317 × 40
AXGroup  [Project]   @ 0,80   相对面板  317 × 1016   ← 树容器
```

**主区域（2157px 宽）**
```
AXGroup  [Editor]    @ 0,0    2157 × 1056
```

**底部 Git 工具窗（2480px 宽）**
```
AXGroup  （标签栏）  @ 0,0    2480 × 40
AXGroup  [Log]       @ 0,40   2480 × 338
```

**状态栏（2560px 宽，7 个元素）**

| # | 角色 | 描述 | x | 宽 |
|---:|---|---|---:|---:|
| 1 | AXGroup | Breadcrumbs | 16 | 357 |
| 2 | AXGroup | （分隔） | 0 | 2560 |
| 3 | AXButton | — | 2303 | 41 |
| 4 | AXPopUpButton | — | 2351 | **28** |
| 5 | AXPopUpButton | — | 2386 | **53** |
| 6 | AXPopUpButton | — | 2446 | **69** |
| 7 | AXCheckBox | Make file read-only | 2522 | 26 |

> **可推断**：状态栏右侧依次是 按钮(41) + 三个下拉(28/53/69) + 复选框(26)。对应 0.1.39 截图里的「行:列 / 编码 / 换行符 / 缩进 / 只读」。

---

## 2. 颜色与度量（tokens.css）

### 2.1 规模

```
1,495 行，1,315 个 CSS 变量
```

### 2.2 主题结构（源码注释原文）

```css
/*
 * Design tokens after PyCharm 2026.1 "Islands".
 * :root                → Islands Dark
 * [data-theme="light"]  → Islands Light（默认）
 * [data-theme="dark-hc"] → 高对比暗色
 * 颜色来自 ManyIslandsDark/Light.theme.json (+ expUI parents)
 * metrics 是 theme JSON 在 100% 缩放下取的值
 * 组件只准用这些变量
 */
```

**这是 0.1.39 的设计来源：PyCharm 2026.1 "Islands"。**

### 2.3 核心色板（Islands Dark，`:root`）

**表面**
```css
--bg-app:              #191a1c
--bg-elev:             #212326
--bg-popup:            #26282c
--bg-floating-toolbar: #33353b
--bg-hover:            #2e2f30
--bg-selected:         #2a4371
--bg-selected-strong:  #2e4d89
--bg-current-line:     #1f2024
--bg-input:            #191a1c
--bg-backdrop:         #26282c
```

**边框**
```css
--border:        #26282c
--border-popup:  #33353b
--border-strong: #40434a
--border-window: #40434a
--control-off:   #5f6269
```

**文字**
```css
--fg-strong:    #dfe1e5
--fg-emphasis:  #d1d3d9
--fg:           #d1d3d9
--fg-secondary: #9fa2a8
--fg-muted:     #8c8f95
--fg-subtle:    #73767c
--fg-faint:     #5f6269
--fg-gutter:    #4b5059
--fg-icon:      #ced0d6
```

**强调色（PyCharm 品牌蓝）**
```css
--accent:     #3871e1
--link:       #71a1fe
--link-hover: #92b7ff
```

**状态**
```css
--danger:  #f57e84
--warning: #d59637
--success: #6db083
--info:    #548af7
```

**VCS 状态色**（关键，Git 客户端最常用）
```css
--vcs-modified: #70aeff
--vcs-added:    #73bd79
```

**编辑器**
```css
--bg-editor-selection:         （见 tokens.css）
--bg-editor-selection-inactive
--bg-current-line:             #1f2024
--bg-breakpoint-line:          #3b2425
--bg-debug-line:               #2a5091
--fg-gutter:                   #4b5059
```

### 2.4 语法高亮色（`--syn*` 系列，约 40 个）

命名规范：`--syn-tag` `--syn-string` `--syn-markup-code` `--syn-escape` `--syn-doc-string` `--syn-variable` …

**work agent 必须从 tokens.css 逐个取值，不许自拟。**

### 2.5 度量

```css
--space-2: 8px    --space-3: 12px    --space-4: 16px
--fw-code: 400    --fw-code-bold: 700
```

---

## 3. 已采集的截图

| 文件 | 内容 | 尺寸 |
|---|---|---|
| `01-workbench-log.png` | 主工作台 + Git 日志页 | 2560×1514 |
| `02-local-changes.png` | Local Changes 变更列表 | 2560×1514 |
| `03-commit.png` | Commit 提交面板 | 2560×1514 |
| `04-stash.png` | Stash 搁置 | 2560×1514 |
| `05-console.png` | Console 控制台 | 2560×1514 |
| `06-worktrees.png` | Worktrees 工作树 | 2560×1514 |
| `07-settings.png` | **设置窗口**（左树 + 右内容） | **980×720** |
| `08-welcome.png` | **欢迎页**（左侧栏 + 项目列表） | 2560×1514 |

采集方式：`osascript` 通过 AX 触发菜单/标签切换 → `screencapture -l <windowid>` 精确截窗口。脚本见第 7 节。

**待采集**（可选）：菜单展开态、hover 态、编辑器语法高亮特写。

---

## 4. 从截图读到的界面结构（0.1.39 实际）

### 4.1 顶部菜单栏（9 项 + 应用名）

```
GitRune   File  Edit  View  Navigate  Code  Refactor  Build  Run  Git  Tools  Window  Help
```

> 注：这是 Tauri 版**原生菜单栏**（macOS 系统菜单）。其中 `Code / Refactor / Build / Run` 是代码开发面，**Rune 版明确不做**（原产品定位已剥离）。

### 4.2 工具栏（第一行，窗口内容区顶部）

```
[分支选择器: gitrune ▾]  [分支: rune-v3 ▾]                    [搜索框: 719字] [图标组] [通知 1]
```

### 4.3 左侧 Project 面板

```
Project ▾                    [折叠] [⋯]
├─ .keys
├─ .openidea                    ← 灰色，可能被 ignore
├─ .vitest
├─ apps
├─ crates
├─ design
├─ docs
├─ e2e
├─ fixtures
│  ├─ folding
│  │  └─ regions.json          ← 当前选中（蓝底）
│  ├─ go-app
│  ├─ java-app
│  ├─ kotlin-gradle
│  ├─ polyglot
│  ├─ python-app
│  ├─ rust-app
│  ├─ ts-app
│  └─ README.md
├─ languages
├─ perf
├─ public
└─ scripts
```

**观察**：缩进约 16pt/层，行高约 22pt，选中行是整行蓝底 + 白字。

### 4.4 编辑器区

```
标签栏：[.gitignore] [.oxfmtrc.json] [.oxlintrc.json] [● regions.json] [⋯] [分屏] [⋯]
        ↑ 当前标签带蓝色下划线 + 关闭按钮
面包屑：（截图未见，需确认）
正文：行号栏（右对齐，灰色）+ 代码区（语法高亮）
```

### 4.5 底部工具窗

```
标签栏：Git | Local Changes | Stash | Log（选中，带下划线） | Console | Worktrees
```

**Log 页左侧（分支树）**
```
🔍 Branch or tag
├─ HEAD (Current Branch)
├─ Local
│  ├─ rune-v3  current
│  ├─ main
│  ├─ rune
│  └─ rune-v2        ← 选中
└─ Remote
   └─ origin
      ├─ main
      ├─ make-pr-test
      ├─ rune
      └─ test-pr-branch
```

**Log 页中间（提交列表）**

列：`提交图 | 消息 | 分支标记 | 作者 | 时间`

**Log 页右侧（详情）**
```
[文件图标] [1997 files]  [⋯]
提交详情（消息正文 + 时间）
```

### 4.6 状态栏

```
左侧：[gitrune] [fixtures/folding/regions.json] 面包屑
右侧：16:11 | LF | UTF-8 | 2 spaces | [通知图标]
```

### 4.7 欢迎页（实测几何）

```
左侧栏   240 px 物理 = 180 pt       (AX 实测)
主区域  2320 px 物理 = 1740 pt       (AX 实测)
占满窗口高度 1474 px 物理 = 1105 pt
```

内容（截图 `08-welcome.png`）：

```
左侧栏：
  [GitRune logo] GitRune
                 0.1.39
                 A Git client with pull requests and an
                 IntelliJ-style workbench
  Projects      ← 选中
  Customize
  （底部）齿轮  Settings

主区域：
  🔍 Search projects                    [Open] [Clone Repository]
  ─────────────────────────────────────────────────────────────
  [G] gitrune         ~/projsourcode/dsh_heoo/gitrune              ⋮
  [D] dbx             ~/projsourcode/dsh_heoo/dbx                  ⋮
  [ES] ec-saas-sentinel  ~/projsourcode/datacenter/ec-saas-sentinel ⋮
  [AA] afc_admin      ~/projsourcode/Idea_work/afc-admin           ⋮
  [EM] ec-saas-mfc    ~/projsourcode/fcs_work/ec-saas-mfc          ⋮
```

**关键**：项目行是「彩色方块首字母图标 + 名称 + 路径 + 右侧 ⋮ 菜单」，不是裸文字。

### 4.8 设置窗口（实测几何）

```
窗口  980 × 720 物理 = 735 × 540 pt
```

内容（截图 `07-settings.png`）：

```
顶部：[●●●] Settings
左侧：搜索框
      树形导航（可折叠分组）
        ▾ Appearance & Behavior
            Appearance          ← 选中
          ▾ System Settings
              Language and Region
              Date Formats
              HTTP Proxy
            Notifications
          Keymap
        ▾ Editor
            General / Code Editing / Font / Color Scheme / File Types / Inlay Hints
        ▾ Version Control
            Commit / Confirmation / Directory Mappings / Issue Navigation
            Log / Shelf / Git / GitHub

右侧：面包屑  Appearance & Behavior › Appearance     [← →]
      内容区（标签在左，控件在右，成对排列）
        Theme:              [Islands Light ▾]  □ Sync with OS  ?
        Editor color scheme:[Theme default ▾]
        Accent colour:      ● ● ● ● ●  [#rrggbb]
        □ Different tool window background
          └ 说明文字
        ── Accessibility ──
        Zoom:               [100% ▾]   Change with ⌃⌘= or ⌃-. Set to 100% with ⌃⌘0
        □ Use custom font:  [Inter]  [Refresh]
           Fallback font:   [None]   [Refresh]
           Size:            [13]
        □ Use contrast scrollbars
        □ Adjust colors for red-green vision deficiency
          └ For protanopia and deuteranopia.
        ── UI Options ──
        □ Compact mode                    □ Drag-and-drop with Alt pressed only
          UI elements take up less screen   Applies to editor tabs and tool window buttons
          space
        □ Always show full path in window header
        □ Use smaller indents in trees
        □ Use project colors in main toolbar
        □ Display icons in menu items
底部：[Cancel] [Apply] [OK]
```

**这就是"IDEA 那套交互"的具体样子**：左树右内容、每组一个标题下划线分隔、控件右对齐成列、复选框带说明小字、底部三按钮。
---

## 5. work agent 的硬约束

```
1. 颜色只准从 tokens.css 取值。禁止任何 #hex、rgb() 字面量在代码里出现。
   写错颜色 → 打回。

2. 尺寸只准用本文档第 1 节的实测值，或 tokens.css 的 --space-* 变量。
   需要新尺寸 → 上报，不许估。

3. 布局结构只准照第 4 节的描述。想改结构 → 上报，不许自创。

4. 每个 UI 任务完成后，必须截图，与 docs/visual-ref/ 里对应截图并排放在一起。
   对不上 → 不许说完成。

5. 不许说"看起来差不多"。要给出具体差异，或给出"像素级一致"的判断依据。
```

---

## 6. 采集限制（如实记录）

| 项 | 状态 | 说明 |
|---|---|---|
| 窗口截图 | ✅ 已验证 | `screencapture -l <windowid>` 可用 |
| AX 顶层骨架 | ✅ 已验证 | 11 个区块，几何精确 |
| AX 深 4 层以上 | ❌ 报错 | `AppleEvent 处理程序失败 (-10000)`，WebView 内部行级元素读不到 |
| 悬浮/悬停态 | ❌ 未采集 | 需要交互触发 |
| 字体精确值 | ⚠️ 部分 | tokens.css 有 `--fw-code`；字号需另查 |

**AX 读不到 WebView 内部行级元素，所以第 4 节的界面细节来自截图目视，不是 AX 实测。** 这一点必须让 work agent 知道：**几何用第 1 节（实测），列表内容用第 4 节（目视，可能有出入）。**

---

## 7. 采集方法（可复现）

### 7.1 前置：屏幕录制授权

`screencapture` 需要 DSH 在「系统设置 → 隐私与安全性 → 屏幕录制」中授权，授权后必须重启 DSH。

验证：`screencapture -x -o /tmp/t.png && ls -la /tmp/t.png`（输出字节数即成功）

### 7.2 找窗口 ID（只截 GitRune，不截别的）

```swift
// /tmp/winid.swift
import CoreGraphics
let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
for w in list {
    let owner = w[kCGWindowOwnerName as String] as? String ?? ""
    let num = w[kCGWindowNumber as String] as? Int ?? 0
    let b = w[kCGWindowBounds as String] as? [String: Any] ?? [:]
    if owner.lowercased().contains("gitrune") { print("id=\(num) bounds=\(b)") }
}
```

### 7.3 精确截图

```sh
screencapture -x -o -l <windowid> out.png
```

### 7.4 AX 采集骨架

```sh
osascript -e 'tell application "System Events" to tell process "gitrune" \
  set base to group 1 of UI element 1 of UI element 1 of UI element 1 of group 1 of window 1 \
  ...'
```

### 7.5 切换底部标签（radio button）

```sh
osascript -e 'tell application "System Events" to tell process "gitrune" \
  set tg to UI element 2 of UI element 1 of UI element 8 of base \
  perform action "AXPress" of (first radio button of tg whose title is "Local Changes")'
```

### 7.6 经验记录

| 遇到的问题 | 解法 |
|---|---|
| `screencapture` 报 `could not create image from display` | 屏幕录制未授权；授权后重启 DSH |
| 截到 DSH 自己而不是 GitRune | 用 `CGWindowListCopyWindowInfo` 找窗口 ID，`-l` 精确截 |
| 窗口在屏幕外（y=-1050） | `set position of window 1 to {0, 30}` 摆正 |
| AX 报 `-10000 AppleEvent 处理程序失败` | 下钻超过 4 层就失败，WebView 内部行级元素读不到 |
| 菜单项 title 带快捷键后缀 | 用 `starts with` 匹配而非全等 |
