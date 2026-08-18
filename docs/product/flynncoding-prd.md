# FlynnCoding 产品需求文档（PRD）

> 文档版本：v0.1
> 创建日期：2026-08-18
> 产品阶段：v0.x 产品化打磨期
> 适用范围：FlynnCoding desktop app / AI Coding Agent 控制台
> 依据材料：`README.md`、`package.json`、`docs/banner.png`、`docs/streaming-latency-issue.md`、当前功能目录与 GitHub Issue #1

---

## 1. 产品概述

### 1.1 产品名称

FlynnCoding

### 1.2 产品定位

**本地优先的 AI Coding Agent 控制台。**

FlynnCoding 将 Claude Code、Codex CLI、OpenCode 等命令行 AI 编程工具封装成桌面 GUI，帮助开发者更直观地完成代码生成、Bug 修复、文件审查、命令执行、Git 提交和任务管理。

### 1.3 一句话价值主张

> 让开发者像管理团队成员一样管理 AI Coding Agent：可见、可控、可审计。

### 1.4 产品关键词

- Local-first
- AI Coding Agent
- Desktop GUI
- Multi-provider
- Git workflow
- Agent observability
- Review before commit
- Developer cockpit

---

## 2. 背景与机会

### 2.1 行业背景

Claude Code、Codex CLI、OpenCode 等 CLI 型 AI coding agent 正在成为开发者新的生产力工具。但 CLI 形态存在天然门槛：配置复杂、状态不可视、命令行为不透明、上下文管理困难。

FlynnCoding 的机会在于：不重新发明 AI coding model，而是成为这些 agent 之上的可视化控制层。

### 2.2 核心痛点

| 痛点 | 说明 | 用户影响 |
|---|---|---|
| CLI 门槛高 | 用户需要理解 terminal、shell、path、provider 配置 | 新用户激活困难 |
| Agent 行为不可见 | 不知道 AI 读了什么文件、改了什么、跑了什么命令 | 信任感不足 |
| 多 Agent 分散 | Claude、Codex、OpenCode 使用方式不统一 | 切换成本高 |
| 上下文维护困难 | 项目记忆、历史任务、长期计划难以沉淀 | 长期效率受限 |
| 修改审查成本高 | AI 自动改代码后，用户需要手工追踪 diff、test、commit | 工作流不闭环 |
| 性能体感差 | 流式输出卡顿、长回复阻塞主线程 | 影响核心体验 |

### 2.3 产品机会

FlynnCoding 可以成为：

> 面向开发者的 local-first AI coding cockpit。

它不与 Cursor、VS Code Copilot 直接争夺“编辑器入口”，而是聚焦在“AI Coding Agent 的任务执行、审计和工作流闭环”。

---

## 3. 产品目标

### 3.1 阶段目标

当前阶段不应继续追求功能数量，而应优先完成产品化闭环：

1. **让 AI 输出更顺**：修复 streaming latency 与卡顿问题。
2. **让首次体验更短**：降低 provider / CLI / workspace 配置门槛。
3. **让任务结果更可信**：让用户清楚看到变更、命令、验证和下一步。

### 3.2 北极星指标

**每周成功完成的 AI coding 任务数。**

定义：用户在 FlynnCoding 中发起一个 coding task，agent 完成任务，并产生明确结果，例如 code diff、command result、task summary 或 commit。

### 3.3 关键成功指标

| 指标类型 | 指标 | 目标建议 |
|---|---|---|
| 激活 | 首次打开项目成功率 | > 80% |
| 激活 | 首次 Provider 配置成功率 | > 70% |
| 激活 | 首次 AI coding 任务完成率 | > 60% |
| 激活 | 首次任务完成耗时 | < 3 分钟 |
| 体验 | 流式输出体感刷新延迟 | < 80ms |
| 体验 | 长回复期间明显卡顿 | 显著减少 |
| 信任 | 任务结束 summary 展示率 | 100% |
| 留存 | 次日留存 | > 30% |
| 留存 | 周留存 | > 15% |

---

## 4. 目标用户

### 4.1 核心用户画像

| 用户画像 | 身份 | 使用场景 | 当前痛点 | 期望 |
|---|---|---|---|---|
| AI Coding 重度用户 | 独立开发者 / 创业者 | 每天用 Claude Code、Codex CLI 改代码 | 多工具切换麻烦，CLI 过程不可视 | 一个统一桌面控制台 |
| 开源维护者 | GitHub 项目维护者 | 修 issue、处理 PR、生成 commit | AI 改动需要审查，提交流程割裂 | 从任务到 review 到 commit 闭环 |
| 非 CLI 熟练开发者 | 前端、产品型工程师 | 想用 AI agent 但不熟 terminal | 安装配置和错误排查困难 | GUI 引导完成 coding 任务 |
| 多项目开发者 | 外包 / 多仓库维护者 | 同时管理多个 workspace | 上下文切换成本高 | workspace、history、memory 统一管理 |

### 4.2 用户心理模型

| 阶段 | 用户问题 | 产品应提供 |
|---|---|---|
| 首次打开 | 这个产品能帮我做什么？ | 清晰定位 + 开始按钮 + 示例任务 |
| 配置阶段 | 我的 agent 能不能用？ | Provider 可用性检测 + 修复指引 |
| 执行任务 | AI 正在做什么？ | 文件读取、命令执行、token/cost、进度状态 |
| 修改代码 | 它改了哪里？安全吗？ | Diff、risk label、command audit |
| 任务结束 | 我下一步该干嘛？ | Summary、verify、commit、continue actions |

---

## 5. 核心用户路径

### 5.1 首次激活路径

```text
安装应用
→ 打开 FlynnCoding
→ 选择或打开本地项目
→ 自动检测 Claude/Codex/OpenCode
→ 选择可用 Agent
→ 输入第一个任务或选择模板
→ Agent 执行并展示过程
→ 展示任务总结与文件变更
→ 运行检查或提交 Git
```

### 5.2 高频工作路径

```text
打开项目
→ 选择最近会话 / 新建任务
→ 描述需求或引用文件
→ Agent 读文件、改代码、跑命令
→ 用户中途确认高风险操作
→ 查看 diff 与 task summary
→ 运行 lint/test/build
→ commit / 创建 PR / 继续修复
```

### 5.3 目标体验原则

- 核心路径 ≤ 3 个关键决策点。
- 每个失败状态必须有下一步建议。
- 每个 AI 行为都应可见、可追踪、可回滚。
- 默认服务 80% 高频 coding 场景，高级功能不抢主线。

---

## 6. 功能全景

| 模块 | 当前价值 | 建议定位 | 优先级 |
|---|---|---|---|
| Chat / Composer | 与 AI coding agent 对话 | 一级核心入口 | P0 |
| Multi-provider | Claude / Codex / OpenCode 切换 | 核心差异化 | P0 |
| File changes | 展示 AI 修改文件 | 信任基础 | P0 |
| Command cards | 展示命令执行 | 审计基础 | P0 |
| Git panel | stage / commit / branch / diff | coding workflow 闭环 | P1 |
| Built-in terminal | 查看和执行命令 | 开发辅助 | P1 |
| Task summary | 任务结束说明 | 需要强化 | P1 |
| Project memory | 长期上下文 | 留存增强 | P2 |
| Project map | 项目结构理解 | 高级增强 | P2 |
| Plan / Kanban | 任务计划管理 | 高级增强 | P2 |
| MCP / Skills / Plugin | 扩展生态 | 高级能力 | P3 |
| Browser Agent | 浏览器自动化 | 高级能力 | P3 |

---

## 7. 当前主要问题

### 7.1 P0：流式输出卡顿

根据 `docs/streaming-latency-issue.md`，当前从 CLI stdout 到前端 DOM 存在多层 batch / throttle：

- Windows text delta coalesce
- backend event batch flush
- frontend batch dispatch
- realtime delta batching
- Markdown streaming throttle
- reducer 全量文本 merge 开销

用户体感表现为：

- 输出“一批一批蹦”；
- 长回复主线程卡顿；
- AI 响应显得慢；
- coding 任务过程缺少即时感。

建议：作为 v0.6 P0 修复。

### 7.2 P0：首次配置体验不够明确

用户可能卡在：

- CLI 未安装；
- Provider 未登录；
- API key / auth 配置不清晰；
- terminal 环境与 GUI 环境不一致；
- agent 启动失败但缺少修复路径。

建议：新增 First-run setup wizard 与 Provider health check。

### 7.3 P1：功能入口过多，主线不够锋利

当前产品能力很多，但新用户更需要一条强主线：

> 打开项目 → 启动 Agent → 完成任务 → 审查变更 → 提交代码

建议：首页和侧边栏优先围绕这条路径组织，Plan、Kanban、Memory、Plugin 作为二级/高级入口。

### 7.4 P1：任务结束态不足

AI 任务完成后，需要明确告诉用户：

- 完成了什么；
- 修改了哪些文件；
- 跑了哪些命令；
- 哪些验证通过 / 失败；
- 下一步建议是什么。

建议：新增标准 Task Completion Report。

### 7.5 P2：品牌与公开传播仍需统一

当前 README 中仍提到 personal fork 和 rebranded self-use。若要公开推广，需要进一步统一：

- 产品名称；
- icon / screenshot；
- landing message；
- demo gif；
- release packaging；
- 中文/英文 README 叙事。

---

## 8. MVP 范围

### 8.1 必须做

| 功能 | 用户价值 | 验收标准 |
|---|---|---|
| 打开本地项目 | 进入 coding 场景 | 用户能选择 workspace 并看到项目状态 |
| Provider 检测 | 降低配置失败 | 明确显示 available / missing / auth required |
| 发起 AI coding 任务 | 核心功能 | 用户能向 agent 提交需求 |
| 流式输出优化 | 提升体感质量 | 输出连续、不卡顿 |
| 文件变更展示 | 建立信任 | 可查看 changed files 和 diff |
| 命令执行展示 | 建立审计 | 可查看 command、status、stdout/stderr |
| 任务完成总结 | 明确下一步 | 每个任务结束展示 summary |
| Git 提交 | 闭环工作流 | 可 stage / commit，支持 AI commit message |
| 异常引导 | 降低流失 | 失败状态有修复建议 |

### 8.2 暂缓做

| 功能 | 暂缓原因 |
|---|---|
| 复杂 Kanban | 容易分散 coding 主线 |
| 多 Agent 自动竞赛 | 差异化强，但需等核心稳定 |
| Plugin market 大扩张 | 生态成本高，当前优先级低 |
| 复杂 Project Map | 适合作为高级功能，不是首要激活路径 |

---

## 9. 核心功能需求

### 9.1 First-run Setup Wizard

#### 目标

帮助用户在首次启动时完成项目、provider、agent 的基础配置。

#### 用户故事

作为新用户，我希望打开应用后能知道下一步做什么，并在配置失败时得到明确修复建议。

#### 功能要求

- 展示产品定位和核心能力；
- 引导用户选择本地项目；
- 自动检测 Claude Code / Codex CLI / OpenCode；
- 检测 provider auth 状态；
- 对 missing / outdated / auth failed 状态给修复步骤；
- 提供示例任务模板。

#### 验收标准

- 用户首次打开 30 秒内能进入项目选择；
- Provider 状态必须有明确文案；
- 任一失败状态不得只显示 error，必须给 next action。

### 9.2 Provider Health Check

#### 目标

降低多 agent 配置成本，强化 FlynnCoding 的统一控制台定位。

#### 状态模型

| 状态 | 含义 | UI 建议 |
|---|---|---|
| Available | CLI 存在且 auth 可用 | 绿色，可直接使用 |
| Not installed | 未检测到 CLI | 灰色，提供安装链接 |
| Auth required | 已安装但未登录 | 黄色，提供登录命令 |
| Version outdated | 版本过旧 | 黄色，提示升级 |
| Error | 检测失败 | 红色，展示诊断详情 |

### 9.3 Streaming Experience Optimization

#### 目标

让 AI 回复过程更连续、更即时，减少长回复卡顿。

#### 关键方向

- 降低 backend flush interval；
- 降低 Windows delta coalesce；
- 减少 frontend realtime delta batching；
- 优化 Markdown live rendering；
- 为 reducer text merge 增加快速路径。

#### 验收标准

- 视觉输出不再明显“一批一批蹦”；
- 长回复期间主线程卡顿明显减少；
- 不破坏终态事件 flush；
- 不破坏 Markdown 最终渲染正确性。

### 9.4 Task Completion Report

#### 目标

让用户在任务结束时获得可审查、可决策的结果。

#### 内容结构

```text
任务结果
- 完成事项
- 修改文件
- 执行命令
- 验证结果
- 风险提示
- 建议下一步
```

#### 推荐操作

- Continue fixing
- Review diff
- Run checks
- Commit changes
- Create PR
- Discard changes（高风险，需要确认）

### 9.5 Review before Commit

#### 目标

把 AI coding 任务真正闭环到 Git workflow，同时保持用户控制权。

#### 功能要求

- 展示 changed files；
- 支持按文件查看 diff；
- 标注高风险变更；
- 展示已执行检查；
- 支持生成 commit message；
- 提交前必须保留用户确认。

---

## 10. 竞品对比摘要

> 注：以下为基于公开常识和产品形态的 PM 视角对比，未做专项市场调研。

| 维度 | FlynnCoding | Cursor | Claude Code | Codex CLI / OpenCode |
|---|---|---|---|---|
| 核心形态 | Desktop Agent Cockpit | AI IDE | CLI Agent | CLI Agent |
| 强项 | 多 agent、本地优先、可审计 | 编辑器集成强 | 模型能力强 | 自动化能力强 |
| 弱项 | 产品主线需收敛 | 非本地 agent 控制台定位 | CLI 门槛高 | CLI 门槛高 |
| 差异化机会 | 统一控制多个 CLI agent | 编辑器体验 | 原生 agent 能力 | 原生 CLI 能力 |
| 建议 | 不做 IDE 替代，做 agent 控制台 | 避免正面竞争 | 做 GUI 操作层 | 做统一编排层 |

### 10.1 必须有

- 稳定 chat / task 执行；
- 文件 diff；
- command visibility；
- provider setup；
- Git workflow；
- 错误恢复引导。

### 10.2 差异化

- 多 AI coding CLI 统一控制；
- 本地优先与隐私可信；
- Agent 行为审计；
- 任务结束 report；
- 多 agent 结果对比（后续）。

### 10.3 可忽略或后置

- 复杂项目管理；
- 大而全 plugin marketplace；
- 类 IDE 的完整编辑器替代；
- 过早商业化功能。

---

## 11. 增长策略（AARRR）

| 阶段 | 当前状态 | 瓶颈 | 建议行动 | 预期效果 |
|---|---|---|---|---|
| Acquisition | GitHub / 开源传播 | 定位还不够锋利 | README 强化 “Claude Code GUI / Codex GUI” | 提高搜索与转化 |
| Activation | 安装后使用 | 首次配置复杂 | First-run setup wizard | 提高首次任务完成率 |
| Retention | 多项目与任务历史 | 回访理由需强化 | 最近任务、project memory、task summary | 提高周留存 |
| Revenue | 暂无明确模式 | 开源产品商业化不确定 | 先不急变现，验证留存 | 降低方向风险 |
| Referral | Demo 展示不足 | 传播素材弱 | GIF / video / before-after 对比 | 提高分享率 |

---

## 12. 商业模式建议

当前阶段建议：**先做开源增长，不急于商业化。**

潜在模式：

| 模式 | 说明 | 适合阶段 |
|---|---|---|
| Open-source core | 核心本地功能开源 | 当前 |
| Pro features | 多 agent compare、团队协作、高级审计 | v1.x 后 |
| Enterprise local deployment | 企业内网、本地合规、审计日志 | 产品稳定后 |
| Plugin ecosystem | 插件市场分发 | 生态成熟后 |

### 不建议当前做

- 广告；
- 强制云账号；
- 过早订阅墙；
- 复杂团队协作。

---

## 13. 数据埋点建议

若未来引入 telemetry，建议遵守 local-first 和 privacy-first 原则，可默认本地统计，云端上传需 opt-in。

| 指标 | 采集方式 | 用途 | 优先级 |
|---|---|---|---|
| workspace_open_success | 本地事件 | 激活漏斗 | P0 |
| provider_health_status | 本地事件 | 配置问题定位 | P0 |
| first_task_started | 本地事件 | 激活分析 | P0 |
| first_task_completed | 本地事件 | 核心转化 | P0 |
| task_duration | 本地事件 | 性能与体验 | P1 |
| changed_files_count | 本地事件 | 任务价值判断 | P1 |
| commands_run_count | 本地事件 | agent 行为分析 | P1 |
| task_failed_reason | 本地事件 | 错误优化 | P1 |
| commit_created | 本地事件 | 工作流闭环 | P1 |
| streaming_latency_sample | 性能事件 | 体验优化 | P1 |

---

## 14. 风险评估

| 风险类型 | 具体风险 | 概率 | 影响 | 缓解方案 |
|---|---|---:|---:|---|
| 产品风险 | 功能过多导致用户不知所措 | 高 | 高 | 收敛首页与核心路径 |
| 技术风险 | CLI provider 接口变化 | 中 | 高 | 做 provider compatibility layer 与版本检测 |
| 体验风险 | streaming 卡顿影响体感 | 高 | 高 | v0.6 优先修复 |
| 信任风险 | AI 自动改代码不可控 | 中 | 高 | 强化 diff、command audit、confirm gate |
| 市场风险 | Cursor / IDE agent 集成加强 | 高 | 中 | 避免正面竞争，聚焦 CLI agent cockpit |
| 运营风险 | 多平台打包和兼容成本高 | 中 | 中 | 优先打磨 Windows/macOS 主路径 |
| 合规风险 | 本地项目代码与隐私 | 中 | 高 | 默认 local-first，远程上传 opt-in |

---

## 15. RICE 优先级排序

评分说明：Reach × Impact × Confidence ÷ Effort。数值为 PM 估算，用于排序，不代表精确工期。

| 功能 | Reach | Impact | Confidence | Effort | Score | 版本建议 |
|---|---:|---:|---:|---:|---:|---|
| 修复 streaming latency | 9 | 9 | 9 | 4 | 182.25 | v0.6 |
| Provider health check | 8 | 9 | 8 | 5 | 115.2 | v0.6 |
| Task Completion Report | 8 | 8 | 8 | 5 | 102.4 | v0.6 |
| First-run setup wizard | 7 | 9 | 8 | 6 | 84 | v0.7 |
| Review before commit | 7 | 8 | 8 | 6 | 74.7 | v0.8 |
| README demo GIF / positioning | 8 | 6 | 8 | 3 | 128 | v0.6 |
| 多 Agent 对比 | 5 | 8 | 6 | 8 | 30 | v0.9+ |
| Plugin market 强化 | 3 | 6 | 5 | 9 | 10 | v1.x+ |

---

## 16. 版本规划

### 16.1 v0.6：核心体验修复版

目标：让产品“顺”和“可信”。

范围：

- 修复流式输出延迟；
- 优化长回复 Markdown live rendering；
- 增加任务完成总结；
- 优化 Provider 状态展示；
- 清理品牌和命名不一致问题；
- README 增加更明确的 positioning 和 demo 素材。

验收：

- 流式输出不再明显批量跳动；
- 每个任务结束有 summary；
- Provider 状态清晰；
- README 能在 30 秒内说明产品价值。

### 16.2 v0.7：首次体验版

目标：让新用户快速完成第一件事。

范围：

- First-run setup wizard；
- CLI 自动检测；
- Provider 配置引导；
- 内置任务模板；
- 环境失败修复建议。

验收：

- 首次任务完成路径不超过 3 分钟；
- 配置失败有明确 next action；
- 新用户无需阅读长文档即可开始。

### 16.3 v0.8：审查工作流版

目标：让 AI 改代码更可控。

范围：

- Diff Review 面板；
- Command audit；
- 高风险操作确认；
- Git 提交流程增强；
- Task report 导出。

验收：

- 用户能清楚看到 AI 改了什么；
- 提交前有 review checklist；
- 高风险操作不会静默执行。

### 16.4 v1.0：稳定发布版

目标：形成清晰公开产品形态。

范围：

- Windows/macOS/Linux 安装体验完善；
- release pipeline 稳定；
- 文档完善；
- 官网或 GitHub landing 页面；
- 基础本地指标面板；
- 稳定的核心 agent workflow。

验收：

- 非开发者也能下载安装使用；
- 核心路径稳定；
- README、screenshot、demo video 足够支持传播。

---

## 17. 产品原则

1. **用户价值优先于功能数量。**
2. **核心路径优先于高级能力。**
3. **AI 的每一步都应该可见、可解释、可回滚。**
4. **配置失败必须给修复建议。**
5. **本地优先与隐私可信是基础要求。**
6. **做减法比做加法更重要。**
7. **不做完整 IDE 替代，聚焦 AI Coding Agent 控制台。**

---

## 18. 明确不做

当前阶段建议明确不做：

- 不做完整 IDE 替代；
- 不做复杂团队项目管理；
- 不做强制云同步；
- 不做广告变现；
- 不做过早的 plugin marketplace 扩张；
- 不把高级功能放在新用户主路径上。

---

## 19. 结论

FlynnCoding 的方向成立，最有价值的定位不是“另一个 AI Chat App”，也不是“另一个 IDE”，而是：

> 本地优先、可视化、可审计的 AI Coding Agent 工作台。

下一阶段的产品重点应从“功能扩张”转向“产品化打磨”：

1. 修复流式输出与性能体感；
2. 缩短首次体验路径；
3. 强化任务结束总结与 review before commit；
4. 收敛首页和侧边栏，让用户更快理解主线；
5. 统一品牌叙事和传播材料。

只要这几件事做好，FlynnCoding 会从“功能很多的个人工具”进化为“可被更多开发者持续使用的 AI coding cockpit”。
