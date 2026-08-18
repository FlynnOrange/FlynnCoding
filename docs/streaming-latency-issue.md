# 流式输出延迟问题分析

## 现象

聊天流式输出不平滑，表现为"一批一批蹦"而非 token-by-token 连续吐字。长回复时主线程卡顿明显。

---

## 根因

从 CLI 进程 stdout 到前端 DOM，共有 **五层时间缓冲串联**，每层都在攒批。最坏情况下延迟叠加 150-300ms。

| 层 | 文件 | 位置 | 延迟 | 默认 |
|---|---|---|---|---|
| A. Windows text delta 合并 | `src-tauri/src/engine/claude.rs` | L1211-1216 | 32ms | Windows 开 |
| B. 后端事件批量 flush | `src-tauri/src/event_sink.rs` | L12, L66 | 40ms | 开 |
| C. 前端分块派发 | `src/features/app/hooks/useAppServerEvents.ts` | L2761 | setTimeout(0) per 64 events | 开 |
| D. 实时 delta 再批 | `src/features/threads/hooks/useThreadItemEvents.ts` | L195, L570 | 12ms | 开 |
| E. Markdown 节流 | `src/features/messages/components/Markdown.tsx` | L1449, L1487 | 48-220ms | 开 |

---

## 逐层分析

### 层 A — Windows text delta 合并（32ms）

**文件：** `src-tauri/src/engine/claude.rs`

```rust
const CLAUDE_TEXT_DELTA_COALESCE_WINDOW_MS: u64 = 32;
```

- L177：定义 32ms 合并窗口
- L188-262：`BufferedClaudeTextDelta` 结构体，累积连续 `TextDelta`
- L1211-1216：Windows 下启用 32ms 窗口，macOS/Linux 为 `Duration::ZERO`
- L1405：TextDelta 事件不立即 emit，而是 `push_with_timing` 后 `continue`
- L742-763：`flush_buffered_text_delta` 合并成一条 emit

**问题：** Windows 上多个 delta 被攒成一条，最多等 32ms。

---

### 层 B — 后端事件批量 flush（40ms）⚠️ 最大瓶颈

**文件：** `src-tauri/src/event_sink.rs`

```rust
const BATCH_FLUSH_INTERVAL_MS: u64 = 40;
```

- L12：定义 40ms flush 间隔
- L48-86：`BatchedTauriEventSink`，按 workspace 维护 `VecDeque`
- L66-83：后台 `tokio::spawn` 每 40ms tick 一次，每个 workspace emit 一批 `Vec<AppServerEvent>`
- L141-162：`emit_app_server_event` 推入 deque；终态事件（turn/completed 等）立即 flush
- L223-229：`Batched` 是默认模式
- L176-188：环境变量 `FLYNNCODING_APP_SERVER_EVENT_BATCH` 默认 `1`（开）

**问题：** 每个 delta 最多等 40ms 才过 IPC。与层 A 叠加后，token 实际 72ms 一批到达前端。

**测试断言：** L307-310 断言 interval 在 `[32, 50]` 区间内，属于有意设计。

---

### 层 C — 前端分块派发

**文件：** `src/features/app/hooks/useAppServerEvents.ts`

- L261：`DEFAULT_APP_SERVER_EVENT_BATCH_CHUNK_SIZE = 64`
- L2723-2774：`dispatchAppServerEventBatch`
  - L2728：先 `coalesceAppServerEventBatch`
  - 然后按 64 个一组处理
  - L2761：每块之间 `setTimeout(processNextChunk, 0)`
- L360-380：`buildCoalescibleAppServerEventKey` — **只合并** heartbeat / tokenUsage / compacting / diff / rateLimits
- **agentMessage delta 不合并**（default 返回 `null`），每个 delta 单独 dispatch

**问题：** 40ms 批量里的多个 delta 到达前端后逐个 dispatch，但用户视觉上是一批一起出现，然后空 40ms，产生 bursty 节奏。

---

### 层 D — 实时 delta 再批（12ms）

**文件：** `src/features/threads/hooks/useThreadItemEvents.ts`

```typescript
const REALTIME_DELTA_BATCH_FLUSH_MS = 12;
```

- L195：定义 12ms flush
- L1149-1210：`onAgentMessageDelta` 不直接 dispatch，而是 `enqueueRealtimeDeltaOperation`
- L559-575：推入 `pendingRealtimeDeltaOpsRef`，若无 timer 则 `setTimeout(flush, 12)`
- L527-557：`flushRealtimeDeltaOps` 清空队列逐个 `applyRealtimeDeltaOperation`
- L561-564：若 `realtimeBatching` flag 为 false 则立即 dispatch

**问题：** 在层 B 的 40ms 批量之上再加 12ms 延迟，冗余。层 C 的分块已经覆盖了 dispatch 频率控制。

---

### 层 E — Markdown 节流（48-220ms）

**文件：** `src/features/messages/components/Markdown.tsx`

- L1449：默认 `streamingThrottleMs = 80`
- L1487-1526：throttle timer 最多每 `streamingThrottleMs` 更新一次 `throttledValue`
- L1461-1470 注释：存在是为了"减少 ReactMarkdown 重新 parse 阻塞主线程"
- L1453：`progressiveReveal` 默认 false
- L1546-1651：开启后按 28-112ms 自适应步进逐步显示

**复杂度判定文件：** `src/features/messages/components/messagesStreamingComplexity.ts`

- L6：`LIVE_ASSISTANT_MARKDOWN_THROTTLE_MS = 48`（基线）
- L8-11：Codex 分级 80/120/160/220ms
- L121-159：`resolveAssistantMessageStreamingThrottleMs` 根据内容复杂度选择
- L161-174：reasoning 180ms live / 80ms non-live

**渲染路径：** `Markdown.tsx` L2016-2057

- `liveRenderMode === "lightweight"` → `<LightweightMarkdown>`（增量块缓存，快）
- `liveRenderMode === "full"` → `<FullMarkdownRuntime>`（完整 ReactMarkdown，每次节流 tick 全量 re-parse）

**轻量模式触发条件：** `MessagesRows.tsx` L1075-1084

- `useLightweightStreamingMarkdown` 需要满足长度/复杂度阈值才会启用
- 普通长度的 Claude 消息默认走 `full`（最慢路径）

**问题：** 48ms 基线节流 + 全量 re-parse = 长消息卡顿。220ms 的 Codex huge 模式更严重。

---

## 附带问题：reducer 全量文本合并 O(n²)

**文件：** `src/features/threads/hooks/threadReducerTextMerge.ts`

- L684-758：`mergeAgentMessageText` — 每次 delta flush 都对**完整已累积文本**执行：
  - `collapseRepeatedAssistantEcho`
  - `stripLeadingEchoFromSnapshot`
  - `sanitizeTinyLeadingBreakDelta`
  - `collapseNearDuplicateParagraphRepeats`
  - `compactComparableStreamingText`（JSON.stringify 比较）
  - `getMarkdownInlineCodeInfo`
  - 共享前缀扫描
  - 尾锚匹配
  - 偏移快照检测

**文件：** `src/features/threads/hooks/useThreadsReducer.ts`

- L1099-1184：`case "appendAgentDelta"`
- L1140：调用 `mergeAgentMessageText(existing.text, action.delta)` 而非 `existing.text + delta`
- L1106：每次 delta 创建新的 `itemsByThread[threadId]` 数组
- L1151-1156：每次 delta 创建新的 item 对象

**问题：** 长消息下 O(n²) 总开销。这是层 D 和层 E 存在的原因——用延迟来掩盖 reducer 开销。

---

## 完整数据路径

```
CLI 进程 stdout
  ↓ BufReader::lines()（行缓冲）           claude.rs:1200
  ↓ parse_claude_stream_json_line          claude.rs:1319
  ↓ convert_event → EngineEvent::TextDelta claude.rs:1385
  ↓ 层 A: 32ms 合并                        claude.rs:1405 → 742
  ↓ broadcast::send                        claude.rs:735
  ↓ forwarder 转换                         daemon_state.rs:1063
  ↓ 层 B: 40ms 批量 flush                  event_sink.rs:141 → 66
  ↓ tauri emit("app-server-event-batch")   event_sink.rs:78
  ↓ listen (前端)                          events.ts:174
  ↓ 排队 queuedBatches                     useAppServerEvents.ts:2850
  ↓ 层 C: 64 个一组 setTimeout(0)          useAppServerEvents.ts:2761
  ↓ dispatchAppServerEvent                 useAppServerEvents.ts:2754
  ↓ onAgentMessageDelta                    useThreadItemEvents.ts:1149
  ↓ 层 D: 12ms 再批                        useThreadItemEvents.ts:570
  ↓ dispatch("appendAgentDelta")           useThreadsReducer.ts:1140
  ↓ mergeAgentMessageText (O(n) 全量)      threadReducerTextMerge.ts:684
  ↓ 新数组 + 新 item                       useThreadsReducer.ts:1106,1151
  ↓ <Markdown streamingThrottleMs=...>     MessagesRows.tsx:1308
  ↓ 层 E: 48-220ms 节流                    Markdown.tsx:1487
  ↓ LightweightMarkdown 或 FullMarkdown    Markdown.tsx:2023/2040
  ↓ DOM
```

---

## 修复建议

### 方案一：最小改动（调参数）

| 改动 | 文件 | 当前值 | 目标值 |
|---|---|---|---|
| 后端 flush interval | `event_sink.rs:12` | 40ms | 16ms |
| Windows delta 合并 | `claude.rs:177` | 32ms | 8ms |
| 前端 realtime delta 批 | `useThreadItemEvents.ts:195` | 12ms | 0（直通） |
| Markdown 基线节流 | `messagesStreamingComplexity.ts:6` | 48ms | 32ms |
| Markdown 默认走 lightweight | `MessagesRows.tsx:1075-1084` | 条件判断 | 默认 lightweight |

预期效果：端到端延迟从 150-300ms 降到 40-80ms，基本消除"一批一批蹦"。

### 方案二：结构性优化（推荐）

在方案一基础上：

1. **`mergeAgentMessageText` 加快速路径**
   - 最常见情况：delta 就是纯追加
   - 检测：如果 `!existing.text.endsWith(delta)` 且 `existing.text + delta` 无重叠 → 直接拼接
   - 跳过所有检测逻辑
   - 只有检测到 cumulative snapshot（Claude 偶尔发送）时才走完整 merge

2. **delta 不再走 reducer 全量 copy**
   - 用 mutable ref 追加文本
   - 只在 throttle tick 时触发 React re-render
   - 避免每个 delta 创建新数组 + 新对象

3. **后端 text delta 不进批量队列**
   - `event_sink.rs` 对 `TextDelta` 类型走独立快速通道
   - 立即 emit，不等待 40ms tick
   - 其他事件（heartbeat / tokenUsage 等）继续走批量

4. **Markdown 始终用 lightweight 模式流式渲染**
   - 流式期间用 `LightweightMarkdown`（增量块缓存）
   - 流式结束后一次性切换到 `FullMarkdownRuntime` 做最终渲染

---

## 相关文件清单

| 文件 | 说明 |
|---|---|
| `src-tauri/src/engine/claude.rs` | CLI 进程 spawn、stdout 读取、delta 合并 |
| `src-tauri/src/engine/claude_forwarder.rs` | 事件转发、累积文本、心跳 |
| `src-tauri/src/event_sink.rs` | 后端批量 emit（40ms） |
| `src-tauri/src/bin/flynncoding_daemon/daemon_state.rs` | session subscribe → forwarder → event_sink |
| `src-tauri/src/engine/claude_stream_helpers.rs` | JSON 行解析、文本合并、工具输入 |
| `src/services/events.ts` | 前端 Tauri listen 封装 |
| `src/features/app/hooks/useAppServerEvents.ts` | 批量接收、分块派发、coalesce |
| `src/features/threads/hooks/useThreadItemEvents.ts` | 12ms delta 再批、shadow transcript |
| `src/features/threads/hooks/useThreadsReducer.ts` | appendAgentDelta reducer |
| `src/features/threads/hooks/threadReducerTextMerge.ts` | 全量文本合并逻辑 |
| `src/features/messages/components/Markdown.tsx` | Markdown 节流、lightweight/full 切换 |
| `src/features/messages/components/messagesStreamingComplexity.ts` | 节流参数选择 |
| `src/features/messages/components/MessagesRows.tsx` | lightweight 模式触发条件 |
| `src/features/messages/components/LiveMarkdown.tsx` | lightweight 增量块解析器 |
| `src/features/app/hooks/realtimePerfFlags.ts` | 性能 flag 默认值 |
