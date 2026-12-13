# 历史对账表（非当前规范）

以下保留 `8564ab4:docs/protocol/ori-ir-reconciliation-v1.md` 原文和旧角色。当前实现依据 [v1.2](sen-ir-protocol-v1.md)：输入方为 `ori-ir`，反馈投影方为 `sen-ir`。

# `ori-ir` v1.1 → 实现对账表（sen 镜像基线）

> **用途**：`sen` 已按 `docs/protocol/ori-ir-protocol-v1.md` v1.1 镜像 `sen-ir`。
> 本表列出 **v1.1 规范** 与 **`ori-ir` 当前实现** 的差异。
> **规则**：**以本表最终裁决为准**——实现向规范靠拢，或规范显式改版并升版本号。
> **绝不允许**「实现与规范各说各话、两边各自猜」。

---

## 一、必须收敛的差异（实现需改，向 v1.1 规范靠拢）

| # | 位置 | v1.1 规范 | 当前实现 | 裁决 |
| --- | --- | --- | --- | --- |
| **D1** | `SourceCoord` 变体 | `Tsdb` / `Offset` / `Stream` / `MsTs` / `Metric` / `Segment` / `Generic`（**七类，语义按源分派**） | `Tsdb` / `Kafka` / `Bolt` / `Redis` / `Os` / `Generic`（**六类，且变体名绑定具体产品**） | **实现改**：变体名改为语义中性（`Offset`/`Stream`/`MsTs`/`Metric`），**并新增 `Segment { start_ns, end_ns }`**。理由：① 规范是跨实现协议，**不能绑定某个产品名**（sen 的键盘流不是 Kafka）；② `Segment` 是音频 VAD 等区间型源的必要语义，缺了会丢「时长」 |
| **D2** | `SourceCoord::Offset.partition` | **`String`**（流身份，如 `session-42` / `cam0`） | `Kafka { partition: i32, offset: i64 }` | **实现改**：`partition: String`。理由：非数值流名用整数表达不了（这正是 v1.1 (a) 的由来） |
| **D3** | `Evidence` 字段 | `source_locator: String` / `excerpt` / `timestamp_ns` / `projected_from: Option<ProjectionLoss>` / **`redacted: bool`** | `source_locator: SourceLocator`（枚举）/ `excerpt` / `timestamp_ns` / `projection: Option<ProjectionNotice>` / `projected: bool` | **实现改**（三处）：① `source_locator` 改 **`String`**（规范用字符串定位符，枚举会把协议绑死在某一族实现上）；② `projected_from` 字段名对齐；③ **新增 `redacted: bool`**（默认 false，**否定性语义**：此处没有明文） |
| **D4** | `ProjectionLoss` 变体 | `Dimension` / `Downsample` / `Aggregation` / `Precision` | `DimensionDropped` / `TimeDownsampled` / `NumericAggregated` / `PrecisionTruncated` | **裁决：两者都接受**，但**规范升 v1.2 并给出两个名字的映射表**：<br>`Dimension` ≡ `DimensionDropped`；`Downsample` ≡ `TimeDownsampled`；`Aggregation` ≡ `NumericAggregated`；`Precision` ≡ `PrecisionTruncated`。<br>原因：这四个概念**在实现里更精确**（区分了时间降采样与数值聚合），删掉会丢信息；但**协议需要稳定的中性名**。**协议名用规范侧，实现名用实现侧，两者由映射表绑定**。 |
| **D5** | `Payload` 变体 | `Scalar` / `Text` / `Series` / `Struct` / `Topology` / `Frame` | `Scalar` / `Text` / `Structure` / `Topology` / `Frame` / `Empty` | **裁决：两者都接受**：规范升 v1.2 补记 `Series` 与 `Empty`；实现保留 `Structure`（更精确）。**映射**：`Struct` ≡ `Structure`（`BTreeMap<String, Scalar>`）；`Series` ≡ `Vec<(u64, f64)>`（实现可补该变体）；`Empty` ≡ 无载荷。**要求实现补 `Series` 变体**（时序数据是 ori 的核心场景，缺它则需退化成 `Structure`，语义会丢） |
| **D6** | `Axis` 字段 | `name` / `unit: Option<String>` / `min: Option<f64>` / `max: Option<f64>` | `name` / `unit: AxisUnit`（枚举） | **裁决：两者都接受**，规范升 v1.2 记：`unit` 为**可选字符串或受控枚举**，二选一但**必须双方一致**。<br>实现侧 `AxisUnit` 枚举**更严谨**（单位是受控词表，不是自由文本）；但 `min`/`max` **实现缺**，**须补**（量程是投影器需要的，且规范已写明） |
| **D7** | 版本常量 | `PROTOCOL_VERSION: u32 = 1`（规范 major）+ `CRATE_VERSION: &str`（crate 发布版本，**两者分离**） | `SCHEMA_VERSION: &str = "1.0.0"` + `PROTOCOL_ID` + `SCHEMA_VERSION_MAJOR/MINOR` | **裁决：两者都接受，规范升 v1.2 记**：规范侧用 `PROTOCOL_VERSION: u32`（整数 major）+ `CRATE_VERSION`；实现侧可用 `SCHEMA_VERSION` 三段式。**关键不变的是「规范版本与 crate 版本分离」这条原则**——实现侧 `SCHEMA_VERSION` 必须对应**规范版本**，crate 发布版本另取 `CARGO_PKG_VERSION` |
| **D8** | `Trust` / `Actor` / `ActorProvenance` | `Trust` / `Actor` / `ActorProvenance { actor, ttl }` | **完全一致** ✅ | 无需改动 |

---

## 二、实现侧**优于**规范、建议保留并回写规范的部分

| # | 位置 | 实现 | 说明 |
| --- | --- | --- | --- |
| **E1** | `Modality::ALL` | `[Modality; 13]` + `is_sensory` / `is_physical` / `is_media` / `code()` | 机器可读的稳定 `code()` 与分类判定**比规范更实用**——建议**回写规范 §2**，成为协议的一部分 |
| **E2** | `SourceCoord::kind()` / `source_seq()` / `source_wall_ns()` | 三个辅助方法 | `source_seq()` 正是 ADR 0012 全局排序键第三分量，**且对负 offset 做了 `try_from` 不静默变巨大 u64**——这是真实的负例防护。**回写规范** |
| **E3** | `GlobalOrderKey` | 具名排序键结构 | 比规范的「三元组文字描述」更可执行。**回写规范 §4** |
| **E4** | `ProjectionLoss::is_surfaced()` | 把「(d) 精度截断不上墙」变成**代码**而非文档 | 正是 ADR 0020「正常态 0 噪音」的可执行形态。**回写规范** |
| **E5** | `Sample::may_instruct()` | 污点规则**可执行**（`UntrustedExternal` 不得作为指令 + 推演结果不得作为指令） | 这是 ADR 0003/0007 污点隔离的落地。**回写规范 §5** |
| **E6** | `Scalar` / `Structure` / `TopologyFragment` / `FrameRef` | 完整类型化载荷 | 比规范的 `BTreeMap<String, Scalar>` 更明确。**回写规范 §6** |
| **E7** | `AxisUnit` | 受控单位词表 | 同 D6，**回写规范 §3.1** |

---

## 三、结论与下一步

1. **v1.1 规范不变**（sen 已按它镜像，**不要求 sen 返工**）；
2. **实现侧向 v1.1 收敛**：D1–D3、D6 的 `min`/`max`、D5 的 `Series` 变体；
3. **规范升 v1.2**，把 D4 / D5 / D6 / D7 的**双方都接受**的结果与 E1–E7 的**实现侧增强**写进去，
   并给出 D1–D7 的**名字映射表**；
4. **sen 的镜像动作**：
   - D1 / D2 / D3 / D4 / D5 / D6 / D7 涉及**字段名或变体名**——
     **sen 需要按 v1.2 的最终名同步**（这是**一次性的**，v1.2 之后名不再变）；
   - sen 已按 v1.1 镜像的那部分，若 v1.2 只**新增**而不**改名**，sen 只需**新增**对应项；
   - **D4 / D5 / D6 / D7 是「双方都接受」**——sen 侧可直接采用**规范侧的中性名**
     （`Dimension`/`Downsample`/`Aggregation`/`Precision`、`Struct`、`Series`/`Empty`、
     `unit` 可选字符串或受控枚举、`PROTOCOL_VERSION`/`CRATE_VERSION`），
     **无需镜像实现侧的别名**。

> **给 sen 的一句话**：**先别改**——等 `ori-ir` 落地并升到 **v1.2** 后，
> 我会把 v1.2 的最终名一次性给你，你再改一次；**在你改之前不要提前动**，
> 否则会出现「改了两次」的历史包袱。
