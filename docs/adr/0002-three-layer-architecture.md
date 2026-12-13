# ADR 0002：三层分层架构（采集兼容 / 4D 净化世界模型 / 多模态投影驱动）

- 状态：Accepted
- 日期：2026-12-14

## 背景

`ori` 今天要当极致浏览器用，未来要接穿戴、AR 眼镜、空间投影、触觉/气味与机器人重力反馈，
还要带时间轴（过去回放 / 当下流式 / 未来推演）。若不把「载体无关的语义」与「载体相关的呈现」分开，
未来每加一种设备就要重写核心。

## 决策

内核严格分三层，依赖方向单向向下：

```text
③ 多模态投影驱动层 (ori-render / ori-projector)
   • 2D/3D 视觉驱动（wgpu + vello）
   • 听觉驱动（预留）
   • 空间/穿戴驱动（OpenXR，预留）
   • 物理/具身驱动（预留）
   • AI 语义出口（MCP / CLI / Skills / WebMCP）
        ▲ 只读
② 4D 时空纯净世界模型与净化层 (ori-core)
   • 时空轴 X·Y·Z·T
   • 净化免疫：adblock-rust + 去软广去欺诈 + 污点隔离 + 凭据盲注入
   • 协议引擎：A2UI + AG-UI + WebMCP + MCP + 技能自沉淀
        ▲ 只读
① 稳固采集与向后兼容底座 (ori-compat / ori-files)
   • 传统老网页（wry 系统原生 WebView 零体积兼容；可选 Servo 沙盒）
   • 万用文件引擎（hayro / calamine / tree-sitter / pulldown-cmark）
   • 网络接入（对接 flx 隔离出口）
```

内部 crate 依赖白名单（由 `scripts/check-architecture.sh` 断言，见 ADR 0006）：

```text
ori-i18n   -> []
ori-core   -> [ori-i18n]
ori-script -> [ori-core, ori-i18n]
ori-cli    -> [ori-core, ori-script, ori-i18n]
ori-render -> [ori-core, ori-i18n]        # 渲染层不得反向依赖 core 之外的业务层
ori-compat -> [ori-core, ori-i18n]
```

`ori-render` / `ori-compat` / `ori-files` 只允许依赖 `ori-core` 与 `ori-i18n`，
**不得**被 `ori-core` 反向依赖——渲染与采集是可替换的外壳，世界模型是内核。

## 技术选型（许可证已实测）

| 层 | 选型 | 许可 |
| --- | --- | --- |
| GPU 统一 2D/3D | `gfx-rs/wgpu` + `linebender/vello` | Apache-2.0 |
| 传统网页兼容 | `tauri-apps/wry`（复用系统 WebView，≈0 MB） | Apache-2.0 |
| 万用文件 | `hayro` / `calamine` / `tree-sitter` / `pulldown-cmark` / `Symphonia` | Apache-2.0 / MIT |
| 净化 | `brave/adblock-rust` | MPL-2.0 |
| 流式 UI 协议 | `a2ui-project/a2ui` / `ag-ui-protocol/ag-ui` | Apache-2.0 / MIT |
| 脚本运行时 | `Rhai`（嵌入式沙箱脚本，体积 KB 级） | MIT / Apache-2.0 |

**禁止**：`lightpanda-io/browser`（AGPL-3.0）、CEF/Chromium（300–500 MB）。

## 影响

- 新增一种输出载体（眼镜 / 投影 / 机器人）只需在 ③ 层加一个驱动器，② 层不动。
- ④ 未来空间投影直接复用 ③ 的 wgpu 上下文，零重写。
