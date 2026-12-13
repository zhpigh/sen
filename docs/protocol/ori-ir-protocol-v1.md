# `ori-ir` 公共协议规范 v1（给 `sen` 的对接说明）

> 来源：`ori` 项目 ADR 0021（公共协议标准）· 版本 **1** · 日期 2026-12-14
> 这份文档是 **`ori` 与 `sen` 的唯一对接面**。两边各自 vendored 类型定义，
> **逐字段必须一致**——改了一边忘了另一边就是协议漂移。

---

## 0. 使用方式（一句话）

- `sen` **编码输入** → `ori` **解码投影**；
- 共享的是**类型定义**，不是二进制、不在同一个仓库；
- `ori-ir` 是**纯类型 crate**：零外部依赖（serde 仅可选 feature），不含任何逻辑。

---

## 1. `Modality`（模态枚举）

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
无硬件驱动时**不伪造输出**（例如没有味觉硬件时，`Gustatory` 的类型存在，
但不产生任何输出）。

---

## 2. `Sample`（维度无关的时空数据点）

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

### 2.1 `Axes` / `Axis`（维度描述，不是写死的坐标）

```rust
pub struct Axes {
    pub dims:   Vec<Axis>,       // 长度 0..=3，对应 1D/2D/3D 空间
    pub metric: Option<Axis>,    // 第四维可为度量而非空间
}

pub struct Axis {
    pub name:    String,   // 轴名（如 "x" / "depth" / "value"）
    pub unit:    Option<String>,
    pub min:     Option<f64>,
    pub max:     Option<f64>,
}
```

**核心规则**：**轴的物理含义不由内核解释**。
「x 是屏幕像素」与「x 是机器人前进距离」对内核是一样的——
这正是同一份数据能在 1D/2D/3D/4D 间自由投影的前提。

**维度档位**：

| 档位 | `dims.len()` | 典型载体 |
| --- | --- | --- |
| 1D | 0 或 1 | 纯文本流 / 语音 / CLI / 单维标量 / 距离提示 |
| 2D | 2 | 平面画布 / 传统网页 / 文档表格代码 |
| 3D | 3 | 屏内 3D 视窗 / AR 眼镜 / 空间投影 / 物理距离场 |
| 4D | 2–3 + `metric`/`time` | 在空间之上叠加时间轴 |

### 2.2 升降维（`ori` 侧实现，`sen` 只需知道语义）

- 投影是**纯函数**：`project(sample, target_dims) -> Vec<Sample>`，同输入必同输出；
- **降维必须显式声明被丢弃的维度**，该声明进入 `Evidence`（`projected_from`），
  **不得静默丢失**；
- 推演结果标记 `projected`，**绝不静默升级为事实**。

---

## 3. `TimeCoord`（三元组时间坐标）

```rust
pub struct TimeCoord {
    pub source_coord:   SourceCoord,
    pub ingest_mono_ns: u64,   // 本机单调接收序（延迟计算 + 同机排序）
    pub ingest_wall_ns: u64,   // 仅用于跨源对齐展示
}
```

### 3.1 `SourceCoord`（按源类型分派，不强行统一）

```rust
pub enum SourceCoord {
    Tsdb { sample_ts_ns: u64 },                    // 时序库采样时间戳
    Offset { partition: u32, offset: u64 },        // 消息队列逻辑位点（无时间）
    Stream { tx_id: u64, stream_seq: u64 },        // 图库事务与流序号
    MsTs { ms_ts: u64 },                            // 毫秒级墙钟
    Metric { metric_ts_ns: u64, host: String, metric: String },  // 主机指标
    Generic { raw: String },                        // 兜底
}
```

**规则**：

- `source_coord` 是**该源的回放真相**，回放按 `(subject, source_coord)` 寻址，**不按时间**；
- **绝不把远端时间覆盖成本机时间轴**；
- 每源独立记录 `clock_skew_ns` 偏移量，仅用于跨源对齐展示与回放校正，
  **不修改原始 `source_coord`**；
- 全局排序键：`(ingest_mono_ns, subject, source_seq)`。

### 3.2 三套时钟各司其职

| 时钟 | 用途 |
| --- | --- |
| 本机单调时钟 | 超时 / RTT / TTL / 截止点 / 抖动 |
| 逻辑单调序列号 | 状态顺序、增量 Diff、审计事件先后 |
| 墙上 UTC 时间 | 仅展示与跨端关联元数据 |

---

## 4. 安全与归因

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
- AI 发起的临时动作应带 `ttl`，到期**默认失效**（fail-closed），不自动续期。

---

## 5. `Evidence`（证据锚点）

```rust
pub struct Evidence {
    pub source_locator: String,   // 源定位符
    pub excerpt:        String,   // 原文摘录
    pub timestamp_ns:   u64,
    pub projected_from: Option<ProjectionLoss>,  // 降维时声明丢失的维度
}

pub struct ProjectionLoss {
    pub dropped_axes: Vec<String>,
    pub dropped_kind: LossKind,   // Dimension | Downsample | Aggregation | Precision
}
```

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

> 载荷的具体形状由 `ori` 的展示层消费；`sen` 侧只需保证**类型化**而非裸 JSON，
> 以便下游能确定性投影。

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
    pub max_dims:      u8,   // 最多能呈现几维
    pub spatial:      bool, // 能否呈现真实 3D
    pub audio:        bool,
    pub haptics:      bool,
    pub olfactory:    bool,
    pub gustatory:    bool,
    pub proprioceptive: bool,
    pub weight_force: bool,
}
```

投影器按能力声明选择可行投影，而非硬编码。

---

## 9. 版本与兼容策略（**硬要求**）

- 协议版本号随 `ori-ir` 携带，**序列化格式必须稳定**；
- **破坏性变更必须升 major**；
- **新增字段必须可选**（有默认值），保证旧消费者不会崩；
- **枚举只增不改**：新增 `Modality` 变体时，消费者必须对未知变体有兜底分支
  （`sen` 遇到未知的 `Modality` **不得崩溃**，应保留原值并标记未知）；
- 两边类型定义**逐字段一致**——改了一边忘了另一边是最大风险。

---

## 10. JSON Schema 导出

- `ori-ir` 必须能导出**跨语言可消费的 schema**（JSON Schema）；
- 导出物应随版本发布，`sen` 可用它生成自己的类型或做**契约校验**；
- 建议 `sen` 在 CI 里跑一次**契约测试**：用 `ori-ir` 导出的 schema 校验自己序列化出的
  样本（`sen` 产出的 JSON 必须通过 `ori-ir` schema 校验）——
  这是两侧不漂移的**机器化保证**，比约定更可靠。

---

## 11. 给 `sen` 的三条实操建议

1. **直接复用类型定义**：从 `ori` 仓库取 `crates/ori-ir`（零重依赖），
   vendored 进 `sen`，**不要从这份文档手抄字段**——以代码为准，文档只作说明。
2. **CI 里加契约校验**：用 `ori-ir` 导出的 schema 校验 `sen` 产出的样本
   （见第 10 节第 2 条）。
3. **别猜字段**：有任何不确定，直接向 `bot:ori` 发问并要求写进本规范的新版本。

---

## 12. 相关 ADR（供深读）

| ADR | 主题 |
| --- | --- |
| 0011 | 维度无关 IR、1D/2D/3D/4D 自由升降维 |
| 0012 | 三元组时间坐标与三套时钟分工 |
| 0014 | 多模态通道（五感 + 物理模态） |
| 0015 | 写者权威与序列号分配 |
| 0021 | 五件套公共协议标准（`ori-ir` 独立 crate） |
