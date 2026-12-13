# sen

**面向人与 AI 的四维全模态感知反馈与投影系统（4D Human-AI Feedback & Projection Runtime）**

`ori` 是输入端：以 `ori-ir` 编码观测；`sen` 是本仓反馈投影端：用 `sen-ir` 解码，
按载体投影。两仓不使用跨仓路径依赖。下面是产品目标，不代表 Stage 1 已交付渲染器或执行器。

- **今天**：极小体积、极低内存、极速启动，在 2D 屏幕实时动态渲染最符合人类直觉的界面，支持内嵌 3D 与声音反馈；
- **未来**：无缝延伸至穿戴设备、AR 眼镜、空间投影仪的真三维立体反馈，触觉/气味反馈，
  放进机器人时的重力/物理距离反馈，以及时间轴（过去溯源回放、当下实时流动、未来推演预演）；
- **同时**向 AI 输出纯净结构化时空语义与可执行动作图谱。

## 稳固底座

Stage 1 工作区：`sen-ir`（公共类型）、`sen-core`（输入、时间轴和投影）、
`sen-i18n`（本地化）和 `sen-script`（目前只有动作注册表）。
协议以 [v1.2](docs/protocol/sen-ir-protocol-v1.md) 为准；[v1.1 对账表](docs/protocol/sen-ir-reconciliation-v1.md) 仅保留历史出处。
[23 篇 ADR](docs/adr/) 保留原决策文本；其中旧名 `ori` 表示今天的反馈投影端 `sen`，旧名 `sen` 表示今天的输入端 `ori`。

本地复跑：`python3 -I scripts/ori_reference_samples.py --check`，再运行 `cargo test --workspace --locked`。
三个样本来自本仓独立编写的输入端参考编码器，并非真实 `ori-ir` 输出；真实对端**未联验**，独立审计**未执行**。

1. **100% 向后兼容**：传统网页（HTML/CSS/JS、复杂登录态、表单、网银、音视频、WebGL、下载、书签/历史）
   与全格式文件（PDF、文档、表格、代码、图片、音视频）零门槛直接用。
2. **实时动态直觉渲染 + 去广告防危险**：AI 采集并净化数据，内核级剔除广告、追踪器、垃圾软文、
   钓鱼与隐藏提示词注入；每条关键结论带**一键原文证据溯源**。
3. **4D 时空与全模态**：底层流转 X·Y·Z·T 纯净感知流；按载体自适应升降维投影。
4. **极致性能与安全**：主包目标 < 30 MB、冷启动 < 150 ms、空载内存 < 50 MB；
   凭据盲注入（AI 永不触碰密码/Cookie 明文）、污点隔离防提示词注入越权。
5. **原生人与 AI 共管共用**：MCP（Client + Server）、WebMCP、CLI + Skills、后台并发隔离任务；
   人类永远握有最高抢占权与高危审批权。

## 万物展示底座

一切皆 `Observation`（ADR 0007）：关系型数据库、Redis、OSS、图数据库、时序、消息队列、
对象存储、日志，以及 Linux / Windows / macOS / 鸿蒙 等异构操作系统的实时画面，
共享同一条纳秒级统一时间轴，支持过去回放、当下流式、未来推演。

## AI 脚本引擎

AI 可写沙箱脚本操作浏览器，**一次编写、一次授权、连续跑完全部动作**（ADR 0003），
产出可重放的 ActionLog 与可沉淀的技能。

## 架构决策

- [ADR 0001 Apache-2.0 Rust 单核工作区](docs/adr/0001-apache2-rust-single-core.md)
- [ADR 0002 三层分层架构](docs/adr/0002-three-layer-architecture.md)
- [ADR 0003 AI 脚本引擎](docs/adr/0003-ai-script-engine.md)
- [ADR 0004 性能红线](docs/adr/0004-performance-gates.md)
- [ADR 0005 设计系统与 i18n 三层门禁](docs/adr/0005-design-system-and-i18n.md)
- [ADR 0006 RSI 工程门禁](docs/adr/0006-rsi-gates.md)
- [ADR 0007 万物展示底座](docs/adr/0007-universal-presentation-substrate.md)

## 许可

Apache-2.0。依赖许可证由 `cargo deny` + `scripts/check-licenses.py` 双门禁强制，
严格排除 GPL/AGPL/LGPL/SSPL 传染。
