# FlynnCoding CLI — 独立 AI Agent Runtime

> 状态：需求记录 / 调研阶段
> 创建：2026-08-18
> 负责人：飞哥

---

## 1. 背景与动机

### 现状

FlynnCoding 目前是 Tauri 桌面应用，通过 spawn 外部 CLI（`claude -p`、`codex`、`gemini`、`opencode`）来执行 AI coding 任务。自身不直接调 LLM API，不自己执行工具，是外部 CLI 的调度层。

ZCode 不同——ZCode 有自己的 runtime，自己调 API、自己执行工具、自己管 session，不依赖外部 CLI 进程。

### 目标

飞哥要的是一个独立的 Rust CLI，像 ZCode 一样拥有自己的 runtime：

- 自己调 LLM API（兼容 OpenAI / Anthropic endpoint）
- 自己执行工具（Read / Edit / Write / Bash / Agent / WebFetch / WebSearch）
- 自己管 session（JSONL 持久化）
- 不依赖外部 `claude` / `codex` CLI
- 交互模式：单次命令 + 交互式 REPL

### 核心原则

**不从零造轮子**——基于成熟开源项目 fork 改造，而不是自己写一整套 runtime。

---

## 2. 开源项目调研

### 2.1 Codex CLI (OpenAI)

- **仓库**：https://github.com/openai/codex
- **语言**：Rust
- **协议**：Apache-2.0
- **架构**：
  - 自己的 LLM client（OpenAI Responses API）
  - 自己的工具系统（shell_exec、file read/write、apply_patch）
  - 自己的 session 管理（JSONL）
  - TUI 交互界面
  - sandbox 沙箱执行（seatbelt on macOS, landlock on Linux）
  - MCP 支持
- **可复用部分**：
  - LLM client 架构 → 改造成多 provider 兼容
  - 工具执行框架 → 扩展更多工具
  - Session JSONL 格式
  - TUI / REPL 交互层
  - sandbox 沙箱
- **改造点**：
  - 去掉 OpenAI 专属逻辑，改成 OpenAI/Anthropic 兼容
  - 接入 FlynnCoding 的 config.json provider 体系
  - 加上 FlynnCoding 的 workspace / session 管理命令
  - 对齐 FlynnCoding 的 session 存储路径（`~/.flynncoding/sessions/`）

### 2.2 其他候选

| 项目 | 语言 | 特点 | 备注 |
|------|------|------|------|
| OpenCode | Go | 多 provider、TUI | 非 Rust，改造成本高 |
| Gemini CLI | TypeScript | Google 官方 | 非 Rust |
| Claude Code | 闭源 | Anthropic 官方 | 不可 fork |
| Aider | Python | git 集成强 | 非 Rust |

**结论**：Codex CLI 是最佳 fork 基座——Rust、Apache-2.0、架构完整、社区活跃。

---

## 3. 功能需求

### 3.1 LLM API 兼容

- [ ] OpenAI-compatible（`/v1/chat/completions`）—— OpenAI / DeepSeek / GLM / OpenRouter
- [ ] Anthropic-compatible（`/v1/messages`）—— Anthropic / 反代 endpoint
- [ ] 从 `~/.flynncoding/config.json` 读取 provider 配置
- [ ] `--provider <id>` 命令行指定 provider
- [ ] `--model <name>` 命令行指定模型
- [ ] 流式输出（SSE）

### 3.2 工具系统

- [ ] Read — 文件读取，支持 offset/limit
- [ ] Edit — 精确字符串替换
- [ ] Write — 创建/覆盖文件
- [ ] Glob — 文件名匹配搜索
- [ ] Grep — 内容搜索（正则/字面量）
- [ ] Bash — shell 命令执行，超时控制
- [ ] Agent — 子 agent 递归调用
- [ ] WebFetch — URL 抓取转 markdown
- [ ] WebSearch — 搜索引擎查询

### 3.3 交互模式

- [ ] 单次命令：`flynncoding-cli "帮我写个函数"`
- [ ] 交互式 REPL：`flynncoding-cli` 进入多轮对话
- [ ] REPL 内置命令：`/help` `/clear` `/model` `/provider` `/exit`
- [ ] `--resume <session_id>` 恢复历史 session
- [ ] `--continue` 恢复最近 session

### 3.4 权限系统

- [ ] `full-access` — 跳过所有确认
- [ ] `default` — 文件写入/Bash 需用户 y/N 确认
- [ ] `read-only` — 只允许 Read/Glob/Grep/WebFetch
- [ ] `--permission <mode>` 命令行指定

### 3.5 管理命令

- [ ] `workspace list / show / add / remove / rename`
- [ ] `session list / show / delete / search`
- [ ] `engine list / status`
- [ ] `config get / set / list-providers / use-provider`

### 3.6 Session 存储

- [ ] 格式：JSONL，与现有 Claude session 格式兼容
- [ ] 路径：`~/.flynncoding/sessions/{session_id}.jsonl`
- [ ] 每行一条消息（user / assistant / tool）
- [ ] 支持 resume / continue

### 3.7 配置兼容

- [ ] 读写 `~/.flynncoding/config.json`（CodemossConfig）
- [ ] 读写 `%APPDATA%/com.flynncoding.app/settings.json`（AppSettings 子集）
- [ ] 读写 `%APPDATA%/com.flynncoding.app/workspaces.json`（WorkspaceEntry[]）
- [ ] 路径解析与现有 Tauri app 一致

---

## 4. 技术方案

### 4.1 基座选择

**Fork Codex CLI (OpenAI)**，基于其 Rust 代码改造。

理由：
- Rust + Apache-2.0，无许可证障碍
- 已有完整的 LLM client / 工具系统 / session 管理 / TUI
- 改造成本远低于从零写
- 社区活跃，可持续 merge 上游

### 4.2 改造路线

```
codex CLI (fork)
  │
  ├── LLM Client 层
  │   ├── 保留：SSE 流式解析、消息格式
  │   ├── 改造：去掉 OpenAI Responses API 专属逻辑
  │   └── 新增：OpenAI-compatible + Anthropic-compatible 双格式
  │
  ├── 工具系统
  │   ├── 保留：shell_exec、file read/write、apply_patch、sandbox
  │   ├── 改造：工具名称和参数对齐 FlynnCoding 习惯（Read/Edit/Write/Glob/Grep/Bash）
  │   └── 新增：Agent（子 agent）、WebFetch、WebSearch
  │
  ├── Session 管理
  │   ├── 保留：JSONL 格式、resume 逻辑
  │   ├── 改造：存储路径改到 ~/.flynncoding/sessions/
  │   └── 新增：与现有 Claude/Codex session 互读
  │
  ├── 配置系统
  │   ├── 保留：TOML 配置读取
  │   ├── 新增：读写 ~/.flynncoding/config.json（provider 选择）
  │   └── 新增：读写 workspaces.json
  │
  ├── 交互层
  │   ├── 保留：TUI / REPL
  │   ├── 改造：brand 改成 FlynnCoding
  │   └── 新增：管理命令（workspace/session/engine/config）
  │
  └── 沙箱
      ├── 保留：seatbelt (macOS) / landlock (Linux)
      └── Windows：需要评估替代方案
```

### 4.3 仓库结构（预计）

```
crates/flynncoding-cli/          # fork from codex，改造后的 CLI
├── Cargo.toml
├── src/
│   ├── main.rs
│   ├── cli.rs                   # clap 命令定义
│   ├── repl.rs                  # 交互式 REPL
│   ├── runtime/
│   │   ├── mod.rs               # 消息循环
│   │   ├── session.rs           # JSONL 持久化
│   │   └── conversation.rs      # 消息格式
│   ├── llm/
│   │   ├── mod.rs               # LlmProvider trait
│   │   ├── openai_compat.rs     # /v1/chat/completions
│   │   └── anthropic_compat.rs  # /v1/messages
│   ├── tools/
│   │   ├── mod.rs               # Tool trait + registry
│   │   ├── read.rs
│   │   ├── edit.rs
│   │   ├── write.rs
│   │   ├── glob.rs
│   │   ├── grep.rs
│   │   ├── bash.rs
│   │   ├── agent.rs
│   │   ├── webfetch.rs
│   │   └── websearch.rs
│   ├── config/                  # FlynnCoding config 读写
│   ├── manage/                  # 管理命令
│   ├── paths.rs
│   └── error.rs
└── tests/
```

---

## 5. 实施计划

### Phase 0：调研与准备
- [ ] Clone codex CLI 源码，深入阅读架构
- [ ] 评估各模块可复用度
- [ ] 确定 fork 策略（完整 fork vs 选择性 cherry-pick）
- [ ] 评估 Windows sandbox 方案

### Phase 1：核心闭环
- [ ] Fork / 初始化 crate
- [ ] 改造 LLM client（OpenAI-compatible + SSE）
- [ ] 实现 Read 工具
- [ ] 实现消息循环（user → LLM → tool → LLM → response）
- [ ] 实现 session JSONL 持久化
- [ ] 单次命令模式跑通

### Phase 2：工具完善
- [ ] Edit / Write / Glob / Grep
- [ ] Bash（含超时、cwd）
- [ ] WebFetch / WebSearch
- [ ] Agent（子 agent 递归）

### Phase 3：交互 + 兼容
- [ ] 交互式 REPL
- [ ] Anthropic-compatible LLM client
- [ ] Permission 系统
- [ ] Session resume / continue
- [ ] config.json / workspaces.json 读写
- [ ] 管理命令

### Phase 4：打磨
- [ ] 流式输出渲染
- [ ] Windows sandbox
- [ ] --help 文档
- [ ] 测试覆盖

---

## 6. 依赖关系

### 预计 Cargo 依赖

| crate | 用途 |
|-------|------|
| clap | CLI 参数解析 |
| tokio | 异步 runtime |
| reqwest | HTTP client |
| serde / serde_json | 序列化 |
| rustyline | REPL readline |
| ignore | .gitignore 感知 glob |
| regex | Grep |
| which | CLI binary 探测 |
| dirs | 跨平台路径 |
| chrono | 时间戳 |
| uuid | session ID |
| anyhow | 错误处理 |

> 注：实际依赖以 codex CLI fork 后保留的为准，上面是增量预估。

---

## 7. 不做的事

- 不修改现有 Tauri 应用代码
- 不依赖 flynncoding_lib
- 不 spawn 外部 CLI（claude/codex/gemini）
- 第一版不做 MCP 协议
- 第一版不做 context compaction
- 第一版不做 parallel tool execution（串行执行）

---

## 8. 决策记录

| 日期 | 决策 | 理由 |
|------|------|------|
| 2026-08-18 | 完整 runtime，非管理型 CLI | 飞哥要的是自己的 agent runtime，不是调度别人 CLI |
| 2026-08-18 | Fork Codex CLI 改造，非从零写 | 站在巨人肩膀上，Rust + Apache-2.0 + 架构完整 |
| 2026-08-18 | 兼容 API（OpenAI + Anthropic） | 复用现有 config.json provider 体系 |
| 2026-08-18 | 单次命令 + REPL 两种模式 | 飞哥确认两种都要 |
| 2026-08-18 | 先建需求文档，不急实现 | 飞哥指示：耗时优化，先记录需求 |

---

## 9. 待确认

- [ ] Codex CLI fork 的具体策略（完整 fork vs cherry-pick 模块）
- [ ] Windows sandbox 替代方案（codex 只有 macOS seatbelt + Linux landlock）
- [ ] 是否保留 codex 的 TUI 还是换成纯 REPL
- [ ] 是否需要与现有 Claude/Codex session 文件互读
- [ ] 二进制名称（`flynncoding-cli`？`fc`？其他？）
