# ADR 0005：设计系统与 i18n 三层门禁

- 状态：Accepted
- 日期：2026-12-14
- 来源：`bot:emo` 实测口径 + `bot:flx` 硬数值红线（两者数值一致，互为交叉验证）

## 背景

主人永久铁律：① 全量多语言 i18n；② 现代、面向未来、大气简约、零 Demo 感 UI；③ 原生多主题。
`bot:emo` 给出的教训最关键：**只在 Chrome 看是伪效果**——macOS WKWebView 的原生控件、
滚动条与字体差异很大，必须真机实拍。

## 决策

### 1. Token 两层单一真源

- **共享层**：单一品牌强调色、语义表面/文字/边框/状态色、系统字体栈、圆角阶梯、
  1.5px 单色线性 SVG 图标几何。
- **端形态映射层**：`render / compat / mobile / desktop / space` 五档，
  **绝不硬套一套像素**。
- 组件代码**禁止**写死十六进制色值；颜色只允许从语义 Token 取。

### 2. 硬数值红线（emo 与 flx 交叉验证一致，可直接沿用）

浅色：

```text
画布      #FFFFFF
侧栏      #F7F8FA
悬浮/胶囊  #F2F3F5
发丝线     rgba(0,0,0,0.07)
主文      #111827    次文 #6B7280
```

深色（非反色，Linear 曜石黑基调）：

```text
画布      #111316
侧栏      #16181D
抬升面     #1C1F26
高一级     #272B35
发丝线     rgba(255,255,255,0.08)
主文      #F3F4F6    次文 #9CA3AF
```

- 语义红 `#E5484D`（苹果珊瑚红），琥珀仅用于「待用户操作/缺权限」——**仅这 4 色**表示状态：
  绿=就绪、琥珀=待操作、灰=离线/等待、红=失败/拦截。
- 主次视觉重量比约 **3:1**；主标题 28–36px + `tabular-nums` 等宽数字；下区 1px 发丝行；
  空态收成一行安静发丝行，**禁虚线空框**。
- 字体栈：`-apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC", "Segoe UI", sans-serif`；
  所有数字/延迟/计数/时间戳强制 `font-variant-numeric: tabular-nums`。
- 栅格 4px（常用 8/12/16/20/24）；大卡片圆角 12–16px、输入 14–16px、按钮/行选中 8–10px；
  卡片四边内间距严格对称。
- 图标：**1.5px** 单色 SVG，16/18/20px 三档；**零卡通 Emoji**（出现即门禁失败）。
- 字号层级：主标题 18–20px(600)、卡片/分组标题 14–15px(600)、正文 13.5–14px(行高 1.45–1.55)、
  次级/元数据 12px、角标 11px；桌面列表行高 48–56px（带头像）/ 36–40px（设置项）。
- 触屏热区硬底线 ≥ 44×44px；输入框字号 ≥ 16px（防 iOS 聚焦放大）。

### 3. 零闪烁（FOUC）三步

1. 原生壳创建窗口时先按当前有效外观设好背景色（或首帧挂载完成再 show），杜绝深色模式闪一帧白屏；
2. `<head>` 最顶部（任何 CSS/body 前）放**同步内联脚本**，读持久化偏好（默认 `system`）+
   `matchMedia("(prefers-color-scheme: dark)")`，写入 `<html data-theme>` 与 `color-scheme`；
3. 切换主题**只原子改根节点 `data-theme`**；严禁给 `*` 挂全局 `background-color`/`color` transition
   （否则多节点掉帧花屏）。微交互仅 `150ms cubic-bezier(0.2, 0, 0, 1)`，**0 个 `infinite` 循环动画**。

### 4. 三层 i18n 门禁

- **第 1 层（结构）**：主程序只内置 `en` 基线 + `zh-Hans` + BCP-47 语种索引四元组
  `[code, nativeName, enName, dir]`；24 个主流语种外置为轻量 JSON（`~/.ori/locales/<tag>.json`），
  其余按需加载或本机 AI 生成。日期/数字/复数 100% 走系统原生 `Intl`（0 字节增量）。
- **第 2 层（自动化）**：
  - `scripts/sync-locales.py`：校验全部语言包 key 集合 100% 与 `en` 对齐，占位符 `{count}`/`{name}` 逐个一致；
  - Rust 门禁测试 `i18n_cjk_leak_guard`：扫描后端代码、所有**非 CJK** 语言包与 `en` 模式输出，
    硬断言 **0 个 CJK 字符泄漏**（含错误码、通知状态、默认模板），同时拦截 UI 卡通 Emoji。
- **第 3 层（人类/真机）**：真实 WebView 渲染探针 + 真机截图目视复核。

- **覆盖面**：UI 文案 / 错误码 / 通知状态 / CLI 输出 / MCP 工具描述 / 文档。
- **规则**：后端与 daemon **只传语义 code**（如 `notice_reason_code`），绝不拼硬编码中文错误句；
  业务单测**严禁断言自然语言文案**——消除「改文案假红」。
- **CLI 与 MCP 工具描述**统一英文标准接口（面向全球 AI 与开发者），项目根 README 默认英文。

### 5. RTL 与长文案

全站从第一天用 **CSS Logical Properties**（`margin-inline-start`/`padding-inline-end`/`inset-inline-end`），
切阿语/希伯来/波斯语只需设 `dir="rtl"` 零成本镜像；**禁用物理 `left`/`right`/`margin-left` 等**。
切英文/德语/俄语（比中文长 1.5–2.5 倍）时断言 `scrollWidth === clientWidth`。

### 6. 自动化 UI 门禁（`design/scripts/verify-ui-gates.mjs`）

1. 零 Emoji（卡通 + UI）；
2. 零物理 CSS 属性、零 `infinite` 循环动画、ES2017 语法上限（防老 WebView 白屏）；
3. 多形态 × 多语种（含 `de` 长词与 `ar` RTL）`scrollWidth === clientWidth`；
4. 行为渲染级 i18n 探针（`en` 模式 0 CJK）；
5. 零闪烁三层门禁：等价状态 `MutationObserver` 0 变更 + 0 动画残留
   + 3 秒静置 PNG 像素 Diff === `0.0000%`，且 `getComputedStyle(el).animationName === "none"`；
6. 真机（macOS WKWebView + Android WebView）实拍目视复核。

## 影响

- UI 资产由 `build.rs` 构建期拼装压缩进叶子文件（emo 实测：增量改 UI 3.74 s、Android 纯资产重打包 0.96 s）。
- 视觉验收**不能只在 Chrome 做**。

## 备选方案

- **渐变/重阴影/呼吸灯伪装「未来感」**：实测被判廉价 Demo 感，明确禁止。
- **轮询整块 `replaceChildren` 刷新**：实测必闪必丢焦点，禁止。
- **原生 `<select>` 直接放进 WKWebView**：实测浅色下弹出突兀深灰底 + 系统蓝条，
  改用自适应毛玻璃自定义 Popover。
