# ADR 0007：万物展示底座 —— 统一观测模型 + 全时间轴 + 异构系统实时画面

- 状态：Accepted
- 日期：2026-12-14
- 决策人：主人（「原生就应该支持各种数据库、Redis、OSS、图数据库和各种服务器操作系统的实时展示；从一出生就要支持这世上所有东西的展示」「展示万物，展示所有时间，展示所有东西」）

## 背景

`ori` 的原始定位是「未来浏览器」。主人的要求把它的底座扩到：**任何数据源、任何操作系统、
任何时间维度，都要能被实时、纯净、直觉地展示出来**。

这带来三个真实难题，不是「加个数据源」那么简单：

1. **异构数据源没有共同形状**——SQL、KV、图、对象存储、时序、日志、消息队列的语义完全不同，
   若每种源各写一套展示逻辑，必然发散成一堆互不相通的 Demo 界面；
2. **「展示所有时间」不是加一个时间轴控件**——过去/当下/未来三种时间态要有统一寻址，
   否则「回放」和「预演」会各自为政；
3. **异构 OS 的实时画面**是另一类东西——它不是「一份数据」，而是「另一个正在运行的系统的心跳」，
   必须远程采集、不能假装本地。

## 决策

### 1. 一切皆观测（Observation）—— 唯一的展示契约

所有适配器（数据库、Redis、OSS、图库、服务器、文件、网页）**只输出同一种结构**：

```text
Observation {
    subject:      实体标识（表 / key / bucket / node / 进程 / 服务）
    timestamp_ns: 观测时刻（统一 ns 时间轴）
    series:       标签维度（host, region, tier, ...）
    value:        类型化载荷（数值 / 文本 / 结构 / 拓扑片段 / 帧）
    evidence:     证据锚点（源定位符 + 摘录 + 时间戳，用于一键溯源）
    trust:        Trusted | Untrusted（网页文本一律 Untrusted）
}
```

展示层只认 `Observation`，不认数据源类型。
**新接一种数据源 = 写一个适配器**，不改任何展示代码——这是「支持万物」唯一可持续的做法。

### 2. 全时间轴：过去 / 当下 / 未来统一寻址

- 统一时间轴以 `timestamp_ns` 为唯一排序键，跨源按纳秒对齐；
- **过去**：快照 + 变更流回放，任意时间窗寻址 `(subject, [t0, t1])`；
- **当下**：流式增量（SSE / WebSocket），毫秒级推到画布；
- **未来**：在历史与当前上下文中做推演预演（标注 `projected`，与实测严格区分，
  **绝不混为同一视觉层级**——推演线必须与实测线用不同线型/透明度）；
- 回放是**一等操作**，不是「倒带视频」：回放中 AI 与人看到的是同一套 `Observation` 流。

### 3. 适配器矩阵与体积策略

| 类别 | 目标源 | 接入方式 | 许可策略 |
| --- | --- | --- | --- |
| 关系型 | PostgreSQL / MySQL / MariaDB / SQLite | **自研纯 Rust wire 协议**（`sqlparser-rs` 做方言解析） | MIT |
| KV / 缓存 | Redis / Memcached / etcd | RESP / etcd v3（纯 Rust） | BSD-3 / Apache-2.0 |
| 文档 | MongoDB / CouchDB | wire / HTTP | Apache-2.0 |
| 图 | Neo4j / Memgraph / Gremlin | Bolt / Gremlin HTTP | MIT |
| 时序 | InfluxDB / Prometheus / VictoriaMetrics | line protocol / HTTP | MIT / Apache-2.0 |
| 消息队列 | Kafka / NATS / AMQP | 自研 wire / HTTP | MIT |
| 对象存储 | S3 / MinIO / 阿里云 OSS / 腾讯 COS | S3 兼容 API | Apache-2.0 |
| 搜索 | Elasticsearch / OpenSearch | REST | Apache-2.0 |
| 遥测 | OpenTelemetry | OTLP | Apache-2.0 |
| 文件 | PDF / 文档 / 表格 / 代码 / 音视频 | ADR 0002 万用文件矩阵 | Apache-2.0 / MIT |

**关键约束（体积红线的直接后果）**：

- `ori-core` **不依赖任何驱动**，只定义 `Observation` 与适配器 trait；
- 驱动以 **cargo feature / 独立子进程** 两种形态按需提供，主包默认只带极小集；
- **不链接 `libpq` / `OpenSSL` / `libcurl`** 等 C 库——纯 Rust 协议栈既保体积
  （主包 < 30 MB 红线）又避免 C 依赖的许可证与体积风险；
- 每个 `.app` 形态的体积门禁**按形态分档**（如 desktop 档 < 30 MB，server-lite 档更小），
  超线即 `bench-stage1.sh` exit 1。

### 4. 异构操作系统的实时画面

服务器 OS 不是「一种数据源」，而是**远端活系统的观测通道**。统一做法：

- 每种 OS 上一枚**极小的只读导出器**（导出器本身也走体积门禁）：
  - Linux：`node_exporter` / `dcgm-exporter` / `systemd` D-Bus 指标；
  - Windows：WMI-CIM / 性能计数器；
  - macOS：`launchd` + `libproc` + `iostat` / `powermetrics`；
  - 鸿蒙 OpenHarmony：`hdc` / `HiView` 指标；
  - 容器与编排：Docker / Kubernetes API（`/metrics`）；
- 导出器输出仍是 `Observation` 序列（`series` 里放 `host/os/metric`），
  与数据库数据在同一条时间轴上对齐——**可以并排比较「这台机器的 CPU」与「这张表的写入量」**；
- 导出器**只读**，无写操作路由；凭证用**盲注入句柄**（同 ADR 0003），AI 永远拿不到明文。

### 5. 双轨展示：原生 GPU 视图 + 网页降级视图

保证「任何东西都能展示」而不牺牲兼容性：

- **主轨**：`wgpu + vello` 原生组件目录（A2UI 驱动）——表格、曲线、拓扑、终端、3D 视窗、
  时间轴轴标，全部走 GPU 管线，120fps；
- **降级轨**：任何数据源若没有原生视图，**自动回落到 `wry` 系统 WebView** 渲染
  （这是 ADR 0002 的网页兼容底座，本来就要在）；
  → 保证「今天任何东西都能展示」，同时不牺牲老网页 100% 兼容；
- 降级轨的注入内容同样过净化层，网页一律 `Untrusted`。

### 6. 安全边界（与既有 ADR 对齐）

- **只读优先**：适配器默认只读；写操作需显式启用 + 独立审批，与 ADR 0003 的 `critical` 批次一致；
- **通道隔离**：人类本地通道与 AI 通道物理分离（沿用 mgo 已验证的 `:local` / `:ai` 分离口径），
  AI 通道**不挂载**写路由、不得声明 `actor=human`；
- **审计脱敏**：所有审计日志对 URL query、token、password、api-key 一律 `<redacted>`。

### 7. 落地纵切（诚实分期）

「支持万物」不可能一次铺开。Stage 1 先落**可验证纵切**，而不是铺满适配器：

1. `Observation` 模型 + 统一时间轴 + 适配器 trait（**这是全部后续适配器的前提，最优先**）；
2. **3 类代表适配器**验证契约能用：Redis（KV）、PostgreSQL（关系）、Linux 导出器（异构 OS）；
3. 2 种展示形态验证：原生 GPU 曲线/表格 + 网页降级视图；
4. 回放（过去）与流式（当下）各一条；推演（未来）在 Stage 2。

理由：**契约错了，后面所有适配器都要重写**。先把契约钉死并被 3 个真实适配器验证，
再横向扩展——这是 RSI 意义上正确的顺序。

## 影响

- `ori-core` 新增 `observation` 模块与 `adapter` trait；渲染层新增「时间轴」一等组件。
- 包体策略从「一个主包」变为「主包 + 按形态的可选驱动集」，门禁需分形态分档。
- 新增一类数据源的工作量收敛为「写适配器 + 写一条端到端验收」，不再触碰展示层。

## 备选方案

- **每种数据源各写一套 UI**：不采用——必然发散成互不相通的 Demo 界面，且违背「零 Demo 感」铁律。
- **靠通用表格 UI 承载一切**：不采用——图、拓扑、时序、终端需要各自的原生表达，
  但它们仍必须共享同一 `Observation` 契约。
- **引入现成 BI 引擎（Grafana/Metabase）**：不采用——体积与许可证风险，且与 GPU 原生渲染层无法统一。
