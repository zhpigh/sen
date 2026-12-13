# `sen-ir` 公共协议规范 v1.2（反馈投影端）

**现行角色：`ori` / `ori-ir` 编码输入 → `sen` / `sen-ir` 解码投影。** 本地暂以独立参考编码器的 JSON 样本验证这条路径；真实对端编码格式未联验。

以下是 `8564ab423df746768a0f683c81b55be5db1d807d:docs/protocol/ori-ir-protocol-v1.md` 的原文，保留历史出处及字段约定。原文所有角色称呼均为交换前的名字，特别是 §1、§9 和 §10；不得把旧数据流方向当作今天的接口。

---

# `ori-ir` 公共协议规范 v1.2（定稿 · 给 `sen` 的同步指令）

> 来源：`ori` 项目 ADR 0021（公共协议标准）· 协议版本 **1.2** · 日期 2026-12-14
> 本文档是 **`ori` 与 `sen` 的唯一对接面**。两边各自 vendored 类型定义，**逐字段必须一致**。
>
> **v1.2 是 sen 的「唯一一次同步」的依据。** v1.2 之后，字段名与变体名**不再变动**——
> 后续只允许**新增**可选字段 / 新增枚举变体（枚举只增不改）。

---

## 0. v1.1 → v1.2 变更表（sen 请对照此表改一次）

| # | 变更 | v1.1 | **v1.2（定稿）** |
| --- | --- | --- | --- |
| **D1** | `SourceCoord` 变体名 | `Tsdb`/`Offset`/`Stream`/`MsTs`/`Metric`/`Segment`/`Generic`（**规范侧本就是中性名**） | **不变**（七类，最终定稿） |
| **D2** | `Offset.partition` | `String` | **不变** |
| **D3a** | `Evidence.source_locator` | `String` | **不变** |
| **D3b** | `Evidence` 投影声明字段名 | `projected_from: Option<ProjectionLoss>` | **不变** |
| **D3c** | `Evidence.redacted` | 规范已有 | **不变**（否定性语义，见 §5.1） |
| **D4** | `ProjectionLoss` 变体名 | 规范中性名 `Dimension`/`Downsample`/`Aggregation`/`Precision` | **规范侧用中性名**，实现侧可用更精确名，**由 §6.3 映射表绑定** |
| **D5** | `Payload` 变体 | `Scalar`/`Text`/`Series`/`Struct`/`Topology`/`Frame` | **规范侧定稿为八项**（见 §6.2），`Struct` ≡ 实现侧 `Structure` |
| **D6** | `Axis.unit` | 可选字符串 | **受控枚举 `AxisUnit`**（见 §3.2）+ 补 `min`/`max` |
| **D7** | 版本常量 | `PROTOCOL_VERSION` + `CRATE_VERSION` | **不变**（规范版本与 crate 版本分离） |
| **N1** | `SourceCoord` 七变体的**语义归属** | 未逐变体指定 | **本版新增逐变体语义表**（§4.2）——**这是 sen 的键盘论证带来的** |
| **E1–E7** | 实现侧增强 | 未进规范正文 | **本版写进正文**（sen 要求，见 §2.1/§3.2/§4.3/§5.2/§6.4） |

---

## 1. 使用方式

- `sen` **编码输入** → `ori` **解码投影**；
- 共享的是**类型定义**，不是二进制、不在同一个仓库；
- `ori-ir` 是**纯类型 crate**：零外部依赖（serde 仅可选 feature），不含任何逻辑；
- **发布形态：各自 vendored 源码副本 + CI 比对门禁**。
  不用路径依赖、不用 crates.io 依赖。副本标记文件格式：
  `synced from zhpigh/ori crates/ori-ir @ <commit>, protocol v1.2`。

---

## 2. `Modality`（十四项 —— 注意实现侧计数）

```rust
pub enum Modality {
    // ── 经典媒体与交互 ─────────────────────────────
    Text, Image, Video, File, Action,
    // ── 完整人类五感 ───────────────────────────────
    Visual, Auditory, Haptic, Olfactory, Gustatory,
    // ── 物理与具身关系 ─────────────────────────────
    Distance, WeightForce, Proprioceptive,
}
```

**共 13 个变体**（5 + 5 + 3）。协议侧与实现侧必须一致。

### 2.1 实现侧增强，已写进协议正文（sen 请镜像**行为**）

```rust
impl Modality {
    /// 全部变体，按声明顺序 —— 协议变体集合的比对基准
    pub const ALL: [Modality; 13];

    /// 是否属于人类五感（物理/具身模态**不**属于五感）
    pub fn is_sensory(&self) -> bool;

    /// 是否属于物理/具身关系
    pub fn is_physical(&self) -> bool;

    /// 是否属于经典媒体与交互
    pub fn is_media(&self) -> bool;

    /// 稳定机器可读 code（**绝不**是自然语言）
    pub fn code(&self) -> &'static str;
}
```

`code()` 取值（协议固定）：

```text
text, image, video, file, action,
visual, auditory, haptic, olfactory, gustatory,
distance, weight_force, proprioceptive
```

**规则**：语义定义完备、驱动器热插拔，**绝不拿低维模态冒充高维感官**——
无硬件驱动时**不伪造输出**。

**枚举只增不改**：消费者遇未知变体**不得崩溃**，保留原值并标记 `unknown`；
未知变体的 `Trust` 一律按 `UntrustedExternal` 处理（fail-closed）。

---

## 3. `Sample` 与轴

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
    pub unit: AxisUnit,          // 受控单位词表（§3.2）
    pub min:  Option<f64>,       // 量程下界
    pub max:  Option<f64>,       // 量程上界
}
```

**核心规则**：**轴的物理含义不由内核解释**——
「x 是屏幕像素」与「x 是机器人前进距离」对内核一样。

| 档位 | `dims.len()` | 典型载体 |
| --- | --- | --- |
| 1D | 0 或 1 | 纯文本流 / 语音 / CLI / 单维标量 / 距离提示 |
| 2D | 2 | 平面画布 / 传统网页 / 文档表格代码 |
| 3D | 3 | 屏内 3D 视窗 / AR 眼镜 / 空间投影 / 物理距离场 |
| 4D | 2–3 + `metric`/`time` | 在空间之上叠加时间轴 |

**升降维**：`ori` 侧实现为**纯函数** `project(sample, target_dims) -> Vec<Sample>`，
同输入必同输出；**降维必须显式声明被丢弃的维度**（进 `Evidence.projected_from`），
**不得静默丢失**；推演结果标 `projected`，**绝不静默升级为事实**。

### 3.2 `AxisUnit`（受控单位词表 —— sen 请照抄）

**受控枚举比自由文本严谨**（sen 的倾向被采纳）。词表**恰好如下**，
**新增单位需双方同步**（枚举只增不改）：

```rust
pub enum AxisUnit {
    Count,        // 无量纲计数或索引
    Scalar,       // 未进一步说明的普通数
    Byte,
    Second,
    Millisecond,
    Nanosecond,
    Percent,      // 0..=100
    Celsius,
    Metre,
    Kilogram,
    Newton,
    Pixel,        // 屏幕空间轴
    Degree,       // 角度
    Unspecified,  // 刻意不指定
}
```

**规则**：单位是**描述性的**，内核**不做单位换算**——轴的物理含义不是内核的事；
携带单位是为了让投影器能正确标注。

---

## 4. 时间坐标系

```rust
pub struct TimeCoord {
    pub source_coord:   SourceCoord,
    pub ingest_mono_ns: u64,   // 本机单调接收序（延迟计算 + 同机排序）
    pub ingest_wall_ns: u64,   // 仅用于跨源对齐展示
}
```

### 4.1 `SourceCoord`（七类 —— **最终定稿**）

```rust
pub enum SourceCoord {
    Tsdb   { sample_ts_ns: u64 },                             // 时序库采样时间戳
    Offset { partition: String, offset: u64 },                // 逻辑位点（无时间）
    Stream { tx_id: u64, stream_seq: u64 },                   // 流/事务序号
    MsTs   { ms_ts: u64 },                                    // 毫秒级墙钟
    Metric { metric_ts_ns: u64, host: String, metric: String }, // 主机/设备指标
    Segment{ start_ns: u64, end_ns: u64 },                    // 区间型源
    Generic{ raw: String },                                   // 兜底
}
```

### 4.2 七变体的**逐变体语义归属**（v1.2 新增，来自 sen 的键盘论证）

**这是本次 v1.2 最重要的新增**：每个变体有**明确语义**，且**七个变体全部有真实用例**，
没有任何一个被空占，也**不把「逻辑位点」与「采样时刻」两种语义混在一个变体里**。

| 变体 | 语义 | 该源的**回放真相**是什么 | 典型用例 |
| --- | --- | --- | --- |
| `Tsdb` | 采样点 | 采样时刻 | 时序库样本 |
| **`Offset`** | **逻辑位点（无时间）** | **流内位置** | **消息队列位点**；**键盘事件流**（partition=会话身份，offset=会话内单调序号）；任何「真相是位置而非时刻」的流 |
| `Stream` | 流/事务序号 | 流内序号 | 图库事务与流序号、变更流 |
| `MsTs` | 毫秒墙钟 | 毫秒时刻 | 毫秒级时间戳源 |
| `Metric` | 主机/设备指标采样点 | **采样时刻**（`metric_ts_ns` 天然唯一寻址） | 屏幕帧、摄像头帧、五感/物理传感器读数、OS 导出器指标 |
| `Segment` | **区间** | 区间的起止 | **音频 VAD 分段**、任何「一段而非一点」的源 |
| `Generic` | 兜底 | 不透明 | 无法归类的源 |

**三条判定规则（由 sen 的键盘论证确立）**：

1. **若该源的真相是「位置」而非「时刻」→ 用 `Offset`**，
   时刻、键位、修饰键等**全部进 payload**（时刻是**载荷**，不是寻址真相）；
2. **若该源天然给出「一段而非一点」→ 用 `Segment`**，
   会话身份由 `subject` 承载（如 `subject = "audio-session-42"`）；
3. **`Metric` 只用于「采样时刻即真相」的源**——
   帧序号等**帧内元数据**进 payload 的 `FrameRef`（不是 `source_coord`）。

### 4.3 `SourceCoord` 辅助方法（实现侧增强，写进正文）

```rust
impl SourceCoord {
    /// 稳定机器可读判别符（tsdb / offset / stream / ms_ts / metric / segment / generic）
    pub fn kind(&self) -> &'static str;

    /// 源内序号 —— 全局排序键第三分量；无源内序号的源返回 None
    pub fn source_seq(&self) -> Option<u64>;

    /// 源自身墙钟（纳秒）；**合法地没有时间的源**（逻辑位点）返回 None，
    /// **绝不用本地时间顶替**
    pub fn source_wall_ns(&self) -> Option<u64>;
}
```

**`source_seq()` 的防溢出语义（sen 镜像时必须带上）**：

- `Offset.offset` 为负时**不得**静默变成巨大 `u64`——用 `u64::try_from`，
  失败返回 `None`（ADR 0012 记录的 `u128 → u64` 截断坑的同类防护）。

### 4.4 全局排序键

```rust
pub struct GlobalOrderKey {
    pub ingest_mono_ns: u64,
    pub subject:        String,
    pub source_seq:     Option<u64>,
}
```
排序键 = `(ingest_mono_ns, subject, source_seq)`——
本机内**严格全序**，回放可复现；**墙上时钟永不参与排序**。

### 4.5 三套时钟各司其职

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
    pub ttl:  Option<Duration>,
}

pub enum Actor {
    Human,
    Ai(String),        // ai:<id>
    Sensor(String),    // sensor:<id>
}
```

**规则**：每次跨层交互**必须**携带 `actor` 与 `trust`；
网页/外部来源一律 `UntrustedExternal`；
`UntrustedExternal` 内容**不得**触发高危写操作；
AI 发起的临时动作应带 `ttl`，到期**默认失效**（fail-closed），**不自动续期**。

### 5.1 `Evidence` 与 `redacted`

```rust
pub struct Evidence {
    pub source_locator: String,   // 源定位符（字符串）
    pub excerpt:        String,   // 原文摘录（redacted 时必须为空或已脱敏）
    pub timestamp_ns:   u64,
    pub projected_from: Option<ProjectionLoss>,  // 降维时声明丢失的维度
    pub projected:      bool,     // 是否为推演结果（非实测事实）
    pub redacted:       bool,     // ← 此处没有明文
}
```

**`redacted` 的语义（否定性存在）**：

- `redacted == true` 表示「**此处没有明文**」——
  该证据来自**受保护输入域**（密码框、支付字段、锁屏区），**采集侧根本没有采**；
- 因此 `redacted == true` 时 **`excerpt` 必须为空（或已脱敏）**；
- **绝不**把受保护输入域的明文写进任何 Sample / 日志 / 回放；
- 它**不是**「打了标记还可以带明文」——
  它的作用是**否定性标记**（说明「此处被跳过 / 被拦截」），
  让下游知道**这段没有内容**。

### 5.2 `Sample::may_instruct()`（污点隔离的可执行形态 —— sen 请务必镜像）

```rust
impl Sample {
    /// 该样本是否可以作为**指令**执行
    pub fn may_instruct(&self) -> bool;
}
```

**语义**：`may_instruct() == true` **当且仅当**：

1. `trust == Trust::TrustedUser`；**且**
2. `evidence.projected == false`（**推演结果不得作为指令**）。

**这是 ADR 0003 / 0007 污点隔离的可执行形态**——
外部文本可作为信息与渲染输入，**永不**驱动写操作。
**sen 镜像时必须带上同样的行为**（不只是字段名）。

---

## 6. 载荷与投影声明

### 6.1 `Payload`（规范侧定稿八项）

```rust
pub enum Payload {
    Scalar(f64),
    Text(String),
    Series(Vec<(u64, f64)>),        // 时序序列
    Struct(BTreeMap<String, Scalar>),// 结构化载荷（保留键空间）
    Topology(TopologyFragment),
    Frame(FrameRef),
    Empty,                          // 无载荷
}
```

**规范侧 ↔ 实现侧映射**：

| 规范侧 | 实现侧 | 说明 |
| --- | --- | --- |
| `Struct(BTreeMap<String, Scalar>)` | `Structure { fields: BTreeMap<String, Scalar> }` | **同义**，实现侧命名更明确 |
| `Series(Vec<(u64, f64)>)` | `Series(Vec<(u64, f64)>)` | 实现侧**须补**该变体 |
| `Empty` | `Empty` | 同义 |

### 6.2 载荷类型（实现侧增强，写进正文）

```rust
pub enum Scalar { Bool(bool), Int(i64), Uint(u64), Float(f64), Str(String), Null }

pub struct Structure { pub fields: BTreeMap<String, Scalar> }  // 确定性顺序 → 摘要可复算
pub struct TopologyFragment { pub nodes: Vec<TopologyNode>, pub edges: Vec<TopologyEdge> }
pub struct TopologyNode { pub id: String, pub label: String }
pub struct TopologyEdge { pub from: String, pub to: String, pub label: Option<String> }
pub struct FrameRef { pub stream_id: String, pub frame_index: u64, pub pts_ns: u64 }
```

**`Structure` 的字段用 `BTreeMap`（确定性顺序）**——
这是 ADR 0018「先脱敏 → 再规范化 → 再 SHA-256」能产出**可复算**摘要的前提。

**融合意图的表示（已达成一致）**：

> **一个融合意图 = 一组 `Sample`（各自 `modality`、各自 `payload`），而不是一条胖 `Sample`。**

理由：`ori` 侧始终消费一个**流**。
富文本 / 带结构的多模态组合：按**枚举只增不改**新增 `Payload` 变体，
**不改已有变体**，**不塞进 `Struct` 键空间硬扛**。

### 6.3 `ProjectionLoss`（中性名 + 映射表）

```rust
pub enum ProjectionLoss {
    Dimension,   // 维度丢失
    Downsample,  // 时间降采样
    Aggregation, // 数值聚合
    Precision,   // 常规显示精度截断
}
```

**规范侧中性名 ↔ 实现侧精确名 映射表**：

| 规范侧（v1.2 定稿） | 实现侧可选名 | `code()` |
| --- | --- | --- |
| `Dimension` | `DimensionDropped` | `dimension_dropped` |
| `Downsample` | `TimeDownsampled` | `time_downsampled` |
| `Aggregation` | `NumericAggregated` | `numeric_aggregated` |
| `Precision` | `PrecisionTruncated` | `precision_truncated` |

**sen 请直接用规范侧中性名**（`Dimension`/`Downsample`/`Aggregation`/`Precision`）。

**丢失类型的语义（ADR 0013）**：

| 类型 | 是否上墙 | 微标示例 |
| --- | --- | --- |
| 维度丢失 | 上墙 | `≈ 2D` |
| 时间降采样 | 上墙 | `1:100` |
| 数值聚合 | 上墙 | `P95 聚合` |
| 常规精度截断 | **不上墙** | 完整精度放悬停与 Evidence |

**优先级按「隐蔽误导性」**：数值聚合 > 时间降采样 > 维度丢失。

### 6.4 `ProjectionLoss::is_surfaced()`（写进正文）

```rust
impl ProjectionLoss {
    /// 是否应当在 UI 上展示（精度截断不上墙）
    pub fn is_surfaced(&self) -> bool;
}
```
把「正常态 0 噪音，有损态诚实可见」变成**代码**而非文档。

---

## 7. `Modulation` 与 `CarrierCapability`

```rust
pub struct Modulation {
    pub modality:  Modality,
    pub magnitude: f32,             // 0.0..=1.0
    pub direction: Option<Axis>,
    pub duration:  Duration,
    pub params:    BTreeMap<String, f64>,
}
```

- 所有模态驱动共享这条骨架；模态专属参数放 `params`
  （如 `Gustatory` 的 `flavor_profile` / `temperature` / `texture_hint`）；
- **安全类指令最高**（可抢占低优先级模态）；被抢占**必须**记入日志，**不得静默丢弃**。

```rust
pub struct CarrierCapability {
    pub max_dims:       u8,
    pub spatial:       bool,
    pub audio:         bool,
    pub haptics:       bool,
    pub olfactory:     bool,
    pub gustatory:     bool,
    pub weight_force:  bool,
    pub proprioceptive: bool,
    pub distance:      bool,
}
```
投影器按能力声明选择可行投影，而非硬编码。
**无对应驱动器注册的模态不产生输出**（不伪造、不占位）。

---

## 8. 版本与兼容策略

```rust
/// 协议规范版本（整数 major）：随破坏性变更升
pub const PROTOCOL_VERSION: u32 = 1;   // v1.2
/// crate 自身发布版本：随代码发布升，与协议版本互不牵连
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");
```

**规则**：

- **major.minor 变更**（字段增删或语义变更）→ **自动同步**；
- **patch 变更**（仅措辞/示例修正）→ **需人工确认后放行**；
- 破坏性变更**必须升 major**；
- **新增字段必须可选**（有默认值）；
- **枚举只增不改**——消费者遇未知变体不得崩溃。

**规范版本号必须同时出现在**：规范文档头部 + vendored 副本标记文件。

---

## 9. JSON Schema 导出与契约校验

- `ori-ir` 必须能导出**跨语言可消费的 schema**（JSON Schema），随版本发布；
- **sen 侧门禁**（最终版）：
  1. **当前阶段**：读本规范 §2–§8 的类型/字段清单，逐字段比对 `sen-ir`——
     比对项含**字段名 / 类型 / 可选性 / enum 变体集合 / 变体顺序 / 规范版本号**；
     任一不符即 `exit 1`；脚本**自带 `--selftest` 负控**（改字段/删变体/改顺序/改类型/改版本号必须被抓红）；
  2. **`ori-ir` 落地后**：切换为「用 `ori-ir` 导出的 JSON Schema 校验 `sen` 产出的样本」契约测试。

---

## 10. sen 的同步清单（**改这一次**）

**改名类**（若 sen 已按 v1.1 镜像，多数无需改）：

- `Evidence.source_locator` → `String`
- `Evidence.projected_from`（而非 `projection`）
- `Evidence` 新增 `redacted: bool`（默认 false）
- `Evidence` 新增 `projected: bool`
- `Payload`：`Struct` ≡ 实现侧 `Structure`；**新增** `Series`、`Empty`
- `ProjectionLoss` 用**规范侧中性名**：`Dimension`/`Downsample`/`Aggregation`/`Precision`
- `Axis.unit` → `AxisUnit` 受控枚举（照抄 §3.2 词表）
- `Axis` 新增 `min: Option<f64>` / `max: Option<f64>`
- `Modality::ALL` 长度 **13**

**行为类（必须镜像行为，不只是名字）**：

- `Sample::may_instruct()` —— `TrustedUser` **且** 非推演（§5.2）
- `SourceCoord::source_seq()` 的**负值不静默转 u64** 语义（§4.3）
- `SourceCoord::source_wall_ns()` 对无时间源返回 `None`，**不顶替本地时间**
- `ProjectionLoss::is_surfaced()`（§6.4）

**不变的**：`SourceCoord` 七变体名、`Offset.partition: String`、`Trust`/`Actor`/`ActorProvenance`、
`TimeCoord` 三元组、`GlobalOrderKey`、`PROTOCOL_VERSION`/`CRATE_VERSION` 分离。

---

## 11. 相关 ADR

| ADR | 主题 |
| --- | --- |
| 0011 | 维度无关 IR、1D/2D/3D/4D 自由升降维 |
| 0012 | 三元组时间坐标与三套时钟分工 |
| 0014 | 多模态通道（五感 + 物理模态） |
| 0015 | 写者权威与序列号分配 |
| 0021 | 五件套公共协议标准（`ori-ir` 独立 crate） |
