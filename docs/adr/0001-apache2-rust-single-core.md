# ADR 0001：Apache-2.0 Rust 单核工作区

- 状态：Accepted
- 日期：2026-12-14
- 决策人：主人（经 bot:ori 落地）

## 背景

`ori` 要同时满足「主包 < 30 MB / 冷启动 < 150 ms / 空载内存 < 50 MB / 100% 向后兼容传统网页与全格式文件 / 100% 商业友好许可」。
前置调研已实测：`lightpanda-io/browser` 为 **AGPL-3.0**（强传染）、CEF/Chromium 包体 300–500 MB，两者都触碰生死底座。

## 决策

1. 仓库根许可证为 **Apache-2.0**，`deny.toml` 采用 `cargo-deny` v2 门禁：
   - `[graph] all-features = true`
   - `[licenses] version = 2`，`confidence-threshold = 0.8`
   - allow 白名单仅宽松协议：`Apache-2.0`、`Apache-2.0 WITH LLVM-exception`、`MIT`、`BSD-2-Clause`、`BSD-3-Clause`、`ISC`、`Unicode-3.0`、`Zlib`、`CDLA-Permissive-2.0`、`BSL-1.0`、`0BSD`
   - **所有** `GPL`/`AGPL`/`LGPL`/`SSPL`/`MPL-2.0` 与空表达式一律拒绝
   - `[bans] wildcards = "deny"`、`[sources] unknown-registry = "deny"`、`unknown-git = "deny"`
2. **零依赖双保险**：除 `cargo deny check licenses` 外，`scripts/check-licenses.py` 解析
   `cargo metadata --format-version 1` 独立核验整棵传递依赖树，并强制 `--selftest` 负控变异
   （`GPL-3.0`、`MIT AND GPL-3.0-only`、`MPL-2.0` 等组合表达式必须非 0 退出），
   防止脚本恒绿。
3. 工作区为纯 Rust 单核（无 C/C++ 运行时），Release profile：
   `opt-level = "z"`、`lto = true`、`codegen-units = 1`、`strip = true`、`panic = "abort"`，
   依赖统一 `default-features = false` 按需开 feature。
4. `[workspace.lints.rust] unsafe_code = "forbid"`。

## 理由

沿用 `bot:flx` 已在 CI 中跑通的实测口径（`zhpigh/flx` main `58edfae`），并在其基础上
移除 flx 特有的 `MPL-2.0` 拒绝项冲突——`ori` 依赖的 `brave/adblock-rust` 为 **MPL-2.0**，
文件级弱 copyleft，未改源码可与 Apache-2.0 闭源产品兼容，因此 **允许 MPL-2.0**，
但禁止 `GPL`/`AGPL`/`LGPL`/`SSPL`。

> 注：`flx` 的白名单拒绝 `MPL-2.0` 是因为它不依赖任何 MPL 依赖；`ori` 依赖 adblock-rust（MPL-2.0），
> 故本项目显式允许 MPL-2.0，并在 `scripts/check-licenses.py` 中按同样口径同步。

## 影响

- `brave/adblock-rust`（MPL-2.0）可用于内核级净化，符合「网络层毫秒级去广告」需求。
- 任何新依赖若引入 copyleft 传递依赖，`cargo deny` 与 `check-licenses.py` 双门禁立即失败。
- 门禁必须进入 `just check` 与 CI，缺一不可。

## 备选方案

- **MIT 全仓**：不采用，Apache-2.0 提供显式专利授权，对企业分发更稳。
- **仅靠 `cargo-deny`**：不采用——本机/离线环境可能未安装该工具，需零依赖脚本兜底。
