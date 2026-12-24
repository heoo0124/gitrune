# rune-v3 · 参考项目解剖（T-006）

> 只读解剖 `opencode/packages/desktop` 与 `rune` 框架源码，只回答「rune API 怎么调」，不含 opencode 业务（session/chat/plugin/服务器）。
> 出处写法：`OC/` = `opencode/packages/desktop/`（reference HEAD `b28cbddde4`）；`RUNE/` = `rune/`（本地 HEAD `524fd7a98`）。
> 版本说明：参考项目 pin 是 `0519b5b225613cdadf1c2b1938ebe2370e6fe075`，本地 rune HEAD 比它多 32 个提交。**行号以本地 HEAD 为准**；本文引用的每个签名都已用 `git show 0519b5b2…` 核对在 pin 上存在。pin→HEAD 有 diff 且影响行号的只有 `code_editor/mod.rs`（pin 少了 `mod multi_caret_tests`，方法行号整体 −2，下表已并列）；`shell/sidebar.rs`、`themes/opencode/src/lib.rs` 只有内部实现变化，引用行号未变。

## 一页速查

| 问题         | 一句话答案                                                                                                                                                | 出处                                                                                                                    |
| ------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| 最小 App     | `rune::run(AppSpec::new(title, size, init, view))`；要 builder 就 `App::new(spec)…run()`，其余字段 `..AppSpec::new(..)`                                   | `RUNE/examples/hello/src/main.rs:29-34`、`RUNE/crates/rune/src/tooling.rs:65-79,388-390`                                |
| 菜单怎么装   | 启动前 `App::menu_item(item)` 逐个追加（参考项目 `menubar::install` 用 `fold`）；运行后 `AppHandle::set_menu(items)` 整体替换                             | `OC/apps/desktop/src/shell/menus/menubar.rs:348-359,386`；`RUNE/crates/rune/src/native_menu/mod.rs:515-520,555-564`     |
| 顶层菜单分组 | 每个 item/separator 调 `.menu("File")` 等；不调 `.menu` 进 App 菜单（默认 `MenuLocation::App`）                                                           | `RUNE/crates/rune/src/native_menu/mod.rs:148-165,350-354`；`OC/apps/desktop/src/shell/menus/menubar.rs:134-155,285-342` |
| 快捷键       | `.key_equivalent(shortcut)` 参数是 `rune::Shortcut`，用 `"mod+s".parse()` 得到（`mod` 在 macOS 是 ⌘，别处是 Ctrl）                                        | `RUNE/crates/rune/src/native_menu/mod.rs:361,388`；`RUNE/crates/rune/src/shortcuts/parse.rs:32-39`                      |
| 主题         | `KitTheme::new(\|env\| Kit{..})` 或 `KitTheme::fixed(kit)`；view 里 `cx.with_kit(&theme, \|cx\| cx.kit())`，不包 scope 时 `cx.kit()` 只返回 neutral       | `RUNE/crates/rune-kit-core/src/tokens/theme.rs:147,166,188,286-306`                                                     |
| 布局         | `SplitView`/`SplitPane`/`Sidebar`/`TabStrip`/`Toolbar` 都是 rune-kit-core 导出；参考项目只用了 `TabStrip`/`WindowTitlebar`，三栏主体是自研 `row/col` 摆的 | `RUNE/crates/rune-kit-core/src/lib.rs:369-379`；`OC/apps/desktop/src/shell/view/mod.rs:565-598`                         |
| 设置页       | 参考项目是自研 flat rail（`role("tab")` 行）+ 右侧卡片行，不是 kit 的 Tree/List；右侧控件用了 `Switch`/`Select`/`TextInput`                               | `OC/features/settings/src/shell.rs:67-141,347-377`；`OC/features/settings/src/rows.rs:129-131`                          |
| 编辑器       | 参考项目**没有**用 `CodeEditor`，用自研 `opencode-code-view`；`CodeEditor` 是 rune-kit-core 的 `code-editor` feature（gitrune D-4 用它）                  | `OC/crates/opencode-code-view/src/lib.rs:1-32`；`RUNE/crates/rune-kit-core/src/code_editor/mod.rs:6-18`                 |
| 按键/命令    | 一条命令 = `Bind` 枚举 + 字符串 id + `rune::Keybind`；按键用 `Keybind::matches_tx` 命中后派发                                                             | `OC/crates/opencode-ui/src/keymap/mod.rs:44-46,162-175,409-430`；`OC/apps/desktop/src/shell/input/shortcuts.rs:197-241` |

---

## §1 最小可运行 App 骨架（T-009 要用）

**结论**

- `AppSpec` 必填四件：`title: &'static str`、`size: (f32, f32)`、`init: fn() -> S`、`view: fn(&S, &mut Cx<S>) -> El`；其余字段有默认值（`scenes: &[]`、`fonts: &[]`、`families: ("Inter", "ui-monospace")`、`setup/poll/on_key: None`、`min_size: None`），扩展时用 `..AppSpec::new(..)`。
- 只有「一个窗口 + 一个标签」最少就是 `examples/hello` 的 `main()`：一个 `AppSpec::new` 加 `rune::run`；`rune::run(spec)` 内部就是 `App::new(spec).run()`，需要 `.color_scheme`/`.menu_item`/`.on_ready` 等 builder 时才自己写 `App::new(spec)`。
- 参考项目 `spec(init)` 只覆写 `scenes/fonts/families/setup/poll/on_key`，`run_native()` 经 `rune_app(spec)` 加窗口/GPU/菜单选项，末尾 `app.run()`；`run_native()` 在 `run()` 之前就 `let handle = app.handle();`。

```rust
// RUNE/examples/hello/src/main.rs:29-34
fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("on", |s| s.on = true)],
        ..AppSpec::new("Hello", (320.0, 200.0), State::default, view)
    });
}
```

```rust
// RUNE/crates/rune/src/tooling.rs:65-79  AppSpec::new 的默认值（`/* .. */` 处原文是 `scenes: &[], fonts: &[]`）
pub fn new(title: &'static str, size: (f32, f32), init: fn() -> S, view: fn(&S, &mut Cx<S>) -> El) -> Self {
    AppSpec { title, size, min_size: None, init, view, /* .. */ families: ("Inter", "ui-monospace"), setup: None, poll: None, on_key: None }
}
```

```rust
// OC/apps/desktop/src/lib.rs:389-403  参考项目怎么填可选字段（init_features()/set_*_wrap 两行略）
pub(crate) fn spec(init: fn() -> App) -> AppSpec<App> {
    AppSpec {
        scenes: stories::scenes(),
        fonts: fonts(),
        families: (appearance::UI_FONTS[0].family, appearance::CODE_FONTS[0].family),
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(keys::on_key),
        ..AppSpec::new(launch::window_title(), (1280.0, 800.0), init, view::app)
    }
}
```

```rust
// OC/apps/desktop/src/lib.rs:421-424  拿到 App 后先套全局选项
pub(crate) fn rune_app(spec: AppSpec<App>) -> rune::App<App> {
    let app = rune::App::new(spec)
        .color_scheme(appearance::launch_color_scheme())
        .cpu_first(appearance::launch_cpu_first());
```

```rust
// OC/apps/desktop/src/lib.rs:707-716  真正启动：init_send → 窗口钩子 → 拿 handle
    let app = rune_app(AppSpec { families: appearance::launch_families(), ..spec(App::new) })
        .init_send(App::prewarm_initial, move |(w, boot)| {
            let mut s = App::new_in_prewarmed(w, boot);
            crate::shell::perf::install(&mut s, perf_init);
            s
        })
        .on_window(move |win| preview_win.on_window(win))
        .on_window_released(move |_| preview_rel.on_window_released());
    let handle = app.handle();
```

- `setup` 签名固定 `fn(&mut S, Waker)`（`RUNE/crates/rune/src/tooling.rs:45`）；参考项目的调用模式（`OC/apps/desktop/src/tick.rs:706-728`）：把 waker 包一层存回状态 `*s.waker = Some(waker.clone())`（:714），注册给异步源 `storage::on_ready(waker.clone())`（:715）/`windows::peer::set_waker(s, waker.clone())`（:717），末尾 `scheduler.run_setup(s, waker)`（:728）。`poll` 签名 `fn(&mut S, f64, &mut Tx) -> bool`（`tooling.rs:55`；参考实现 `tick.rs:610`），返回 true 表示状态变了；`on_key` 签名 `fn(&mut S, &KeyEvent, &mut Tx) -> bool`（`tooling.rs:59`；参考实现 `shell/input/keys.rs:6-14`）。

```rust
// OC/apps/desktop/src/tick.rs:706-716  setup 的调用模式（业务行已略去，只看 waker 怎么传）
pub(crate) fn setup(s: &mut App, waker: Waker) {
    let tf = ensure_tick_frame(s);  // tf 用于包一层 waker，略
    let waker: Waker = Arc::new(move || { /* bump seqs */ waker(); });
    *s.waker = Some(waker.clone());
    storage::on_ready(waker.clone());
    windows::peer::set_waker(s, waker.clone());
```

- `App::handle()` 签名见 `RUNE/crates/rune/src/app.rs:656-661`（`pub fn handle(&self) -> AppHandle<S>`，注释原文：requests made before `run` apply once it starts）；`App::new` 在 `app.rs:288`；`rune::run` 在 `tooling.rs:388-390`；`AppHandle::update`/`update_if` 在 `app/handle.rs:229,241`。

**坑/注意**

- `AppSpec` 实际有 11 个字段（任务单列 10 个之外还有 `min_size`，`tooling.rs:21-22`，`None` 默认最小窗口 420×400）；`setup` 是函数指针不能捕获环境，要捕获用 `AppSpec::with_init`/`App::new_with`/`App::init`（`tooling.rs:23-30,97-108`；`app/run.rs:154`）。
- `poll` 在每帧开头、输入路由之前调用；`setup` 里不要假定窗口已出第一帧，首帧后的工作放 `.on_ready`（`app/hooks.rs:706-721`）。
- `.init_send` 是参考项目的预热优化，不是必需；T-009 用 `rune::run` 或 `App::new(spec).run()` 即可。`.on_ime`/`.on_close`/`.on_rest` 都是可选钩子（`lib.rs:444-501,720-772`）；`run_native()` 的 `#[cfg(not(target_arch = "wasm32"))]`（`lib.rs:504-506`）对原生 gitrune 不需要。

---

## §2 原生菜单栏（T-003 要用）

**结论**

- `MenuItem` 两类构造：`new(title, fn(&mut S, &mut Tx))`（函数指针）与 `with_action(title, impl Fn(&mut S, &mut Tx) + Send + Sync + 'static)`（可捕获数据的闭包）；另有 `submenu(title, items)`、`separator()`、`about(title, action)`。默认落在 **App 菜单**（macOS 最左应用菜单），默认 enabled、unchecked、id 等于 title（`native_menu/mod.rs:148-165,247-254`）。
- 装菜单两条路：**启动前** `app.menu_item(item)` 返回新 `App`（追加，可链式/fold）；**运行后** `app_handle.set_menu(items)` 整体替换（`Result<(), MenuError>`，下一轮事件循环生效）。参考项目两条都用：`menubar::install(app)` 把 `items_in(None)` 逐个 `menu_item` 装进去并保存 `app.handle()`（`menubar.rs:348-359`）；之后的 `refresh_in` 对每个窗口 `handle.set_menu(batch)` 更新快捷键/标题/enabled（`menubar.rs:376-392`）。
- 顶层菜单靠 item 的 `.menu("File")` 分组：不调 `.menu` 的进 App 菜单；`.menu("File")` 等的由 Rune 建/复用同名顶层菜单；子菜单内部子项不能再 `.menu`。菜单标题走 `Label::Menu(name)`，可由 `rune::set_labels` 本地化（`native_menu/mod.rs:351-354`；`labels.rs:37-39`）。

| API（`MenuItem`）                      | 原文签名                                                                                                             | 出处 `RUNE/crates/rune/src/native_menu/mod.rs` |
| -------------------------------------- | -------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------- |
| `MenuItem::new`                        | `pub fn new(title: impl Into<String>, action: fn(&mut S, &mut Tx)) -> Self`                                          | `:263`                                         |
| `MenuItem::with_action`                | `pub fn with_action(title: impl Into<String>, action: impl Fn(&mut S, &mut Tx) + Send + Sync + 'static) -> Self`     | `:286-289`                                     |
| `MenuItem::submenu`                    | `pub fn submenu(title: impl Into<String>, items: impl IntoIterator<Item = MenuItem<S>>) -> Self`                     | `:316-319`                                     |
| `MenuItem::separator` / `about`        | `pub fn separator() -> Self` / `pub fn about(title: impl Into<String>, action: fn(&mut S, &mut Tx)) -> Self`         | `:347` / `:340`                                |
| `.id` / `.menu` / `.dock`              | `pub fn id(mut self, id: impl Into<String>) -> Self` / `menu(mut self, title: impl Into<String>)` / `dock(mut self)` | `:350` / `:354` / `:355`                       |
| `.after`                               | `pub fn after(mut self, anchor: impl Into<String>) -> Self`                                                          | `:360`                                         |
| `.key_equivalent`                      | `pub fn key_equivalent(mut self, shortcut: Shortcut) -> Self`                                                        | `:361`                                         |
| `.access_key` / `.menu_access_key`     | `pub fn access_key(mut self, key: char) -> Self` / `menu_access_key(mut self, key: char)`                            | `:368` / `:377`                                |
| `.keys_first`                          | `pub fn keys_first(mut self) -> Self`                                                                                | `:388`                                         |
| `.enabled` / `.checked` / `.alternate` | `pub fn enabled(mut self, enabled: bool) -> Self` / `checked(mut self, checked: bool)` / `alternate(mut self)`       | `:389` / `:390` / `:399`                       |
| `App::menu_item`                       | `pub fn menu_item(self, item: MenuItem<S>) -> Self`                                                                  | `:515`                                         |
| `AppHandle::set_menu`                  | `pub fn set_menu(&self, items: impl IntoIterator<Item = MenuItem<S>>) -> Result<(), MenuError>`                      | `:555`                                         |
| `AppHandle::take_menu_errors`          | `pub fn take_menu_errors(&self) -> Vec<MenuError>`                                                                   | `:592`                                         |

```rust
// OC/apps/desktop/src/shell/menus/menubar.rs:125-132  字符串 → Shortcut；回调签名
fn fixed(item: MenuItem<App>, keys: &str) -> MenuItem<App> {
    if let Ok(keys) = keys.parse() { item.key_equivalent(keys) } else { item }
}

fn act_item(menu: Option<&'static str>, id: &'static str, label: &'static str, act: Act) -> MenuItem<App> {
    let item = MenuItem::with_action(label, move |s: &mut App, tx: &mut Tx| run(s, act, tx)).id(id);
    if let Some(m) = menu { item.menu(m) } else { item }
}
```

```rust
// OC/apps/desktop/src/shell/menus/menubar.rs:285-296  File 菜单：.menu("File")、separator、.keys_first()
fn file() -> Vec<MenuItem<App>> {
    let m = Some("File");
    vec![
        keyed_as(act_item(m, "File/NewSession", t!("desktop.menu.newSession"), Act::NewSession), Bind::TabNew, "mod+n").keys_first(),
        fixed(act_item(m, "File/NewWindow", t!("desktop.menu.newWindow"), Act::NewWindow), "mod+shift+n"),
        MenuItem::separator().menu("File"),
        keyed(act_item(m, "File/CloseTab", t!("command.tab.close"), Act::CloseTab), Bind::TabClose).keys_first(),
        fixed(act_item(m, "File/CloseWindow", t!("desktop.menu.closeWindow"), Act::CloseWindow), "mod+shift+w"),
    ]
}
```

```rust
// OC/apps/desktop/src/shell/menus/menubar.rs:348-359  启动前装：fold(app, App::menu_item)，再存 handle
pub fn install(app: rune::App<App>) -> rune::App<App> {
    if !needs_native_menu() {
        return app;
    }
    let app = items_in(None).into_iter().fold(app, |a, i| a.menu_item(i));
    if can_refresh() {
        let handle = app.handle();
        let mut handles = HANDLES.lock().unwrap_or_else(|e| e.into_inner());
        handles.push(RegisteredHandle { handle, phase: HandlePhase::Starting });
    }
    app
}
```

```rust
// OC/apps/desktop/src/shell/menus/menubar.rs:386-391  运行后：handle.set_menu(batch) 整体替换
        let event = match entry.handle.set_menu(batch) {
            Ok(()) => HandleEvent::Applied,
            Err(MenuError::NotRunning) => HandleEvent::NotRunning, /* Unsupported/OtherError … */
            Err(_) => HandleEvent::OtherError,
        };
```

**快捷键字符串**：`key_equivalent` 只收 `rune::Shortcut`（不是 `&str`）；`Shortcut: FromStr`，所以写 `"mod+s".parse().unwrap()`，或像参考项目 `fixed` 那样 `if let Ok(keys) = keys.parse()`（`menubar.rs:103-105,125-127`）。解析规则原文：`cmd`/`command`/`logo`/`meta`/`win` 都等于 `super`，`option`/`opt` = `alt`，`mod` 是 primary（macOS 上 `super`，其它平台 `ctrl`），`plus` 表示键位 `equal`（`RUNE/crates/rune/src/shortcuts/parse.rs:10-17,32-39,46-56`）。参考项目用 `Bind::shortcut() -> Option<rune::Shortcut>` 把 `rune::Chord` 转成菜单快捷键（`OC/crates/opencode-ui/src/keymap/mod.rs:463-466`）。`.keys_first()` 让窗口自己的键处理先看到该快捷键（AppKit 默认先给菜单），没人消费才落到菜单项（`native_menu/mod.rs:381-388`）。

**回调签名**：`fn(&mut S, &mut Tx)`（`MenuItem::new`）或 `impl Fn(&mut S, &mut Tx) + Send + Sync + 'static`（`MenuItem::with_action`）；无返回值，状态修改直接写进 `s`，唤醒/退出等用 `tx`。

**参考项目顶层菜单清单**（`OC/apps/desktop/src/shell/menus/menubar.rs:134-155` `items_in` 依次拼装）：

- **App**（无 `.menu`，进 macOS 应用菜单）`app()`，`:161-187`：`App/InstallCli`、`App/Settings`、`App/ReloadWebview`、`App/Restart`、`App/ExportLogs`（外加插件项）；About/Hide/Quit 由 AppKit 提供（文件头注释 `:1-9`）。
- **File** `file()`，`:285-296`：`File/NewSession`、`File/NewWindow`、separator、`File/CloseTab`、`File/CloseWindow`、`File/CloseAll`。
- **Edit** `edit()`，`:299-301`：只加 `Edit/Delete`（`.after("paste:")`）；`OC/features/find/src/view.rs:300-310` 的 `menu_items()` 在 `Edit` 的 `after("selectAll:")` 后加 separator + `Edit/Find`、`Edit/FindNext`、`Edit/FindPrevious`；标准 Cut/Copy/Paste/Select All 由 Rune/AppKit 提供。
- **View** `view()`，`:305-320`：`View/ToggleSidebar`、`View/ToggleTerminal`、separator、`View/Reload`、`View/ToggleDeveloperTools`、separator、`View/ActualSize`、`View/ZoomIn`、`View/ZoomOut`、separator、`View/ToggleFullScreen`。
- **Go** `go()`，`:323-330`：separator、`Go/PreviousSession`、`Go/NextSession`；`OC/apps/desktop/src/shell/nav/history.rs:219-230` 在最前面加 `Go/Back`、`Go/Forward`。
- **Help** `help()`，`:332-342`：`Help/Documentation`、`Help/SupportForum`、`Help/ExportLogs`、separator、`Help/ShareFeedback`、`Help/ReportBug`。
- 参考项目菜单文字全走 `opencode_i18n::t!`（`menubar.rs:13,176-183,288-341`）；**gitrune 阶段一直接写字面量**（如 `"File"`、`"New Session"`），不抄这套 i18n。

**headless 也能按 id 派发**：这是 Rune 菜单 hub 的能力，不是 opencode 实现的。参考项目只是让 headless 模式也保留菜单：`headless()` 是 `rune::is_headless` 的别名（`OC/apps/desktop/src/app.rs:193`），`menubar::is_active()` = `cfg!(target_os = "macos") || crate::headless()`（`menubar.rs:81-83`），`can_refresh()`/`needs_native_menu()` 同样把 `crate::headless()` 算进去（`:89-100`），因此 headless 时菜单照装、照刷新。Rune 侧：脚本事件 `{"menu":"<id>"}` 解析成 `Kind::Menu`（`RUNE/crates/rune/src/tooling/script.rs:96-99`），经 `w.menus.fire(item)` 派发（`tooling/headless/run_pool.rs:340`）；`lookup` 先按 `meta.id` 精确匹配，再按 title 匹配，找不到/被 disable 返回 `UnknownItem`/`Disabled`（`native_menu/hub.rs:290-321`）。参考项目给每个菜单项写稳定 `.id("File/NewSession")` 就是为按 id 派发服务。Rune inspect socket 测试演示了同一机制：`{"menu":"save"}` 命中 `.id("save")` 的项（`tooling/inspect_socket/tests.rs:703-713`）。

**坑/注意**

- 忘记 `.menu("File")` 的项默认进 **App 菜单**（`native_menu/mod.rs:148-165`）；子菜单内部的子项不能再调 `.menu`/`.dock`/`.about`（`:296-300`）。
- 运行中要改 enabled/checked/标题/快捷键只能重建 item 列表并 `set_menu`（整体替换，`:545-564`）；`take_menu_errors()` 取延迟失败（不支持的平台，`:507-509,591-595`）。不支持平台（wasm、无 dbus 的 Linux）返回 `MenuError::Unsupported`（文件头 `:20-22`）。
- 参考项目把 macOS 上 `MenuError::NotRunning`/`Unsupported` 当作窗口已关/平台不支持直接忽略（`menubar.rs:386-392`）；Windows/Linux 实际表现未在本机验证。
- `key_equivalent` 与 `on_key` 是两条输入路径：没有 `.keys_first()` 时快捷键先被菜单拿走，不一定进 `on_key`（`:381-388`）。

---

## §3 主题与 tokens：怎么用自定义 Kit（T-004 / T-007 要用）

**结论**

- `KitTheme` 是「从 `KitEnv` 到 `Kit` 的惰性构造函数」：`KitTheme::new(|env: &KitEnv| -> Kit { ... })` 按窗口外观/文本缩放/系统强调色等环境生成并缓存（最近 4 个 env），`KitTheme::fixed(kit)` 永远返回同一个 `Kit`，`KitTheme::neutral()` 是 Rune 的无品牌中性主题（跟随 `env.dark` 与 `increased_contrast`）。
- 在 view 里读当前主题用 `KitCx` 扩展 trait（`rune_kit::KitCx`，已为所有 `Cx<S>` 实现）：`cx.with_kit(&theme, |cx| { let k = cx.kit(); ... })` 把某棵子树包在指定 `KitTheme` 下；**不在任何 `with_kit` 作用域内时 `cx.kit()` 返回 neutral**，不是你的自定义主题。把 `KitTheme` 存进 App 状态，子视图读 `cx.kit()`。
- 参考项目**完全没用** `KitTheme` / `cx.kit()` / `with_kit`（`OC/apps`、`OC/crates`、`OC/features` grep 0 命中）；它有一层自研 `opencode_ui::palette::Pal`，用 `rune_theme_opencode::kit(p.dark).clone()` 得到 `Kit` 再改几个 token（`OC/crates/opencode-ui/src/palette.rs:773-797`），手动把 `&Kit` 传给每个组件 `.build(&kit)`。这是因为它要支持多套动态主题；gitrune 前两阶段直接用 `KitTheme::new`/`KitTheme::fixed` + `cx.with_kit` + `cx.kit()` 即可，**不要照抄 opencode 的 `Pal` 机制**。
- `rune-theme-opencode` 源码在 `rune/themes/opencode`（`Cargo.toml:1-3`）：入口 `rune_theme_opencode::kit(dark: bool) -> &'static Kit`（`lib.rs:152-156`，按 `dark` 与当前 `rune::theme::blends_srgb()` 缓存四种组合）调用 `build(dark)`（`:173-319`）。`build` 先从 `theme(dark)`（`Theme::from_json(THEME, dark)`，`THEME` 是内嵌 `assets/theme.json`，`:53,67-72`）按 token 名取色，填 `Palette`（`:197-266`）、`Elevation`（`:267-279`）、`Type`（`:281-294`），最后构造 `Kit`（`:295-318`）。`FONTS`（`:56-60`）与 `FAMILIES = ("Inter", "IBM Plex Mono")`（`:63`）可直接喂 `AppSpec::fonts`/`families`（`RUNE/examples/kit-gallery/src/lib.rs:414-415` 就是这么用）。

| API                 | 原文签名                                                                           | 出处 `RUNE/crates/rune-kit-core/src/tokens/theme.rs` |
| ------------------- | ---------------------------------------------------------------------------------- | ---------------------------------------------------- |
| `KitTheme::new`     | `pub fn new(build: impl Fn(&KitEnv) -> Kit + 'static) -> Self`                     | `:147`                                               |
| `KitTheme::fixed`   | `pub fn fixed(kit: Kit) -> Self`                                                   | `:166`                                               |
| `KitTheme::neutral` | `pub fn neutral() -> Self`                                                         | `:188`                                               |
| `KitTheme::kit`     | `pub fn kit(&self, env: &KitEnv) -> Rc<Kit>`                                       | `:233`                                               |
| `KitCx::kit`        | `fn kit(&self) -> Rc<Kit>;`                                                        | `:289`                                               |
| `KitCx::with_kit`   | `fn with_kit<R>(&mut self, theme: &KitTheme, build: impl FnOnce(&mut Self) -> R);` | `:292`                                               |

`KitEnv` 字段（`theme.rs:22-39`）：`dark: bool`、`srgb_blend: bool`、`increased_contrast: bool`、`accent: Color`、`text_scale: f32`、`hour_cycle: HourCycle`、`touch_controls: bool`；`KitEnv::of(cx)` 从 `Cx` 读出完整环境（`:57-67`），测试/预览可 `KitEnv::new(true)`。

```rust
// RUNE/crates/rune-kit-core/src/tokens/theme.rs:286-293  KitCx 定义（原文）
pub trait KitCx {
    /// Returns the [`Kit`] of the innermost [`Self::with_kit`] around this build for the window's
    /// current [`KitEnv`], or a cached [`KitTheme::neutral`] kit outside any `with_kit` scope.
    fn kit(&self) -> Rc<Kit>;

    /// Runs `build` with `theme` as the innermost scoped theme.
    fn with_kit<R>(&mut self, theme: &KitTheme, build: impl FnOnce(&mut Self) -> R);
}
```

```rust
// RUNE/crates/rune-kit/tests/integration/kit_ext.rs:65,77-83  KitTheme + with_kit 的真实用法
// :65  let base_theme = KitTheme::new(|env| rune_theme_opencode::kit(env.dark).clone());
// :77-83  Runtime::new(…, |s: &State, cx: &mut Cx<State>| {
            cx.with_kit(&s.theme, |cx| {
                let kit = cx.kit();
                let tok = kit.ext::<ThirdPartyTokens>();
                let bg = tok.bg;
```

```rust
// RUNE/themes/opencode/src/lib.rs:152-156  入口函数（缓存的 &'static Kit，不是 KitTheme）
pub fn kit(dark: bool) -> &'static Kit {
    static KITS: [[OnceLock<Kit>; 2]; 2] = [const { [const { OnceLock::new() }; 2] }; 2];
    let srgb = rune::theme::blends_srgb();
    KITS[dark as usize][srgb as usize].get_or_init(|| rune::theme::with_blend(srgb, || build(dark)))
}
```

```rust
// RUNE/themes/opencode/src/lib.rs:197-202,241-244  Palette 的填法（从 theme.json 的 token 名取色）
    let palette = Palette {
        page: c("background-base"),
        bg_base: blend,
        bg_deep: v("background-bg-deep"),
        layer_01: v("background-bg-layer-01"),
        // ...
        success: state("success", c("icon-success-active")),
        danger: state("danger", v("state-fg-danger")),
```

- `Kit` 字段（`RUNE/crates/rune-kit-core/src/tokens/kit.rs:516-560`）：`dark`、`c: Palette`、`elevation`、`glyph`、`ty`、`radius`、`motion`、`blend_over`、`ring`、`invalid_text`、`segments_fit_labels`、`popover_escape`、`forced`、`metrics`、`roles`、`extensions`；`StateColors` 是 `{ bg, fg, border, icon }`（`kit.rs:11-17`）。
- `KitTheme::new` 的闭包会自动补 `hour_cycle`/`touch_controls`（`theme.rs:149-158`）；`Kit::neutral` 从 `rune::tok` 派生（`tokens/neutral.rs:17-19`）。不用 `KitCx` 时也可像 `examples/kit-gallery` 那样直接 `let k = rune_theme_opencode::kit(dark);` 或 `Kit::neutral(true)`，再把 `k`/`&k` 传给组件 `.build(k)`（`RUNE/examples/kit-gallery/src/stories/split_view.rs:9-10,84`；`OC/features/settings/src/rows.rs:129-131`）。

**`Kit::c`（`Palette`）常用字段（30 个，`tokens/kit.rs:25-111`）**

- 表面：`page`（组件后的页面底，:27）、`bg_base`（:28）、`bg_deep`（:29）、`layer_01`/`layer_02`/`layer_03`/`layer_04`（层级抬升表面，:30-33）、`bg_contrast`（:35）、`bg_accent`（强调底，:38）。
- 文字：`text_base`（正文，:48）、`text_muted`（次要，:49）、`text_faint`（更弱，:50）、`text_inverse`（反色，:51）、`text_contrast`（对比文字，:52）、`text_accent`（强调文字，:53）。
- 图标：`icon_base`（:55）、`icon_muted`（:56）、`icon_faint`（:57）。
- 边框/交互：`border_muted`（:62）、`border_base`（:63）、`border_strong`（:64）、`border_focus`（焦点环，:65）、`hover`（悬停覆盖，:67）、`pressed`（按下覆盖，:68）、`scrim`（弹层遮罩，:71）。
- 状态：`success`、`warning`、`danger`、`info`（各为 `StateColors { bg, fg, border, icon }`，:82-85）。
- 控件：`knob`（开关/单选滑块关闭态，:79）。

**坑/注意**

- `KitTheme::new` 每次新建分配新 `id`，即使颜色相同也会让 memo/虚拟行重建（`theme.rs:129-131`）；把 `KitTheme` 存在 App 状态里复用，不要每帧 `KitTheme::new`。切换主题最直接是**替换状态里的 `KitTheme`**（或 `KitTheme::fixed(new_kit)` 包装），组件树读到新 `cx.kit()` 后刷新。
- `KitTheme::new` 内部已包在 `rune::theme::with_blend(env.srgb_blend, …)` 里（`theme.rs:145-146,242`）；`rune_theme_opencode::kit(dark)` 自己按当前 `blends_srgb()` 缓存（`lib.rs:153-155`），应**在 view 内取**，不要启动时存成 `&'static Kit` 跨 `Tx::set_srgb_blend`（`lib.rs:148-151` 注释明确说明）。
- `rune::tok::theme(dark)` 是 Rune 核心的旧语义色（`Theme { bg, card, text, knob, … }`，`RUNE/crates/rune-core/src/tok.rs:209-227,229`），和 `Kit` 是两套类型；rune-kit 组件只吃 `Kit`/`&Kit`，不要拿 `tok::theme` 去 build 组件。
- 参考项目的主题切换不是换 `KitTheme`：见 §5 的 `Scheme` 枚举 + 主题 id 字符串 + thread-local active theme；其 `palette::kit(p)` 自己把 `Pal` 拷回 `Kit`（`OC/crates/opencode-ui/src/palette.rs:750-797`）。T-004 的 `KitTheme` 是 rune-kit 官方路线，不是从参考项目抄的。

---

## §4 主界面布局（T-008 要用）

**结论**

- `Sidebar`、`SidebarHeader`、`SidebarRow`、`SidebarSection`、`SplitView`、`SplitPane`、`SplitAxis`、`TabStrip`、`Toolbar`、`WindowTitlebar`、`PaneState`、`SidebarToggle` 全是 **rune-kit-core 自带**，从 `rune_kit::shell` 导出（`RUNE/crates/rune-kit-core/src/lib.rs:369-379`；`shell/mod.rs:22-45`），不是 opencode 自研。
- 参考项目 `apps/desktop/src/shell/view/` **没有用** `SplitView`/`SplitPane`/`rune_kit::Sidebar`/`rune_kit::Toolbar`（全量 grep 0 命中；`narrow.rs:22` 的 `Toolbar` 是它自研同名结构体）。它的三栏主体是自研布局：`shell/view/mod.rs:422` 的 `shell()` 用 `row()`/`col()`/`el().pin(...)` 手摆，侧栏是 `shell/view/sidebar.rs:112` 的 `sidebar(s, p)`，底部面板是 `opencode-feature-panels` 的 `bottom_dock`（`OC/features/panels/src/dock.rs:426`），右侧由 `side_region` 叠加（`features/panels/src/view/region.rs:104`）。它真正复用的 rune-kit 布局件只有 `TabStrip`（`shell/view/tab_strip.rs:11-14,542`、`sidebar/recent.rs:15,564`）、`TabItem`/`TabOrientation`/`TabItemStatus` 和 `WindowTitlebar`（`shell/view/titlebar.rs:7,87`）。
- T-008 直接用 kit 组合：`SplitView::new(main).sidebar(&s.sidebar, |s| &mut s.sidebar, sidebar).toolbar(toolbar).build(&kit)` 已含左 `Sidebar` + 右主区 + 顶部 `Toolbar`；「中间内容 + 底部面板」把 `SplitPane::vertical(ratio, main_content, bottom)` 作为 `SplitView` 的 `main` 即可（`SplitPane` 可任意嵌套，子节点都是 `El`）。`TabStrip` 可作主区顶部/侧栏的标签条，`TabDragState` 由 App 状态持有。

```rust
// RUNE/crates/rune-kit/tests/integration/shell_split_pane.rs:815-824  SplitPane 嵌套 + on_change
let inner = SplitPane::horizontal(s.inner, el().key("p2"), el().key("p3"))
    .key("inner-h")
    .min_sizes(40.0, 40.0)
    .on_change(|s: &mut Nested, r| s.inner = r)
    .build(&k);
SplitPane::horizontal(s.outer, el().key("p1"), inner)
    .key("outer-h")
    .min_sizes(80.0, 160.0)
    .on_change(|s: &mut Nested, r| s.outer = r)
    .build(&k)
```

`SplitPane::new(axis: SplitAxis, ratio: f32, first: El, second: El)`、`.horizontal(ratio, first, second)`、`.vertical(...)`（`split_pane.rs:211,241,243`）；嵌套 split 各给唯一 `.key(..)`（`:244-246`）；`.min_sizes`（`:254`）、`.overlay_below(..)`（`:288`）、`.on_change(|s, ratio| ..)`（`:375`）、`.on_double_press`（`:385`）、`.build(k)`（`split_pane/build.rs:16`）。`ratio` 是 0..=1 的 first 占比。

```rust
// RUNE/crates/rune-kit/tests/integration/shell.rs:95-103  SplitView + Sidebar + Toolbar 最小装配
SplitView::new(main)
    .sidebar(&s.sidebar, |s: &mut S| &mut s.sidebar, sidebar.build(&k))
    .toolbar(Toolbar::new().leading(el().key("lead").size(20.0, 20.0)).title("Title"))
    .titlebar_inset(cx.titlebar_inset())
    .build(&k)
```

`SplitView::new(main: El)`（`split.rs:203`）；`.sidebar(state: &PaneState, access, content: El)` / `.inspector(...)`（`:242,247`）；`.toolbar(Toolbar)`（`:253`）；`.titlebar_inset(cx.titlebar_inset())` 给红绿灯留位（`:258`）；`.flat_main(bool)`（`:318`）；`.titlebar(bool)` 默认生成 48pt titlebar 带（`:267-274`，`:377`）；`.build(&kit)`（`:466`）。`PaneState::new(width: f32)` 在 `shell/pane.rs:91`。

```rust
// RUNE/crates/rune-kit/tests/integration/shell.rs:78-84  Sidebar + SidebarSection
None => Sidebar::new().label("Sessions").section(
    SidebarSection::new("Today")
        .collapsed(s.collapsed)
        .on_toggle(|s: &mut S, _| s.collapsed = !s.collapsed)
        .rows((0..NAMES.len()).map(|i| row(s, i, &k))),
),
```

`Sidebar::new()`（`shell/sidebar.rs:53`）、`.label`（:76）、`.header(El)`/`.footer(El)`（:78,80）、`.section(SidebarSection)`（:95）、`.child(El)`（:104）、`.virtual_rows(count, key, build)`（:112）、`.body(El)`（:133，给自带滚动的 Tree/Table）、`.build(k)`（:146）。`SidebarSection::new(title)`、`.collapsed(bool)`、`.count(n)`、`.action(El)`、`.on_toggle`、`.rows(iter)`（:277-307）。

```rust
// RUNE/crates/rune-kit-core/src/shell/tab_strip/drag_out_scroll_tests.rs:92-106  TabStrip 最小用法
let strip = TabStrip::new("strip", TabOrientation::Horizontal)
    .tabs([t0, t1, t2, t3])
    .active(Some(&s.active))
    .select_on_drag_start(s.select_early)
    .viewport_width(Some(800.0))
    .drag_state(&s.drag, |s: &mut S| &mut s.drag)
    .on_select(|s: &mut S, id, _| {
        s.active = id.to_owned();
        s.selected.push(id.to_owned());
    })
    .on_close(|s: &mut S, id, _| s.closed.push(id.to_owned()))
    .build(&k);
```

`TabStrip::new(key, TabOrientation)`（`tab_strip.rs:480`）；`TabItem::new(id, title)`（`:129`）；`.tabs(..)`（`:490`）；`.active(Option<&str>)`（macro `:551`）；`.drag_state(&TabDragState, |s| &mut s.drag)`（`:539`）；`.on_select(|s, id, tx| ..)`（`:646`）。`Toolbar::new().leading(El).title(impl Into<String>).trailing(El).build(&kit)`（`toolbar.rs:58-117`），`toolbar_height(&kit)`（`:15`）。

**参考项目 `shell/view` 的三栏嵌套骨架**（原文节选，`OC/apps/desktop/src/shell/view/mod.rs`）

```rust
// :565-571  最外层是一个 row，先放侧栏（含 hover peek）
let root = row().key("window").role("window").w_full().h_full();
let mut root = root
    .children(sidebar::peek(s))
    .child(sidebar_region(s, p))
// :596-604  中间是 col(main-content)，里面是 panel + bottom_spacer；底部 dock 用 pin_to_main 叠在 main 上
    col().key("main-content").grow(1.0).min_w(0.0).h_full().paint_contained(main).child(panel).child(bottom_spacer)
})
.child(crate::panels::view::side_region(s, p, win_w, bottom_reserve, main, cx));
let live_main_w = open && sidebar_dragging && measured_w > 0.0;
if let Some(dock) = dock {
    let wrap = col().key("bottom-dock-wrap").motion(crate::panels::view::SIDE_SPRING).paint_contained(main).child(dock);
    root = root.child(pin_to_main(s, wrap, live_main_w, measured_w, w, None, 0.0));
}
```

参考项目的「底部面板」不是把 main 纵向切开，而是 `main-content` 里放 `bottom_spacer` 预留高度（`:590-596`），`bottom_dock` 用 `.pin(None, top, Some(0.0), Some(bottom))` 钉在 main 区域底部（`shell/view/regions.rs:15-43` 的 `pin_to_main`）。T-008 用 kit 的 `SplitPane::vertical` 更直接，不必照搬 pin 方案。

**坑/注意**

- `Sidebar` 里不要用 `.child(tree)` 塞 `Tree`/`Table`：`Sidebar::child` 会套 `sidebar-scroll` 导致嵌套滚动区塌陷，要改用 `Sidebar::body(tree)`（`sidebar.rs:37-39,101-103,121-135`；`tree.rs:12-14` 同样提醒）。`SidebarRow::selected(bool)` 与 `.on_select(|s, tx| ..)` 是选中态和点击回调（`sidebar.rs:441,457-460`），状态由 App 持有。
- `SidebarSection::new(title)` 默认用 title 当 key（`sidebar.rs:276-280`），同名 section 要 `.key("...")` 区分。
- `TabStrip` 必须提供 `TabDragState` 才有拖拽重排（`tab_strip.rs:450-451,539`）；不放 `TabStrip` 也能先用 `SplitView` 起三栏骨架。`SplitView` 默认顶部有 48pt titlebar 带并自带 sidebar toggle，不需要可 `.titlebar(false)` / `.hide_sidebar_toggle()`（`split.rs:263,267-274`）。
- 嵌套 `SplitPane` 每层必须唯一 `.key`，否则布局缓存串（`split_pane.rs:151-152,244-246`）。

---

## §5 设置窗口（T-007 要用）

**结论**

- 参考项目 `apps/desktop/src/dialogs/settings` **只是 host adapter**（第一行注释：`Desktop host adapter for opencode-feature-settings`，`dialogs/settings/mod.rs:1-3`）；真正的设置界面在 `features/settings/src`（18,977 行，不在任务书 §8 的 `dialogs` 3,008 行口径里）。
- 设置页是「左 rail + 右页面列」，但**不是 `Tree`/`List` 组件**：`features/settings/src/shell.rs:67-141` 的 `view()` 用 `col().key("settings-sidebar")` 手搭 rail；`groups()` 把页面分组（`:25-48`：client `[General, Appearance, Notifications, Shortcuts]`、server、plugins、last `[Experimental, About]`）；`nav()`（`:288-328`）在 rail 里放 Back、搜索框和 `role("tablist")` 页面列表；每个导航项 `nav_item()`（`:347-377`）是 `row()` `role("tab")`（icon + label，28pt 高），选中态由 `on = &s.settings_pages().page == page`（`:348`）决定并 `.fill(if on { p.layer3 } else { Color::TRANSPARENT })`（`:367`），点击 `on_press` → `press_nav_item`（`:330-336`）→ `pages::open_page`（`pages/mod.rs:227-237`，`tx.instant()` + 改 active page state）。窗宽 < 800 不显示 rail，改用 `narrow_bar()` + popup `Menu`（`:411-473`）。当前页存在 `SETTINGS_PAGES` slot 的 `pages::State`（`dialogs/settings/mod.rs:126`；`shell.rs:109,348` 读取）。
- 右侧是卡片式行布局：`features/settings/src/rows.rs` 的 `section(p, title, list)`（`:27-29`）、`list(p, key, rows)`（`:39-45`，`fill(p.layer1)` + 0.5pt `rule` 分隔）、`setting(...)`（`:48-50`）→ `setting_row`（`:90-102`）：左 title+description，右 `.child(row().key("control").justify_end().child(control))`。右侧控件在 `features/settings` 里实际用到的 rune-kit 只有 `Switch`（`rows.rs:9,129-131`；`pages/models.rs:711`）、`Select`（`pages/mod.rs:33,349`，只用 `.trigger(&kit(p))` 画触发器，弹层走自研 `opencode_ui::popup::Menu`，`pages/mod.rs:415-430`）、`TextInput`（`pages/mod.rs:33,576`；`pages/project.rs:230`；`pages/providers.rs:461`），以及 `ButtonVariant`/`ControlSize`/`Loader`。grep 未在 `features/settings` 找到 `Checkbox`/`Slider`/`List`/`Tree`/`NumberField`/`RadioGroup`/`SegmentedControl`。
- 所以 T-007 的「左树」在参考项目里是 **flat 分组 rail**。gitrune 要同样的分组用 kit 的 `Sidebar` + `SidebarSection` + `SidebarRow`（选中态 = `SidebarRow::selected(bool)` + `on_select` 改状态里的当前页）；真要层级树用 `Tree` + `TreeModel`（`TreeModel::select(&mut self, id)` 切选中，`selected()`/`reveal()` 可跟随，`tree.rs:210-230`）。右侧控件用 `Switch`/`Select`/`Checkbox`/`Slider`/`TextInput`（下）。

```rust
// RUNE/examples/kit-gallery/src/stories/split_view.rs:15-27  左栏：SidebarRow::selected + on_select + SidebarSection
let rows = files.into_iter().map(|name| {
    SidebarRow::new(name)
        .selected(picked == name)
        .on_select(move |s: &mut G, _| {
            s.pick.insert("split-file".into(), name.into());
        })
        .build(k)
        .key(name)
});
let sidebar = Sidebar::new()
    .label("Explorer")
    .section(SidebarSection::new("shell").rows(rows))
    .build(k);
```

`SidebarRow::new(label)`（`shell/sidebar.rs:378`）、`.selected(bool)`（:441）、`.on_select(|s, tx| ..)`（:457）、`.icon(..)`/`.badge(..)`/`.depth(u8)`（:348 文档示例、:443）。切页只需在 `on_select` 里改 `s.page = Page::X`，下一帧 `selected(s.page == Page::X)` 重新高亮。

```rust
// RUNE/crates/rune-kit-core/src/tree.rs:33-42  真要层级树：Tree::new(get, get_mut, label) + on_select + build(s, &kit)
Tree::new(|s: &App| &s.files, |s: &mut App| &mut s.files, FileNode::label)
    .row(|n, r| TreeItem::file(n, r))
    .on_select(|s: &mut App, id, _| s.diff.show(id))
    .on_menu(|s: &mut App, id, point, _| s.menu = Some((id.to_owned(), point)))
    .scroll_bar(true)
    .build(s, &kit)
    .h(480.0)
```

`Tree::new(get: for<'a> Fn(&'a S) -> &'a TreeModel<T>, get_mut: for<'a> Fn(&'a mut S) -> &'a mut TreeModel<T>, label: for<'a> Fn(&'a T) -> &'a str)`（`tree/view.rs:368-372`）；`TreeModel::select(&mut self, id: &str)`（`tree.rs:217`）、`selected(&self)`（:210）、`set_selected(id, bool)`（:220）、`reveal(id, tx)`（:230）；`FileTree::new().build(iter_of_(path, data))` 返回 `TreeModel<FileNode<D>>`（`tree/file_tree.rs:110`）。

```rust
// RUNE/examples/kit-gallery/src/stories/split_view.rs:50-55  Switch：bool 状态 + on_toggle
Switch::new(flat)
    .label("Flat main pane")
    .on_toggle(|s: &mut G| s.flip("split-card"))
    .build(k)
    .key("toggle-flat")
```

`Switch::new(checked: bool)`（`controls/switch.rs:23`）、`.web()`（:59 紧凑 Web 外观）、`.label(..)`（:38）、`.on_toggle(|s| ..)`（:91）/`.on_toggle_tx`（:95）、`.build(&kit)`（:100）。参考项目真实用法在 `OC/features/settings/src/rows.rs:129-131`（`Switch::new(on).web().build(&kit(p)).key(key.to_owned()).padding(4.0).labelled_by("title").described_by("about")`；`padding`/`labelled_by`/`described_by` 是 `El` 的方法，不是 `Switch` 的）。

```rust
// RUNE/crates/rune-kit-core/src/overlays/select.rs:170-177  Select：id/label 分开的选项 + on_choose
let options = [
    SelectOption::new("pool-a", "Fast").detail("Pool A"),
    SelectOption::new("pool-b", "Fast").detail("Pool B"),
];
let _trigger = Select::options("storage", &options)
    .current(Some("pool-b"))
    .on_choose(|s: &mut App, id, _| s.storage = id.to_owned())
    .build(&kit, &mut layer);
```

`Select::new(key, &[label, ..])`（`select.rs:147`）或 `Select::options(key, options)`（:179）；`.current(Option<&str>)`（:260 macro）、`.label(..)`（:281）、`.on_choose(|s, id, tx| ..)`（:360 macro）、`.build(&kit, &mut layer: Vec<El>) -> El`（:565，overlay 层由调用方提供）、只画触发器用 `.trigger(&kit)`（:427；参考项目 `pages/mod.rs:349` 这么用）或 `.build_trigger(&kit)`（:436）。简单枚举可直接 `Select::new("theme", &["System", "Light", "Dark"]).appearance(SelectAppearance::Field).fill()`（`:253-255`）。

- `Checkbox`：`Checkbox::new(bool).label("Checked").on_toggle(|s| ..).build(&k).key("...")`（`controls/checkbox.rs:38,58,133,142`；测试见 `controls/checkbox_tests.rs:40`）。`Slider`：`Slider::new("key", value).range(a..=b).step(s).on_change(|s, value, done| ..).build(&kit)`（`controls/slider.rs:207-216,229,292`）。这两个参考项目设置页没用到。

**主题切换在参考项目里怎么表达**

- `Scheme` 枚举（`System` / `Light` / `Dark`，`named_enum!` 定义，`features/settings/src/types.rs:24-31`；`Scheme::color_scheme()` 映射到 `rune::ColorScheme`，`:33-43`）。切外观走 `features/settings/src/lib.rs:737-741`：`tx.instant(); change_settings(host, |s| s.scheme = scheme); tx.set_color_scheme(scheme.color_scheme());`（`Tx::set_color_scheme` 在 `RUNE/crates/rune/src/el/tx/window.rs:160`；启动时是 `App::color_scheme`，`OC/apps/desktop/src/lib.rs:423`）。
- 主题 id 是 **`String`** 字段 `Settings.theme`（默认 `"oc-2"`，`features/settings/src/lib.rs:61-77`；`opencode_ui::themes::DEFAULT` 在 `OC/crates/opencode-ui/src/themes.rs:22`）。切换走 `App::set_theme(&mut self, id: &str, tx)`：`tx.instant(); let id = themes::all()[themes::index(id)].id.clone(); themes::set_active(&id); self.change_settings(|s| s.theme = id);`（`OC/apps/desktop/src/shell/appearance/mod.rs:432-437`）。`themes::active()`/`set_active()` 是 thread-local 索引（`OC/crates/opencode-ui/src/themes.rs:440-459`），`palette::pal(dark)` 按 `(theme, generation, dark, …)` 重算 `Pal`（`palette.rs:729-745`），`palette::kit(p)` 再把 `Pal` 拷进 `Kit`（`palette.rs:750-797`）。对 gitrune 不需要这层：状态里放 `enum ThemeMode { System, Light, Dark }`（或直接放 `KitTheme`），切换时改状态并替换 `KitTheme`/`KitTheme::fixed(new_kit)`，让 `cx.kit()` 返回新 token 即可。

**坑/注意**

- 任务书 §8 写 `apps/desktop/src/dialogs` 3,008 行——那 3,008 行只是 host adapter；真实设置 UI 在 `features/settings/src`（18,977 行）。找「左树/右侧控件」要去 `features/settings/src/shell.rs`、`rows.rs`、`pages/`。
- 参考项目 rail 是手写 `row`+`role("tab")`，不是 `rune_kit::List`/`Sidebar`；把它当 UI 范式参考，不要按名字去找 `Sidebar` 调用。
- `features/settings/src` 的 `Select` 只用来画触发器（`.trigger(&kit(p))`），弹层由 `opencode_ui::popup` 自绘；gitrune 用 rune-kit 的 `Select::build(&kit, &mut layer)` 要自己维护 overlay `Vec<El>` 并挂到视图根（`select.rs:565`；文档 `:556-559`）。
- `Switch::build`/`Select::build` 返回 `El` 后的 `.key(..)`/`.padding(..)`/`.labelled_by(..)` 是 `El` 的链式方法，不是控件的 builder；不要找 `Switch::padding`。

---

## §6 编辑器：参考项目**没有**用 `rune-kit-core::CodeEditor`

**核实结论**

- 全量 grep `CodeEditor|code_editor` 在 `OC/apps`、`OC/crates`、`OC/features` **0 命中**。参考项目用自研 workspace crate **`opencode-code-view`**（`OC/crates/opencode-code-view`，12,184 行；依赖在 `OC/apps/desktop/Cargo.toml:48`：`opencode-code-view = { path = "../../crates/opencode-code-view" }`；该 crate 依赖 `crates/opencode-code-view/Cargo.toml:9-17`：`rune`, `rune-kit`, `rune-theme-opencode`, `opencode-ui`, …）。
- 它的定位（`src/lib.rs:1-6`）：`Shared virtualized code & diff rendering primitives and data models…`，导出 `CodeViewer`（虚拟化只读文件视图）、`DiffViewer`（diff）、`CodeDocState`、`DiffDocState`、`FindBar` 等（`lib.rs:28-48`）；build 入口 `CodeViewer::build(self, s: &S, p: &Pal) -> El`（`src/file/view.rs:85`）、`DiffViewer::build(...)`（`src/diff/view.rs:77`）。它不走 `TextEdit` 编辑模型（`TextEdit` 只在查找框等输入处用，如 `file/state.rs:51,114`、`diff/find.rs:51`），行渲染用 `rune::El::virtual_rows`（`file/view.rs:156`）。
- 它依赖的 rune-kit 能力（源码级）：`rune_kit::syntax`（`SyntaxSession`、`SyntaxSessionPool`、`Syntax`、`SyntaxTheme`、`Highlight`、`LineStatus`、`Paint`、`SessionPhase`、`StepBudget`、`lang_for_path`、`LEXER_DIGEST`、`web_ready_generation`；`src/highlight/mod.rs:21-22`、`highlight/worker.rs:9-10,317`、`file/cache.rs:80`、`look.rs:9`；128 行分块增量高亮 `lib.rs:4-6`）；`rune_kit::diff`（`DiffState`、`DiffView`、`DiffMode`、`FileDiff`、`Hunk`、`Side`、`PreparedDiff`、`DiffRowKind`、`LineRef`、`Mark` 等；`src/diff/state.rs:1,10-11`、`diff/view.rs:1`、`diff/find.rs:1,6`、`diff/highlight.rs:10`）；`rune_kit::ScrollBar`/`ScrollBarStyle`（`src/file/view.rs:9,297`、`src/scroll.rs:141-142`）；`rune_kit::line_selection::{Lines, Column, LineEvent, LineSelection}`（`src/file/state.rs:9`、`file/state/content.rs:3`）。其余是 Rune 的 `El`/`text`/`rich`/`ScrollSpec`/`virtual_rows` 与 `opencode_ui::Pal`/`CodeLook`，不是 `CodeEditor`。
- **gitrune 按任务书 D-4 使用 `rune-kit-core::CodeEditor`**（H7），这条来自 `rune-kit-core`，不是从参考项目抄的；`CodeEditor` 在 `code-editor` feature 后（`RUNE/crates/rune-kit-core/src/lib.rs:75-80`；`rune-kit-core/Cargo.toml` 的 `default = ["syntax"]` 不含它）。gitrune `apps/desktop/Cargo.toml` 已显式开 `rune-kit = { …, features = ["syntax", "code-editor"] }`（同一 pin）。

**`CodeEditor` 最小真实用法**（`RUNE/crates/rune-kit-core/src/code_editor/mod.rs:6-18` 文件顶部 doctest 原文；`# ` 是 rustdoc 隐藏行标记）：

```rust
// 可见调用（同文件 :13-16）
CodeEditor::new(&s.code)
    .language("rust")
    .on_edit(|s: &mut App| &mut s.code)
    .build(&k)
// 前置（同文件 :7-11 隐藏行）：use rune::TextEdit; struct App { code: TextEdit; }; let k = Kit::neutral(true);
```

`CodeEditor::new(edit: &TextEdit) -> CodeEditor`（`mod.rs:150`，内部 `InputSpec::acquire_snapshot(edit)`）；`.build(mut self, k: &Kit) -> El`（`view.rs:86`）。默认：行号开、当前行高亮开、括号匹配高亮开、不换行（横向滚动）、4 空格缩进、`read_only = false`（`mod.rs:91-101`；`surface.rs:91`）。

| builder                  | 原文签名                                                                                                    | 出处 `RUNE/crates/rune-kit-core/src/code_editor/`（HEAD / pin） |
| ------------------------ | ----------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| `.language`              | `pub fn language(mut self, lang: impl Into<String>) -> Self`                                                | `surface.rs:272`（另有 `language_opt` :279）                    |
| `.line_numbers`          | `pub fn line_numbers(mut self, on: bool) -> Self`                                                           | `surface.rs:333`                                                |
| `.first_line`            | `pub fn first_line(mut self, line: usize) -> Self`                                                          | `surface.rs:340`                                                |
| `.wrap`                  | `pub fn wrap(mut self, on: bool) -> Self`                                                                   | `surface.rs:361`（默认 false；另有 `wrap_anywhere` :372）       |
| `.read_only`             | `pub fn read_only(mut self, read_only: bool) -> Self`                                                       | `mod.rs:321` / pin `:319`                                       |
| `.on_edit`               | `pub fn on_edit<S: 'static>(mut self, f: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> Self` | `mod.rs:347` / pin `:345`                                       |
| `.on_change`             | `pub fn on_change<S: 'static>(mut self, f: impl Fn(&mut S, &mut Tx) + 'static) -> Self`                     | `mod.rs:378` / pin `:376`                                       |
| `.highlight_active_line` | `pub fn highlight_active_line(mut self, on: bool) -> Self`                                                  | `mod.rs:209` / pin `:207`                                       |
| `.height` / `.plain`     | `pub fn height(mut self, h: f32) -> Self` / `pub fn plain(mut self) -> Self`                                | `surface.rs:426` / `surface.rs:439`                             |

**坑/注意**

- `CodeEditor` 不拥有文本：`new(&TextEdit)` 取快照，`.on_edit(|s| &mut s.code)` 把输入写回 App 状态里的 `TextEdit`（`mod.rs:150-152,347-350`）。保存文件读 `s.code.text`，`on_change` 可标记 dirty（`mod.rs:378`）。`.on_key` 签名 `Fn(&mut S, &KeyEvent, &mut Tx) -> bool`（`mod.rs:372` / pin `:370`）。
- 不开 `code-editor` feature 时 `CodeEditor` 不在 lib.rs 导出里（`lib.rs:75-80`）；gitrune 已在 `apps/desktop/Cargo.toml` 开了它，改依赖时不要删。
- 行号/高亮默认值已开，不需要重复 `.line_numbers(true)`；`wrap` 默认 false 靠横向滚动（`mod.rs:99`）。
- `opencode-code-view` 是**只读虚拟化查看器 + diff**，没有编辑模型；gitrune 需要可编辑编辑器，不能拿它替代 `CodeEditor`，除非 T-002 失败才按 D-4 备选 vendor 它。

---

## §7 键盘 / 命令 模式（M1/M2 简要）

**结论**

- 参考项目命令表在 `OC/crates/opencode-ui/src/keymap/mod.rs`：`Bind` 枚举列出所有命令（`:44-46` 起，含 `Palette`/`Settings`/`TabClose`/`Sidebar` 等）；每行是 `Binding { bind: Bind, id: &'static str, title_key, section, keybind: rune::Keybind, listed, scoped }`（`:162-175`）；静态表 `TABLE: LazyLock<Vec<Binding>>`（`:177`）由 `table()`（`:179` 起）用 `row(Bind, "command id", title_key, Section, Keybind::new("mod+k, mod+shift+p"))` 一行式生成。**命令身份 = 字符串 id + `Bind` 枚举**；`Bind::keybind()` 取当前（可被设置覆盖的）keybind（`:409`），`Bind::matches_tx(ev, tx)` 判断按键命中（`:428-430`），`Bind::shortcut()` 把首和弦转成 `rune::Shortcut` 给菜单（`:464-466`）。
- `OC/apps/desktop/src/shell/input/keymap.rs:3` 直接 `pub use opencode_ui::keymap::*;` 并给 `App` 实现 `KeymapHost`（`:5-16`）。按键派发在 `shell/input/shortcuts.rs`：静态 `TABLE: &[Entry]` 把 `bind`、`phase`、`Target::Command`/`Target::Direct(fn)` 配起来（`:38-71`）；`run`（`:236-241`）找第一条 `phase == AfterPlugins && bind.matches_tx(ev, tx)` 的项并 `dispatch`；`Target::Command => crate::commands::run_bind(s, entry.bind, tx)`（`:197-201`）。顶层钩子是 `AppSpec::on_key = Some(keys::on_key)`（`OC/apps/desktop/src/lib.rs:400`），`keys::on_key` 在 `shell/input/keys.rs:6-14,16-33`。菜单复用同一套：`menubar::keyed(item, bind)` 把 `bind.shortcut()` 装进 `key_equivalent`（`menubar.rs:103-105`）。
- 最小示例（`rune::Keybind` 自身，`RUNE/crates/rune/src/input/chord.rs:321-332`）：`let save = Keybind::new("mod+s");`；多和弦 `"mod+t, mod+n"`；按平台另绑 `.on(KeyPlatform::Windows, "alt+home")`（`:312-314,336-342`）；在 `on_key` 里 `if save.matches_tx(ev, tx) { …; true } else { false }`（`:360-363`；`matches_tx` 按布局，`matches` 不按）。参考项目的一行真实定义（`OC/crates/opencode-ui/src/keymap/mod.rs:194-195`，`on = |kb: &str| Keybind::new(kb)` 在 `:183`，`row(..)` 生成 `Binding`）：

```rust
// OC/crates/opencode-ui/src/keymap/mod.rs:194-195
row(Settings, "settings.open", key!("command.settings.open"), General, on("mod+comma")),
row(SettingsWindow, "settings.openWindow", key!("command.settings.openWindow"), General, on("mod+shift+comma")),
```

**坑/注意**

- `Keybind::new("...")` 遇到非法字面量直接 panic（`chord.rs:322-324`）；用户设置文件读出的字符串用 `str::parse::<Keybind>()`。`""` 和 `"none"` 表示不绑定（`:312-314`）。`mod` = macOS 的 ⌘ / 其他平台 Ctrl（`keymap/mod.rs:5`；`chord.rs:312-314`）。
- 参考项目还叠了 `sequence.rs` 多击和弦、覆盖层、插件命令、Settings › Shortcuts 的 `overrides` 与 `Phase`/`Browser` 让位规则；M1 不需要：一个静态 `[(Keybind, fn(&mut S, &mut Tx))]` 表 + `on_key` 里循环 `matches_tx` 就够，M2 再扩成 `Bind` + 字符串 id + 菜单共用。本文所有结论均为源码静态核对；本任务禁止跑 cargo，未做运行时/探针验证。
