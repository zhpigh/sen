# ADR 0022：main 基线守卫 —— 防「守卫与代码合谋」的极简闸门

- 状态：Accepted
- 日期：2026-12-14
- 来源：`bot:flx`（flx 目前**没有**做历史红灯溯源门禁，靠独立只读复核 + 精确 HEAD + 作用域隔离；
  但极简基线守卫方案更稳、更难绕过、不脆弱）

## 背景

ADR 0019 确立了「护栏自身不可被绕过」的三道防线。但仍有一个缺口：

**守卫本身也是代码。** 若有人（人或 AI）在一个 PR 里**同时**削弱了守卫脚本、
放宽了白名单、并让代码通过——所有门禁都绿了。

这在 `ori` 尤其现实：仓库里有 AI worker 在写代码，
「让 AI 自己放宽门禁以通过 CI」是最自然的一种绕过。

flx 调研中 `ego-lite` 的**基线恢复**做法是同类思路的已知有效形态。

## 决策

### 第一道：main 基线守卫测 PR（CI 只读步骤，零复杂度）

CI 里专门有一个**只读步骤**：

> 直接拿 **`origin/main` 上的** `scripts/check-*.sh`、`deny.toml`、`justfile`
> 去跑**当前 PR 的代码树**。

效果：哪怕 PR 里偷偷削弱了守卫脚本或放宽了 `deny.toml`，
**`main` 基线守卫照样立刻把 PR 打红**。

- 这比「维护历史红灯状态机」**稳得多**（无状态）、
  比「只靠 review 纪律」**难绕过得多**（规则在代码里，不在脑子里）；
- 守卫脚本本身是**只读**地取自 main，不读 PR 里的副本。

**实现（GitHub Actions 原生可跑通，3 行命令）**：

```yaml
- uses: actions/checkout@v4
- name: Run origin/main baseline guards against PR tree
  if: github.event_name == 'pull_request'
  run: |
    git fetch --no-tags --depth=1 origin "${{ github.base_ref }}"
    BASE_DIR="$(mktemp -d)"
    git archive "origin/${{ github.base_ref }}" scripts deny.toml | tar -x -C "$BASE_DIR"
    python3 "$BASE_DIR/scripts/check-licenses.py" --deny "$BASE_DIR/deny.toml"
    bash "$BASE_DIR/scripts/check-architecture.sh"
```

要点只有两个：

1. `git fetch --no-tags --depth=1 origin "${{ github.base_ref }}"`
   —— 只拉基线分支的**单个浅提交**（毫秒级），**不需要全量历史、不需要 GitHub API**；
2. `git archive` 把基线守卫文件解到**临时只读目录**去扫描**当前 PR 工作树**，
   既不污染工作区，也完全防止 PR 同提交偷偷改弱守卫。

本地 `pre-push` 可选跑同样逻辑，但**必须以 GitHub Actions `pull_request` 为硬阻断**。

> 边界：这是标准 GitHub Actions `git` 可直接跑通的写法（**非** `flx` 已实测——
> flx 的 `.github/workflows/ci.yml` 尚未加这一步）。

### 第二道：守卫目录变更强制亮红（Harm-Stop 触发）

凡是 `git diff --name-only origin/main...HEAD` 触碰了：

```text
scripts/
deny.toml
justfile
.github/workflows/
AGENTS.md
<守卫测试文件>
```

PR **强制**走：

1. **显式说明**「为何改守卫」；
2. **独立只读复核**逐行确认「未放松原有约束」；
3. 合理演进（如新增 crate 进 DAG）经复核批准合入后，
   **才更新 `main` 基线**。

### 为什么不做「历史红灯溯源」

- 需要维护「某负控用例曾经红过」的历史状态机；
- 状态机本身可被篡改、可被绕过、且维护成本高、易脆弱；
- `main` 基线守卫是**无状态**的——它只依赖 git 历史里已经合入的那一份。

## 影响

- CI 需要一个「用 main 版守卫跑 PR 树」的步骤（约 20 行脚本）；
- 守卫文件清单需机器可读（建议一张显式列表，而不是 glob，避免误伤）；
- 合入守卫变更需要显式的复核记录——与 ADR 0010 的写审分离一致。

## 备选方案

- **历史红灯状态机**：不采用——可篡改、脆弱、维护成本高。
- **只靠独立只读审计 worker**：不采用——它能抓语义问题，但**抓不到「守卫被一起改掉」的合谋**；
  两者互补，不是替代。
- **守卫文件只允许特定人改**：不采用——在 AI 参与开发的仓库里，
  权限收窄不解决「谁审批」的问题，仍需复核流程。
