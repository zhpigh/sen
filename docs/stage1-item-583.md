# Item 583：反馈投影层本地交付

**结论：本地门禁通过；不是 Stage 1 独立审计通过。** 此交付只在指定新工作区修改；无提交、发布、推送或合并。

- 代码起点与 HEAD 均为 `d45d7f65265232b5bbd7ccd6a12738c12644fd05`，初始工作区干净，祖先检查成功。27/27 个 WIP 文件延续（25 个 crate 内文件迁到 `sen-*`，另有根 manifest 与 toolchain），不代表逐字未改。
- 文档起点 `8564ab423df746768a0f683c81b55be5db1d807d`；23/23 篇 ADR 未改，v1.2 正文与历史对账表迁至 `docs/protocol/sen-ir-*`，新增前言区分原文与现行角色。`origin` 未改。
- 本地 `ori` 角色参考编码器不依赖 Rust 类型。3/3 合成样本（Offset 键盘、Segment 音频、Metric 屏幕）由 sen 解码后按 JSON 值往返；另测降维、未知模态降权、负 offset 拒绝、受保护输入仅作无内容标记。此处按测试函数计共 5/5，不是全协议字段覆盖。真实 `ori-ir` 样本与导出 Schema 均未取得：跨仓联验 0/1，未通过验收。
- `python3 -I scripts/ori_reference_samples.py --check` 逐字节比对固定样本。Cargo 1.89.0、离线锁定依赖；metadata（4 包）0.23 s、fmt --check 0.26 s、build 2.47 s、test 5.38 s。工作区测试 5 通过、0 失败；另有 1 处既有未使用函数警告 `is_loopback_host`。初检至这轮 test 完成用时 6 分钟（17:41:03 至 17:47:03 UTC），不含随后文档交付。
- 返工按失败构建计 4 次：IR/i18n 失效导出与类型、core 命名冲突与类型、脚本参数生命周期、首次常量提升位置错误。第五次构建成功。WIP 从未包含 budget、engine、log、sandbox 四个模块；只公开已有动作注册表，不将缺失能力算为实现。
- 复用分母：4/4 个既有 crate，27/27 个 WIP 文件均有落点。独立只读审计 0/1 轮（覆盖 0/4 crate），ADR 0010 要求整轮审计，实施者自测不抵扣分母。后续需审计绑定固定交付版本；协议 §9 全字段/顺序门禁与真实 Schema 对照未在本轮验收。
- **v1.3 待办**：[进出同构对称定律](design/input-output-symmetry.md) 的 `AssetRef`、`DataSourceRef` 名称已获 ori 同意，字段、读权限和三方互操作尚未验收。未改变 v1.2，未实现大对象读取。

## 固定快照复现与修复对照

从 `git archive d45d7f65265232b5bbd7ccd6a12738c12644fd05` 导出原树到本工作区独有的临时目录，未切换分支。实际命令 `cargo build --manifest-path "$PWD/target/stage1-baseline.r5exXp/Cargo.toml" --offline -p ori-ir` 退出 101：`crates/ori-ir/src/lib.rs:49:24`，`error[E0432]: unresolved import trust::ActorId`，`no ActorId in trust`。此为刻意复现基线，不计入前述四次实施返工。

修复后的工作树在 `crates/sen-ir/src/lib.rs:51` 仅重新导出已有的 `Actor`、`ActorProvenance`、`Trust`。`cargo build --locked --offline -p sen-ir` 退出 0（Cargo 0.20 s）；仍未提交，当前 HEAD 仍为同一 `d45d7f65265232b5bbd7ccd6a12738c12644fd05`。这不证明当前对端 `ori-ir` 已修好。

上文 0/1 按整个对端联验轮次计；按验证项分解为 0/3：真实 ori 编码 → sen 解码、真实对端往返、跨仓未知或受保护样本负控，三项均未验证。独立审计亦未执行。
