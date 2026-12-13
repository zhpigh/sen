# ADR 0021：五件套公共协议标准 —— 核心 IR 抽为独立轻量 crate

- 状态：Accepted
- 日期：2026-12-14
- 来源：`bot:RSI Researcher` 五层总纲（five-plane-sovereign-architecture-2026-12-14.md）

## 背景

五件套闭环已成形：`sen`（输入）→ `emo`（信令）→ `flx`（连接）→ `mgo`（执行）→ `ori`（反馈投影）→ 回到人。

总纲要求：五项目**不强耦合到同一仓库**，但在各自边界协议层约定同一套**轻量、可扩展**的语义骨架，
确保未来对接**零翻译损耗**。

`ori` 的 ADR 0011（维度无关 IR）/ 0012（三元组时间坐标）/ 0014（全模态通道）
已成为公共标准基石——**必须**从 `ori-core` 里抽出来，成为独立无重依赖的协议 crate/schema。

## 决策

### 1. 核心 IR 抽为独立 crate `ori-ir`（零重依赖）

```text
crates/ori-ir/     # 纯类型 crate：零外部依赖（serde 可选 feature），不含任何逻辑
```

- **只含类型与纯常量**：Modality / Sample / Axes / Axis / TimeCoord / SourceCoord /
  Trust / ActorProvenance / Evidence / Payload / Modulation / CarrierCapability；
- **零重依赖**（不引 wgpu、tokio、serde 除非显式开 feature）——
  这是「sen 镜像复用」与「跨语言 schema 生成」的前提；
- `ori-core` 依赖 `ori-ir`；`ori-ir` **不依赖任何其他 ori crate**（DAG 根部）。

### 2. 与总纲的统一骨架对齐

总纲第 2 节给出的统一骨架，逐项对齐：

| 总纲项 | ori 现状 | 动作 |
| --- | --- | --- |
| `Modality` | ADR 0014 七项 | **新增 `WeightForce`（重量与压力）** |
| `Sample` | ADR 0011 | 增补 `modality` 与 `actor` 字段 |
| `TimeCoord` | ADR 0012 三元组 | 一致，无需改 |
| `Trust` + `ActorProvenance` | ADR 0007/0014 的 `Trust` | **新增 `ActorProvenance`（actor + ttl）** |

**`Modality` 最终枚举**：

```text
Modality {
    // 经典媒体与交互
    Text, Image, Video, File, Action,
    // 完整人类五感
    Visual, Auditory, Haptic, Olfactory, Gustatory,
    // 物理与具身关系
    Distance,        // 物理空间距离 / 三维方位
    WeightForce,     // 重量与压力
    Proprioceptive,  // 重力 / 平衡 / 姿态
}
```

> `WeightForce`（重量/压力）与 `Proprioceptive`（重力/平衡/姿态）、`Distance`（距离）**清晰并列**，
> 互不合并——三者描述的物理量不同，驱动形态也不同。

**`Sample` 最终形状**：

```text
Sample {
    subject:   String
    axes:      Axes           // 0..=3D，轴的物理含义不由内核解释
    time:      TimeCoord      // (source_coord, ingest_mono_ns, ingest_wall_ns)
    modality:  Modality
    payload:   Payload
    evidence:  Evidence
    trust:     Trust          // TrustedUser | UntrustedExternal
    actor:     ActorProvenance
}

ActorProvenance {
    actor: Actor   // Human | Ai(id) | Sensor(id)
    ttl:  Option<Duration>   // AI 临时动作默认限时可回滚
}
```

### 3. 跨语言可导出性

- `ori-ir` 的类型必须能导出为**其他语言可消费的 schema**（JSON Schema / protobuf-like）；
- 序列化格式须**稳定且有版本号**（协议演进不破坏既有消费者）；
- 这是 `sen`（Rust）↔ `ori`（Rust）↔ 未来可能的其他语言实现之间的**唯一对接面**。

### 4. 对称复用的边界（重要）

- `sen` **编码输入** → `ori` **解码投影**：`ori-ir` 是双方共同依赖的**协议 crate**，
  但**不是同一个二进制、不进同一个仓库**；
- 两边各自 vendored / 各自发布，**类型定义必须逐字段一致**；
- 为避免「改了一边忘了另一边」，协议变更须走**版本号 + 兼容性检查**（破坏性变更必须升 major）。

### 5. 主人永久铁律（同步确认，全部适用）

1. **全量多语言适配（i18n）**：三层门禁（键齐全、零硬编码、渲染期实测）——ADR 0005 已落；
2. **前端 UI 审美红线**：现代、面向未来、大气磅礴、简约大气、零 Demo 感——ADR 0005 / 0020 已落；
3. **原生多主题（Multi-Theme）**：Token 单一真源，跟随系统 + 浅色 + 深色 + **多种独立调校的高级主题**，
   对比度实测达标、切换零闪烁——ADR 0005 已落；
4. **全流程 RSI**：证据先于结论；性能/体积/内存/许可证（严禁 GPL/AGPL 传染）/安全护栏全部进 CI 门禁
   ——ADR 0001/0004/0006/0019 已落。

## 影响

- `ori-core` 的观察模型类型**上移**到 `ori-ir`；`ori-core` 保留业务逻辑；
- `scripts/check-architecture.sh` 的 `ALLOWED_DAG` 需加一条
  `ori-ir -> []`（DAG 新根部），并把 `ori-core -> [ori-ir, ori-i18n]`；
- `ori-ir` 零重依赖这一条本身要有守卫测试（依赖白名单断言 + 只允许可选 serde feature）。

## 备选方案

- **IR 留在 `ori-core`**：不采用——`sen` 镜像复用会拖入整个核心依赖树，违背「轻量协议 crate」前提。
- **五件套合并到一个 monorepo**：不采用——总纲明确「不强耦合到同一个仓库」，
  各项目里程碑节奏不同。
- **用 protobuf 定义协议**：待定——Rust 侧手写类型更轻；跨语言需求满足后，
  可由 `ori-ir` **导出** schema 而非直接改用 protobuf。
