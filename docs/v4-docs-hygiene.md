# @author: yangtaiwei
# GitRune V4 文档与上下文治理报告（docs hygiene）

- 日期：2026-12-24 · 分支 `rune-v4` · 治理前 HEAD `eb9578f`
- 依据：engineering-os 剧本 10（文档与上下文治理）推荐方案，用户已签核"全部归档 + 重写 AGENTS.md"
- 手法约束：**无 rm、无改写归档内容**，15 份原样 `mv` 并逐份 sha1 前后比对；`src/ crates/ scripts/ apps/ Cargo*` 零改动（`git status` 佐证）。

## 1. 盘点（治理前）

估算 token：中文 ≈3 字节/token、ASCII ≈4 字节/token，混合内容按 ~3.8 字节/token 粗估。注入面：**每请求** = 根 `AGENTS.md`（`CLAUDE.md` 为软链同一文件，部分 harness 双读则成本 ×2）；其余均为**按需读取**。被引用数 = 治理前全仓 grep（排除归档自身、`.git`、`target`、`node_modules`）。

| 文件 | 字节 | 估算 token | 注入面 | 被引用数 |
|---|---:|---:|---|---:|
| AGENTS.md | 5,057 | ~1.3k | **每请求** | 2 |
| CLAUDE.md | 软链→AGENTS.md | （同上） | 每请求（随 AGENTS） | 0 |
| DELIVERY.md | 10,667 | ~2.8k | 按需 | 0 |
| INSPECTION.md | 11,540 | ~3k | 按需 | 0 |
| DEVELOPMENT-HISTORY.md | 19,942 | ~5.2k | 按需 | 0 |
| docs/v3-components.md | 134,476 | ~35k | 按需 | 0 |
| docs/v3-m1-log.md | 81,672 | ~21k | 按需 | 0 |
| docs/v3-reference.md | 55,161 | ~14k | 按需 | 1 |
| docs/v3-m0-log.md | 57,129 | ~15k | 按需 | 0 |
| docs/v3-plan.md | 31,059 | ~8k | 按需 | 0 |
| docs/v3-mission.md | 12,532 | ~3.3k | 按需 | 2 |
| docs/v3-m1-design.md | 13,453 | ~3.5k | 按需 | 0 |
| docs/v3-m2-design.md | 18,301 | ~4.8k | 按需 | 0 |
| docs/v3-start-prompt.md | 5,395 | ~1.4k | 按需 | 0 |
| docs/v3-m4-design.md | 6,475 | ~1.7k | 按需 | 1 |
| docs/v3-m3-design.md | 9,091 | ~2.4k | 按需 | 0 |
| docs/v3-m4-delivery.md | 5,592 | ~1.5k | 按需 | 1 |
| **归档小计（15 份）** | **472,485** | **~124k** | 全部按需/零注入 | 5 处（活跃侧 4 处本次修复） |
| docs/v3-retrospective.md | 18,183 | ~4.8k | 按需（V4 起步依据） | 1 |
| docs/v4-gap.md | 10,768 | ~2.8k | 按需 | 6 |
| docs/v4-log.md | 9,621 | ~2.5k | 按需 | 5 |
| docs/v4-retrospective.md | 6,203 | ~1.6k | 按需 | 1 |
| docs/command-line.md | 1,536 | ~0.4k | 按需 | 0 |
| README.md / CONTRIBUTING.md / THIRD_PARTY_LICENSES.md / NOTICE / LICENSE | 4,648 / 1,817 / 26,822 / 992 / 11,358 | — | 人类入口，不注入 | 36 / 1 / — |

归因：每请求注入面只有 AGENTS.md 一份（~1.3k token），本身不算大；但 V3 过程文档合计 ~460KB 全部挂在 `docs/` 顶层"看似活跃"，Agent 按需检索时极易捞回陈旧上下文（Tauri 时代的组件表、里程碑日志），这才是稀释主因。

## 2. 分类与处置

| 对象 | 类别（剧本 10 五分类） | 处置 | 证据 |
|---|---|---|---|
| 15 份 V3/Tauri 过程文档（顶层 3 + docs/ 12） | 陈旧/复述实现（描述已被 rune 壳替代的 Tauri 结构与过程日志） | **原样归档**至 `docs/archive/v3/`（只读历史，可追溯） | §3 sha1 比对；引用数逐份列出 |
| AGENTS.md | 陈旧+矛盾（仍写 Tauri 2/React/CodeMirror/`src-tauri/` 布局，与 V4 rune 壳冲突） | **整体重写**为 1.4KB V4 定稿（用户签发全文） | §5 前后字节 |
| docs/v3-retrospective.md | 不可约判断（V4 起步依据） | 保留，仅修 4 处指向归档的**路径**（措辞不动） | §4 |
| docs/v4-gap.md / v4-log.md / v4-retrospective.md / command-line.md | 不可约判断 / 当前事实 | 保留不动 | 无归档引用命中 |
| README.md / CONTRIBUTING.md / LICENSE / NOTICE / THIRD_PARTY_LICENSES.md | 人类入口 | **只核对不消融**（README 仍描述旧 Tauri 壳 → 记入 §6 风险，未改） | 剧本 10 原则 5 |
| CLAUDE.md | 软链 | 不动，自动跟随新 AGENTS.md | `ls -l` 验证 `-> AGENTS.md` |

未机器化说明：本轮未新增守卫脚本——"归档完整性"与"断链"两类断言可由 git rename 检测 + 本报告内嵌的 `grep`/`shasum` 命令每轮复跑（成本低于维护专用脚本）；若下轮再做治理，可考虑落 `docs-archive-lint`。

## 3. 归档清单（sha1 搬前 = 搬后，逐份一致）

搬移方式：`mkdir -p docs/archive/v3` 后逐份 `mv`；sha1 在搬移前（原路径）与搬移后（新路径）各取一次。

| 文件 | sha1（前） | sha1（后） | 一致 |
|---|---|---|---|
| DELIVERY.md | cfc3f5398cc0864eda1e728f97ac74ffe2d4e2d2 | cfc3f5398cc0864eda1e728f97ac74ffe2d4e2d2 | ✅ |
| INSPECTION.md | 14029e7161e2047f9099ebf34f1b6f01c687cb1f | 14029e7161e2047f9099ebf34f1b6f01c687cb1f | ✅ |
| DEVELOPMENT-HISTORY.md | 7b5b9f3221f99311b12c18c56be9a012b5d412bb | 7b5b9f3221f99311b12c18c56be9a012b5d412bb | ✅ |
| docs/v3-plan.md → v3-plan.md | 63b2853d0ddd3059e62e5b50dc7dc164daaea50b | 63b2853d0ddd3059e62e5b50dc7dc164daaea50b | ✅ |
| docs/v3-reference.md → v3-reference.md | d2f45dd964a20917385e8dcb0933037164643301 | d2f45dd964a20917385e8dcb0933037164643301 | ✅ |
| docs/v3-m1-log.md → v3-m1-log.md | b8317315ac379c1c09492d3d4467c47552090c75 | b8317315ac379c1c09492d3d4467c47552090c75 | ✅ |
| docs/v3-m0-log.md → v3-m0-log.md | bc7cd97f87ec2786395f4ebb8caf55957575eee9 | bc7cd97f87ec2786395f4ebb8caf55957575eee9 | ✅ |
| docs/v3-components.md → v3-components.md | 3f1d3a3e8b41e13f69edca83c9c6de40fd01fe77 | 3f1d3a3e8b41e13f69edca83c9c6de40fd01fe77 | ✅ |
| docs/v3-mission.md → v3-mission.md | 29d0cf32d748bfc9264e36b845609998efa61d0c | 29d0cf32d748bfc9264e36b845609998efa61d0c | ✅ |
| docs/v3-start-prompt.md → v3-start-prompt.md | 6103b57fecf0f289f652be9ea95818e408045563 | 6103b57fecf0f289f652be9ea95818e408045563 | ✅ |
| docs/v3-m1-design.md → v3-m1-design.md | 9a04ff28752fde026990ebf5eafd4966494c5ae5 | 9a04ff28752fde026990ebf5eafd4966494c5ae5 | ✅ |
| docs/v3-m2-design.md → v3-m2-design.md | 0986440a064d45cb3a5037b1ee05178ec030b529 | 0986440a064d45cb3a5037b1ee05178ec030b529 | ✅ |
| docs/v3-m3-design.md → v3-m3-design.md | a7c3d12cf9a639a36af061989e272597887d0397 | a7c3d12cf9a639a36af061989e272597887d0397 | ✅ |
| docs/v3-m4-delivery.md → v3-m4-delivery.md | c1a5b53b27a259beb3e8001c1150cfd074c0f5ac | c1a5b53b27a259beb3e8001c1150cfd074c0f5ac | ✅ |
| docs/v3-m4-design.md → v3-m4-design.md | 2a19dcd0bc89711928a7ecf8f1dde5313f674f40 | 2a19dcd0bc89711928a7ecf8f1dde5313f674f40 | ✅ |

git 侧佐证：`git status --porcelain` 中 docs/ 12 份均为 `R`（rename，0 字节差异）；顶层 3 份为 `D`+`A` 对（sha1 相同，纯移动）。

## 4. 断链修复清单（4 处，全部在 docs/v3-retrospective.md，仅改路径不改措辞）

| 行 | 引用对象 | 前 | 后 |
|---|---|---|---|
| 21 | v3-m4-delivery.md | `docs/v3-m4-delivery.md` | `docs/archive/v3/v3-m4-delivery.md` |
| 26 | v3-m4-delivery.md（editor-title 快照） | `docs/v3-m4-delivery.md` | `docs/archive/v3/v3-m4-delivery.md` |
| 56 | v3-reference.md | `docs/v3-reference.md` | `docs/archive/v3/v3-reference.md` |
| 99 | v3-m4-design.md | `docs/v3-m4-design.md` | `docs/archive/v3/v3-m4-design.md` |

复核命令与结果（治理后）：
- `grep -rn 'v3-[a-z0-9-]*\.md\|DELIVERY\.md\|INSPECTION\.md\|DEVELOPMENT-HISTORY\.md' docs/*.md *.md | grep -v 'docs/archive/v3/'` → **0 命中**（活跃文档无残留旧路径引用）。
- 其余活跃文档（v4-* / command-line / README / CONTRIBUTING）grep 无已归档文件引用，无需修改。

## 5. 体量变化

| 指标 | 治理前 | 治理后 | 说明 |
|---|---:|---:|---|
| 每请求注入 token（AGENTS.md） | ~1.3k（5,057 B） | **~0.4k（1,886 B）** | −63% 字节；且内容从陈旧 Tauri 描述换为当前 V4 事实 |
| 顶层 md 文件数 | 7 份实文件 + CLAUDE 软链 | 4 份 + 软链 | DELIVERY/INSPECTION/DEVELOPMENT-HISTORY 移入归档 |
| 顶层 md 总字节（实体，不含软链重复计） | 80,493（含三份 V3 共 42,149、AGENTS 5,057、THIRD_PARTY 26,822） | 35,173 | −56% |
| docs/ 顶层 md 文件数 | 17 | 5（+本治理报告） | 3 份 v4 + v3-retrospective + command-line |
| docs/ 顶层 md 总字节 / 总行数（不含本报告） | 476,647 B / 3,540 行 | 46,355 B / 398 行 | −90% / −89% |
| 归档区（新增，按需只读） | — | 472,485 B / 15 份 | 原样保留，git rename 可追溯 |

如实说明：治理未删除任何字节（无 rm），472KB 转为只读归档；**注入面与"看似活跃"检索面**才是本次真正缩短的部分——按需区从 22 份缩到 5 份。

## 6. 剩余风险与待签核项

1. **README.md 仍描述旧 Tauri 壳**（Rust+Tauri 2、React/CodeMirror、`pnpm tauri dev`）：属人类入口，按剧本 10 只核对不消融，**未改动**。建议下一轮 V4 交付时对照当前实现修正描述（待用户签核）。
2. **归档内部相对链接未改**（如 v3-m4-delivery.md 引用 `docs/v3-m1-log.md`）：归档必须原样才可追溯，允许保持历史快照原貌；读取归档时按此上下文理解。
3. **源码内 2 处指向归档文档的历史注释未改**（铁律禁动源码）：`apps/desktop/scripts/t009-window.sh:4` 与 `apps/desktop/src/bin/t003_menu.rs:4` 引用 `docs/v3-mission.md §5.3/§7`。文件仍在（路径已变为 `docs/archive/v3/v3-mission.md`），语义可追溯；如未来源码轮次要动这两个文件，可顺带更新注释路径。
4. AGENTS.md 中"190 passed"为写入时快照，测试数随 V4 开发漂移，属可接受的轻度陈旧（复盘类事实以 docs/v4-log.md 为准）。
5. 消融评估（剧本 10 第五步）未跑：成本高且需用户单独同意；本轮以体量与陈旧性证据交付。
