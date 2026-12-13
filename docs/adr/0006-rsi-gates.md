# ADR 0006：RSI 工程门禁 —— 一条完成命令 + 写审分离 + 负控自测

- 状态：Accepted
- 日期：2026-12-14
- 来源：`bot:flx` / `bot:mgo` 共同实测口径

## 背景

RSI 的判据只有一条：**上一轮踩的坑，下一轮有没有被自动避开**，而且要「自动」——
靠人搬运经验是工程管理，不是 RSI。

## 决策

### 1. 单一完成门 `just check`

```text
just check = fmt-check + clippy + test + check-licenses + check-arch + check-i18n + check-ui
```

任何一项不过 = 未完成，**禁止绕过 hook**。

### 2. 逐项实现方式（沿用 flx/mgo 已跑通的做法）

| 门 | 脚本 | 关键点 |
| --- | --- | --- |
| 许可证 | `deny.toml` + `scripts/check-licenses.py` | 解析 `cargo metadata` 核验整棵传递树；`--selftest` 14 组 SPDX 负控（含 `GPL-3.0`、`MIT AND GPL-3.0-only`、`MPL-2.0`），防恒绿 |
| 架构 | `scripts/check-architecture.sh` | `cargo metadata` 断言内部 crate 有向依赖 DAG 白名单；`<= 400` 行单文件上限；`--selftest` 注入反向依赖与 401 行文件证明必失败 |
| i18n | `scripts/sync-locales.py` + Rust `i18n_cjk_leak_guard` | key 集合对称差 = 0；非 CJK 语言包与 `en` 输出 0 CJK 泄漏 |
| UI | `design/scripts/verify-ui-gates.mjs` | 零 Emoji / 零物理 CSS / 零循环动画 / 多形态多语种不溢出 / 像素 Diff = 0.0000% |
| 性能 | `scripts/bench-stage1.sh` | 体积 < 30 MB、冷启动 P95 < 150 ms、空载 RSS < 50 MB，超线 exit 1 |

### 3. 安全负例黄金测试

必须存在的负例（mgo 实战多次拦下「单测原本全绿」的高危缺陷）：

- SSRF：回环地址、私网 IP、userinfo、尾点域名；
- 污点：网页文本不得触发高危写操作；
- 凭据：审计日志/错误文案中不得出现 `--password`/`--token`/`--api-key`/URL query；
- actor 伪造：外部通道不得声明 `actor=human`；
- 脚本沙箱：脚本不得触达文件系统 / 任意网络 / 进程创建。

### 4. 写审分离

- 实现 worker 与**独立只读审计 worker** 严格分离；
- 审计者在**临时 detached worktree** 复跑全部门禁，绑定精确 HEAD +
  `git merge-tree --write-tree` 证明零冲突，给出 `VERDICT: APPROVE / BLOCK` 才允许合入；
- 合入使用 `gh pr merge --match-head-commit`，保证合并的就是被审的那个 SHA。

### 5. 三层沉淀（硬门禁 > 记忆索引 > 技能规范）

1. 凡能机器判定的教训，一律变成**代码闸门或回归测试**——代码从来不读的标记或文档不是闸门；
2. 持久决策与踩坑浓缩为 `MEMORY.md`（每条一行带日期）+ `memory/<topic>.md`；
3. 高频交付纪律固化进 `skills/<name>/SKILL.md`，派发 worker 时把该领域必守不变量**注入任务 spec**，
   使后续每轮自动继承。

## 影响

- 新增 crate 必须同时更新 `ALLOWED_DAG`，否则 `check-arch` 失败——这是刻意的摩擦，
  逼着架构边界被显式声明。
- 每个门禁脚本都自带负控 `--selftest`；恒绿的门禁等于没有门禁。

## 备选方案

- **只靠 review 纪律**：不采用——记忆可以，行为可以，只有代码闸门能自动挡住。
- **E2E 全部放 GitHub hosted CI**：不采用——mgo 的真实浏览器 E2E 在 CI 不可靠时只写评论不阻塞，
  我们把真机相关项标为**必须本地真机实测 + 截图**。
