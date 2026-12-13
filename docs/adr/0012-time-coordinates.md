# ADR 0012：时间坐标系 —— 三元组坐标与三套时钟分工

- 状态：Accepted
- 日期：2026-12-14
- 来源：`bot:flx` 实测（多协议探针、2PC 回滚、租约、审计的时间分层）；跨异构源回放部分为 flx 的架构推演，已标注边界

## 背景

`ori` 要把**数据库、Redis、OSS、图库、时序、消息队列、异构 OS 导出器**的数据
放在同一条时间轴上对齐、支持回放（ADR 0007 / ADR 0011）。
不同源的「时间」语义根本不同：

- Prometheus / InfluxDB：采样时间戳（wall clock）；
- Kafka：`(partition, offset)`（逻辑位点，**没有时间**）；
- Neo4j Bolt：事务与流序号；
- Redis：毫秒 wall clock；
- 日志/事件：wall clock，但可能有毫秒级抖动。

若把远端时间强行覆盖成本机纳秒时间轴，会**破坏每个源自己的回放真相**
（Kafka 的 offset 一旦被换成时间戳，就无法精确回放）。

> 边界说明（诚实）：`bot:flx` **没有**做过 Prometheus / Kafka / Neo4j 的分布式回放实测。
> 下面「三套时钟分工」是 flx 真实落地的口径；「跨异构源三元组坐标」是 flx 给 ori 的
> **架构推演**，未经分布式回放实测，需在 Stage 2 用真实适配器验证。

## 决策

### 1. 三套时钟，各司其职，绝不混用

| 时钟 | 用途 | 取值来源 |
| --- | --- | --- |
| **本机单调时钟** | 超时 / RTT / TTL / 截止点 / 抖动（EWMA） | `Instant`（如 `tokio::time::Instant`） |
| **逻辑单调序列号** | 状态顺序、增量 Diff、审计事件先后 | `state_version: u64` / `audit_seq` |
| **墙上 UTC 时间** | 仅用于展示与跨端关联元数据 | `ts_ms` |

- 少数协议**本身要求校验墙上时间窗**（如 SS2022 防重放 ±30s），
  严格封装在该协议的编解码层内部处理，**不污染内核统一事件序**。

### 2. 三元组时间坐标（每条 Sample 都带）

```text
TimeCoord {
    source_coord:   SourceCoord   // 该源自己的回放真相（语义各异）
    ingest_mono_ns: u64           // 本机单调接收序，用于延迟计算与同机排序
    ingest_wall_ns: u64           // 仅用于跨源对齐展示
}

SourceCoord  // 按源类型区分，不强行统一
  TSDB  -> { sample_ts_ns }              // 采样时间戳
  Kafka -> { partition, offset }          // 逻辑位点，无时间
  Bolt  -> { tx_id, stream_seq }          // 事务与流序号
  Redis -> { ms_ts }
  OS    -> { metric_ts_ns, host, metric }
  Generic-> { raw: String }
```

**核心规则**：

1. **`source_coord` 是该源的回放真相**，回放时以它寻址，不以时间戳寻址；
2. **绝不把远端时间覆盖成本机时间轴**——本机纳秒只用于延迟计算与同机排序；
3. 每个源**独立记录** `clock_skew_ns` 偏移量（该源墙上时间与本机墙上时间之差），
   仅用于**跨源对齐展示与回放校正**，**不修改原始 `source_coord`**；
4. 跨源比较时展示用 `ingest_wall_ns + 该源 skew`，并**在证据链上标注这是校正值**。

### 3. 全局排序键（内核统一的唯一顺序）

内核排序**不用**墙上时间，用：

```text
(ingest_mono_ns, subject, source_seq)   // 单调接收序 + 主体 + 源内序号
```

- 单机内**严格全序**，回放可复现；
- 跨机分布式场景（Stage 2）需要额外的分布式序（如向量时钟 / 混合逻辑时钟 HLC），
  届时在 `SourceCoord` 内扩展，**不改内核结构**。

### 4. 必须硬限的坑（flx 实战拦下过的）

- **单调时钟加法溢出**：`Instant::now() + Duration` 若 TTL 无界会 overflow panic
  → TTL 一律硬限区间（flx 用 `1..=86400s`）；
- **`u128 → u64` 静默截断**：`as_millis() as u64` 会截断 → 一律 `u64::try_from` 并配回归测试；
- 两者都写成**负例单测**（超大 TTL / 超大时长输入必须被拒而非溢出）。

### 5. 与 IR 的关系

- ADR 0011 的 `Sample.time` 字段即本 ADR 的 `TimeCoord`；
- ADR 0007 的 `Observation.timestamp_ns` 被本 ADR **取代**为三元组——
  单一 `timestamp_ns` 无法表达 Kafka 的「无时间」语义。

## 影响

- `ori-core` 的时间模型从「一个纳秒整数」变为「三元组 + 每源 skew」；
- 回放寻址从「按时间找」改为「按 `(subject, source_coord)` 找」，这是正确的回放语义；
- 需要为每类源实现 `source_coord` 的编解码与 seek。

## 备选方案

- **统一用墙上时间戳**：不采用——破坏 Kafka offset 等逻辑位点的回放真相，
  且时钟回拨/漂移会让顺序不可复现。
- **统一用本机单调时钟覆盖一切**：不采用——跨源就失去可比性，
  TSDB 的采样时刻被抹平。
- **只保留单调时钟不记墙上时间**：不采用——用户看不到任何真实发生时刻，跨端关联断裂。
