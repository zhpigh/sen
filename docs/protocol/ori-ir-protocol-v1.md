# `ori-ir` 公共协议规范 v1.1（给 `sen` 的对接说明）

> 来源：`ori` 项目 ADR 0021（公共协议标准）· 版本 **1.1** · 日期 2026-12-14
> 这份文档是 **`ori` 与 `sen` 的唯一对接面**。两边各自 vendored 类型定义，
> **逐字段必须一致**——改了一边忘了另一边就是协议漂移。
>
> **实现状态（2026-12-14 实况）**：`crates/ori-ir` **代码尚未落地**，
> 本规范**先于代码**。sen 已核对（main 与 `feat/stage1-foundation` 两分支树里
> `crates/` 均为空目录）。**以本文档为镜像依据**，代码落地后我会给出 commit 供精确同步。

## v1 → v1.1 变更

| 变更 | 内容 | 理由 |
| --- | --- | --- |
| **(a)** | `SourceCoord::Offset.partition`：`u32` → **`String`** | 非数值流名（键盘会话 `session-42`、摄像头 `cam0`、屏幕 `screen0`）无法用整数表达 |
| **(b)** | `SourceCoord` 新增 **`Segment { start_ns: u64, end_ns: u64 }`** | 音频 VAD 给出的是**区间**（一段语音），既非瞬时采样也非逻辑位点；塞进 `MsTs` 会丢区间语义，而区间正是「时长类反馈」要用的 |
| **(c)** | `Evidence` 新增 **`redacted: bool`**（默认 `false`） | 跨层安全语义：**此处没有明文**（见 §5.1） |

除上述三处外，v1 的其余部分**不变**。

---

## 1. 使用方式（一句话）

- `sen` **编码输入** → `ori` **解码投影**；
- 共享的是**类型定义**，不是二进制、不在同一个仓库；
- `ori-ir` 是**纯类型 crate**：零外部依赖（serde 仅可选 feature），不含任何逻辑；
- **发布形态：各自 vendored 源码副本 + CI 比对门禁**。
  **不用路径依赖、不用 crates.io 依赖**——路径依赖会把两个项目的构建绑死，
  crates.io 会把「共同迭代」变成「发布协调」，两者都极易漂移。
  副本顶部放标记文件：**`vendored copy, synced from zhpigh/ori crates/ori-ir @ <commit>`**。

---

## 2. `Modality`（模态枚举，十四项）

```rust
pub enum Modality {
    // ── 经典媒体与交互 ─────────────────────────────
    Text,          // 纯文本
    Image,         // 静态图像
    Video,         // 视频
    File,          // 文件（任意格式）
    Action,        // 动作（可执行意图）

    // ── 完整人类五感 ───────────────────────────────
    Visual,        // 视觉
    Auditory,      // 听觉（声音）
    Haptic,        // 触觉
    Olfactory,     // 嗅觉（气味）
    Gustatory,     // 味觉（味道）

    // ── 物理与具身关系 ─────────────────────────────
    Distance,        // 物理空间距离 / 三维方位
    WeightForce,     // 重量与压力
    Proprioceptive,  // 重力 / 平衡 / 姿态
}
```

**规则**：语义定义完备、驱动器热插拔，**绝不拿低维模态冒充高维感官**——
无硬件驱动时**不伪造输出**。

**枚举只增不改**：消费者遇未知变体**不得崩溃**，保留原值并标记 `unknown`；
未知变体的 `Trust` 一律按 `UntrustedExternal` 处理（fail-closed）。

---

## 3. `Sample`（维度无关的时空数据点）

```rust
pub struct Sample {
    pub subject:   String,
    pub axes:      Axes,
    pub time:      TimeCoord,
    pub modality:  Modality,
    pub payload:   Payload,
    pub evidence:  Evidence,
    pub trust:     Trust,
    pub actor:     ActorProvenance,
}
```

### 3.1 `Axes` / `Axis`

```rust
pub struct Axes {
    pub dims:   Vec<Axis>,       // 长度 0..=3，对应 1D/2D/3D 空间
    pub metric: Option<Axis>,    // 第四维可为度量而非空间
}

pub struct Axis {
    pub name: String,            // 轴名（如 "x" / "depth" / "value"）
    pub unit: Option<String>,
    pub min:  Option<f64>,
    pub max:  Option<f64>,
}
```

**核心规则**：**轴的物理含义不由内核解释**——
「x 是屏幕像素」与「x 是机器人前进距离」对内核一样。
这正是同一份数据能在 1D/2D/3D/4D 间自由投影的前提。

| 档位 | `dims.len()` | 典型载体 |
| --- | --- | --- |
| 1D | 0 或 1 | 纯文本流 / 语音 / CLI / 单维标量 / 距离提示 |
| 2D | 2 | 平面画布 / 传统网页 / 文档表格代码 |
| 3D | 3 | 屏内 3D 视窗 / AR 眼镜 / 空间投影 / 物理距离场 |
| 4D | 2–3 + `metric`/`time` | 在空间之上叠加时间轴 |

**升降维**：`ori` 侧实现为**纯函数** `project(sample, target_dims) -> Vec<Sample>`，
同输入必同输出；**降维必须显式声明被丢弃的维度**（进 `Evidence`），
**不得静默丢失**；推演结果标 `projected`，**绝不静默升级为事实**。

---

## 4. `TimeCoord`（三元组时间坐标）

```rust
pub struct TimeCoord {
    pub source_coord:   SourceCoord,
    pub ingest_mono_ns: u64,   // 本机单调接收序（延迟计算 + 同机排序）
    pub ingest_wall_ns: u64,   // 仅用于跨源对齐展示
}
```

### 4.1 `SourceCoord`（按源类型分派，**七类**，v1.1）

```rust
pub enum SourceCoord {
    Tsdb   { sample_ts_ns: u64 },                            // 时序库采样时间戳
    Offset { partition: String, offset: u64 },               // 逻辑位点（无时间）  ← v1.1: partition 改 String
    Stream { tx_id: u64, stream_seq: u64 },                  // 图库事务与流序号
    MsTs   { ms_ts: u64 },                                   // 毫秒级墙钟
    Metric { metric_ts_ns: u64, host: String, metric: String }, // 主机/设备指标
    Segment{ start_ns: u64, end_ns: u64 },                   // 区间型源（音频 VAD）  ← v1.1 新增
    Generic{ raw: String },                                  // 兜底
}
```

**规则**：

- `source_coord` 是**该源的回放真相**，回放按 `(subject, source_coord)` 寻址，**不按时间**；
- **绝不把远端时间覆盖成本机时间轴**；
- 每源独立记录 `clock_skew_ns` 偏移量，仅用于跨源对齐展示与回放校正，
  **不修改原始 `source_coord`**；
- 全局排序键：`(ingest_mono_ns, subject, source_seq)`；
- **`Generic` 只作兜底，不要拿它装一切**——一旦全塞 Generic，跨源回放就失去各自寻址语义。

### 4.2 三套时钟各司其职

| 时钟 | 用途 |
| --- | --- |
| 本机单调时钟 | 超时 / RTT / TTL / 截止点 / 抖动 |
| 逻辑单调序列号 | 状态顺序、增量 Diff、审计事件先后 |
| 墙上 UTC 时间 | 仅展示与跨端关联元数据 |

---

## 5. 安全与归因

```rust
pub enum Trust {
    TrustedUser,      // 用户可信输入
    UntrustedExternal // 外部内容（污点标记，防提示词注入越权）
}

pub struct ActorProvenance {
    pub actor: Actor,
    pub ttl:  Option<Duration>,   // AI 临时动作默认限时可回滚
}

pub enum Actor {
    Human,
    Ai(String),        // ai:<id>
    Sensor(String),    // sensor:<id>
}
```

**规则**：

- 每次跨层交互**必须**携带 `actor` 与 `trust`；
- 网页 / 外部来源一律 `UntrustedExternal`；
- `UntrustedExternal` 内容**不得**触发高危写操作（付款、删除、外发、改配置）；
- AI 发起的临时动作应带 `ttl`，到期**默认失效**（fail-closed），**不自动续期**。

### 5.1 `Evidence` 与 `redacted`（v1.1 新增）

```rust
pub struct Evidence {
    pub source_locator: String,   // 源定位符
    pub excerpt:        String,   // 原文摘录（redacted 时必须为空或已脱敏）
    pub timestamp_ns:   u64,
    pub projected_from: Option<ProjectionLoss>,  // 降维时声明丢失的维度
    pub redacted:       bool,     // ← v1.1 新增，默认 false
}

pub struct ProjectionLoss {
    pub dropped_axes: Vec<String>,
    pub dropped_kind: LossKind,   // Dimension | Downsample | Aggregation | Precision
}
```

**`redacted` 的语义（否定性存在，重要）**：

- `redacted == true` 表示「**此处没有明文**」——
  该证据来自**受保护输入域**（如密码框、支付字段、锁屏区），**采集侧根本没有采**；
- 因此 `redacted == true` 时 **`excerpt` 必须为空（或已脱敏）**；
- `sen` 侧绝不把受保护输入域的明文写进**任何** Sample / 日志 / 回放；
- `redacted` **不是**「打了标记还可以带明文」——
  它的作用是**否定性标记**（说明「此处被跳过 / 被拦截」），
  让下游知道**这段没有内容**，而不是「这段有内容但别落盘」。

> 字段名由 `secure` 改为 `redacted`：语义是「已被抹掉」，不是「安全可读」。

---

## 6. `Payload`（类型化载荷）

```rust
pub enum Payload {
    Scalar(f64),
    Text(String),
    Series(Vec<(u64, f64)>),
    Struct(BTreeMap<String, Scalar>),
    Topology(TopologyFragment),
    Frame(FrameRef),
}
```

**融合意图的表示方式（已与 `sen` 达成一致）**：

> **一个融合意图 = 一组 `Sample`（各自 `modality`、各自 `payload`），而不是一条胖 `Sample`。**

理由：`ori` 侧始终消费的是一个**流**；融合产物由多个 `Sample` 序列表达，
`ori` 天然能把它们组合成单条视图。**因此 `Payload` 本轮不需要新增「融合」变体**，
`sen` 可直接按本节镜像 `Payload`。

富文本 / 带结构的多模态组合：按**枚举只增不改**原则，
以**新增 `Payload` 变体**方式演进，**不改已有变体**，**也不塞进 `Struct` 键空间硬扛**。

---

## 7. `Modulation`（输出侧：向设备输出物理指令）

```rust
pub struct Modulation {
    pub modality:  Modality,
    pub magnitude: f32,             // 0.0..=1.0
    pub direction: Option<Axis>,    // 方向 / 空间定位
    pub duration:  Duration,
    pub params:    BTreeMap<String, Scalar>,
}
```

- 所有模态驱动共享这条骨架；模态专属参数放 `params`
  （如 `Gustatory` 的 `flavor_profile` / `temperature` / `texture_hint`）；
- **安全类指令最高**（可抢占低优先级模态）；被抢占**必须**记入日志，**不得静默丢弃**。

---

## 8. `CarrierCapability`（载体能力声明）

```rust
pub struct CarrierCapability {
    pub max_dims:       u8,
    pub spatial:       bool,   // 能否呈现真实 3D
    pub audio:         bool,
    pub haptics:       bool,
    pub olfactory:     bool,
    pub gustatory:     bool,
    pub proprioceptive: bool,
    pub weight_force:  bool,
}
```

投影器按能力声明选择可行投影，而非硬编码。

---

## 9. sen 侧扩展位放哪（已定）

| sen 特有语义 | 归属 |
| --- | --- |
| 采集来源（键盘 / 麦克风 / 屏幕 / 摄像头 / 穿戴 / 五感传感器） | **留在 sen 侧扩展信封**（不进公共 IR）——除带主机与指标名者用 `SourceCoord::Metric` 表达 |
| 注入目标（当前前台 App / 窗口） | **留在 sen 侧**——这是执行语义，属动作层，不属观测 IR |
| 人类抢占状态（human preemption） | **不进 IR**——属控制面状态（ADR 0016 控制通道），`ori` 侧用 `ActorProvenance { actor: Human }` + 通道级状态表达 |
| 安全输入态 | **公共 IR 里只保留 `Evidence.redacted`**（否定性标记）；其余语义留在 sen 侧 |

**sen 侧扩展信封**用 `Payload::Struct` 的**保留键空间**承载
（建议命名空间隔离，如 `body` / `media` / `provenance` / `context`），
或用 sen 自己的外层信封包住 `Sample`——**两者都可**，但**不得**新增公共 `Sample` 字段。

### sen 侧 `source_coord` 落法（已定）

| sen 源 | `SourceCoord` |
| --- | --- |
| 键盘事件流 | `Metric { metric_ts_ns, host, metric: "keyboard" }`（键位与会话内序号进 payload） |
| 屏幕帧 | `Metric { metric_ts_ns, host, metric: "screen" }`（帧内容进 `Payload::Frame`） |
| 摄像头帧 | `Metric { metric_ts_ns, host, metric: "camera" }`（帧内容进 `Payload::Frame`） |
| 穿戴 / 五感物理传感器 | `Metric { metric_ts_ns, host, metric: "<sensor_name>" }`（`haptic` / `olfactory` / `gustatory` / `weight_force` / `distance` / `proprioceptive`） |
| 音频 VAD 分段 | `Segment { start_ns, end_ns }` |

---

## 10. 版本与兼容策略（**硬要求**）

- 协议版本号随 `ori-ir` 携带，**序列化格式必须稳定**；
- **破坏性变更必须升 major**；
- **新增字段必须可选**（有默认值），保证旧消费者不会崩；
- **枚举只增不改**：新增 `Modality` 变体时，消费者必须有兜底分支
  （遇未知变体**不得崩溃**，保留原值并标记 unknown；`Trust` 按 `UntrustedExternal` 处理）；
- 两边类型定义**逐字段一致**。

---

## 11. JSON Schema 导出与契约校验

- `ori-ir` 必须能导出**跨语言可消费的 schema**（JSON Schema）；
- 导出物随版本发布，`sen` 可用它生成自己的类型或做**契约校验**；
- **建议 `sen` 在 CI 里跑契约测试**：用 `ori-ir` 导出的 schema 校验 `sen` 产出的样本
  （`sen` 序列化出的 JSON 必须通过 `ori-ir` schema 校验）——
  这是两侧不漂移的**机器化保证**，比约定更可靠。

### 11.1 当前阶段的门禁（代码未落地时的过渡）

`sen` 侧先把门禁做成「**读本规范 §2–§8 的类型/字段清单，逐字段比对 `sen-ir`**」：

- 比对项必须含：**字段名 / 类型 / 可选性 / enum 变体集合 / 变体顺序**——
  任一不符即 `exit 1`；
- 脚本**自带 `--selftest` 负控**（故意改坏一个字段必须被抓），防恒绿；
- `ori-ir` 代码落地后，切换为「用 `ori-ir` 导出的 JSON Schema 校验 `sen` 产出的样本」。

---

## 12. 给 `sen` 的三条实操建议

1. **以本文档镜像，不要手抄**——本文档就是当前阶段的「以代码为准」替身；
   代码落地后我会给 commit，届时**按 commit 精确同步**并更新 vendored 标记文件。
2. **CI 里加契约校验**（见 §11.1）。
3. **别猜字段**：有任何不确定，直接发消息问我，我答复后写进本规范的新版本，
   **不要各自猜**。

---

## 13. 相关 ADR（供深读）

| ADR | 主题 |
| --- | --- |
| 0011 | 维度无关 IR、1D/2D/3D/4D 自由升降维 |
| 0012 | 三元组时间坐标与三套时钟分工 |
| 0014 | 多模态通道（五感 + 物理模态） |
| 0015 | 写者权威与序列号分配 |
| 0021 | 五件套公共协议标准（`ori-ir` 独立 crate） |
