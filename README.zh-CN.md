<div align="center">

# FlynnCoding

<img width="120" alt="FlynnCoding icon" src="./icon.png" />

[English](./README.md) · **简体中文**

</div>

**FlynnCoding** 是一个 AI 编码桌面客户端。它把 Claude Code、Codex CLI、OpenCode 这类命令行 AI 编码工具包进一个友好的图形界面里。

不用再盯着黑底终端。打开 FlynnCoding，选个项目，就能和 AI 聊着写代码、修 Bug、提交 Git。AI 改了哪些文件、跑了哪些命令、花了多少钱，一目了然。

应用基于 **Tauri 2 + React 19 + TypeScript + Rust** 构建。所有数据都留在你自己的机器上，支持 macOS、Windows、Linux。

> 本项目 fork 自 [desktop-flynncoding](https://github.com/zhukunpenglinyutong/desktop-flynncoding)，为自用改造版。

<img src="./docs/banner.png" alt="FlynnCoding 截图" width="800" />

---

## 功能

- **多 AI 引擎**：Claude Code、Codex CLI、OpenCode，随时切换，同一项目内可混用。
- **为编码而生的聊天框**：`@` 文件引用、斜杠命令、粘贴图片、附件；文件改动、Shell 命令、读取都以实时卡片展示；消息支持回退与分叉；内置语音听写与提示词增强。
- **开发面板**：文件树、内置终端、Git 面板（暂存、AI 生成提交信息、分支、工作树、diff、历史）、全局搜索。
- **任务管理**：计划面板、看板、任务中心、意图画布。
- **项目智能**：项目地图（交互式知识图谱）、项目记忆、上下文账本、用量统计（含月度预算上限）。
- **扩展能力**：MCP / Skills / 插件市场、浏览器代理、15+ 主题、中英双语 UI、可自定义快捷键。

各版本变更见 [CHANGELOG.md](./CHANGELOG.md)。

---

## 如何运行

### 准备环境

| 工具 | 版本 | 用途 |
| --- | --- | --- |
| [Node.js](https://nodejs.org/) | 20 或更高 | 运行前端 |
| [Rust](https://rustup.rs/) | stable（通过 rustup 安装） | 编译后端 |
| [CMake](https://cmake.org/download/) | 任意较新版本 | 构建部分依赖 |

各系统额外准备（Tauri 框架要求，见[官方前置条件](https://v2.tauri.app/start/prerequisites/)）：

- **macOS**：`xcode-select --install`；`brew install cmake`。
- **Windows**：安装 Microsoft C++ 生成工具和 WebView2（Windows 11 自带 WebView2）。
- **Linux**：安装 `webkit2gtk` 等依赖，命令照搬 Tauri 文档。

### 安装与启动

```bash
npm install

# macOS / Linux
npm run tauri:dev

# Windows
npm run tauri:dev:win
```

说明：
- **必须使用 npm**。pnpm 和 yarn 被脚本屏蔽（保证所有人依赖版本一致）。
- 首次启动会编译整个 Rust 后端，可能要几分钟。
- 启动前会跑环境自检（`doctor`）。失败就单独跑 `npm run doctor` 看提示。
- 前端跑在 `1420` 端口。只改 UI 可用 `npm run dev` 在浏览器里单独跑前端。

### 构建安装包

```bash
npm run build:mac-arm64      # macOS Apple Silicon
npm run build:mac-x64        # macOS Intel
npm run build:mac-universal  # macOS Universal
npm run build:win-x64        # Windows x64
npm run build:linux-x64      # Linux x64
npm run build:linux-arm64    # Linux arm64
```

---

## 开发

### 技术栈

| 部分 | 技术 |
| --- | --- |
| UI | React 19 + TypeScript + Tailwind CSS 4 |
| 构建 | Vite 7 |
| 桌面壳 | Tauri 2（Rust 后端） |
| 测试 | Vitest（前端）+ cargo test（Rust） |

### 目录结构

```text
FlynnCoding/
├── src/                    # 前端代码
│   ├── features/           # 功能模块（一个功能一个目录）
│   ├── components/         # 跨功能共享 UI 组件
│   ├── services/           # 业务逻辑；tauri.ts 是前端↔Rust 桥
│   ├── i18n/               # 中英文 UI 文案
│   ├── styles/             # 全局样式
│   └── lib/ utils/         # 工具函数
├── src-tauri/              # Rust 后端
├── scripts/                # 构建、检查、诊断脚本
└── docs/                   # 架构文档、性能基线
```

### 常用命令

| 命令 | 作用 |
| --- | --- |
| `npm run tauri:dev` | 启动整个应用（开发模式） |
| `npm run dev` | 仅前端（浏览器调试） |
| `npm run lint` | 代码风格检查 |
| `npm run typecheck` | TypeScript 类型检查 |
| `npm run test` | 跑单元测试 |
| `npm run test:watch` | 监听模式 |

### 编码规范

1. 提交前跑 `npm run lint && npm run typecheck && npm run test`。
2. UI 文案必须走 i18n（中英文都要），禁止硬编码。
3. 组件放在自己功能目录下，真正跨功能复用才提到 `src/components/`。
4. CSS 类名按功能加前缀。
5. 单文件不超过 3000 行（`npm run check:large-files` 强制）。
6. TypeScript 严格模式，不用 `any`。
7. Rust 写文件走 `storage.rs` 的原子写。
8. 新增 Tauri command 前先查 `command_registry`。
9. 永不提交密钥。

提交信息遵循 [Conventional Commits](https://www.conventionalcommits.org/)：`type(scope): 做了什么`。

---

## License

[MIT](./LICENSE)

FlynnCoding 是 [desktop-flynncoding](https://github.com/zhukunpenglinyutong/desktop-flynncoding) 的个人 fork，感谢原作者与贡献者。
