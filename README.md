<div align="center">

# FlynnCoding

<img width="120" alt="FlynnCoding icon" src="./icon.png" />

**English** · [简体中文](./README.zh-CN.md)

</div>

**FlynnCoding** is a desktop client for AI coding. It takes command-line AI coding tools like Claude Code, Codex CLI, and OpenCode, and wraps them in a friendly graphical interface.

No more staring at a black terminal. Open FlynnCoding, pick a project, and chat with AI to write code, fix bugs, and commit to Git. Which files the AI touched, which commands it ran, how much it cost — everything is visible at a glance.

The app is built with **Tauri 2 + React 19 + TypeScript + Rust**. All your data stays on your own machine, and it runs on macOS, Windows, and Linux.

> This is a personal fork of [desktop-flynncoding](https://github.com/zhukunpenglinyutong/desktop-flynncoding), rebranded and adapted for self-use.

<img src="./docs/banner.png" alt="FlynnCoding screenshot" width="800" />

---

## Features

- **Multiple AI engines**: Claude Code, Codex CLI, and OpenCode — switch anytime, or mix them within the same project.
- **Coding-focused chat**: `@` file references, slash commands, pasted images, attachments; file edits, shell commands, and reads show up as live cards; messages support rewind and fork; voice dictation and prompt enhancer built in.
- **Dev panels**: file tree, built-in terminal, Git panel (stage, commit with AI messages, branches, worktrees, diffs, history), and global search.
- **Task management**: plan panel, kanban board, task center, and intent canvas.
- **Project intelligence**: project map (interactive knowledge graph), project memory, context ledger, and usage stats with monthly budget cap.
- **Extensions**: MCP / Skills / Plugin markets, browser agent, 15+ themes, bilingual UI (English / Chinese), and customizable keyboard shortcuts.

For what changed in each release, see [CHANGELOG.md](./CHANGELOG.md).

---

## Getting it running

### Prepare your environment

| Tool | Version | What for |
| --- | --- | --- |
| [Node.js](https://nodejs.org/) | 20 or newer | Runs the frontend |
| [Rust](https://rustup.rs/) | stable (install via rustup) | Compiles the backend |
| [CMake](https://cmake.org/download/) | any recent version | Builds some dependencies |

Each OS needs a bit of extra prep (these are Tauri framework requirements — see the [official Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)):

- **macOS**: `xcode-select --install`; `brew install cmake`.
- **Windows**: Microsoft C++ Build Tools and WebView2 (Windows 11 ships with WebView2).
- **Linux**: install `webkit2gtk` and friends — copy the commands from the Tauri docs.

### Install and start

```bash
npm install

# macOS / Linux
npm run tauri:dev

# Windows
npm run tauri:dev:win
```

Notes:
- **You must use npm**. pnpm and yarn are blocked by a script (so everyone gets identical dependency versions).
- The first launch compiles the entire Rust backend and can take a few minutes.
- An environment self-check (`doctor`) runs before startup. If it fails, run `npm run doctor`.
- The frontend runs on port `1420`. Only touching the UI? `npm run dev` runs the frontend alone in a browser.

### Building installers

```bash
npm run build:mac-arm64      # macOS Apple Silicon
npm run build:mac-x64        # macOS Intel
npm run build:mac-universal  # macOS Universal
npm run build:win-x64        # Windows x64
npm run build:linux-x64      # Linux x64
npm run build:linux-arm64    # Linux arm64
```

---

## Development

### Tech stack

| Part | Technology |
| --- | --- |
| UI | React 19 + TypeScript + Tailwind CSS 4 |
| Build | Vite 7 |
| Desktop shell | Tauri 2 (Rust backend) |
| Tests | Vitest (frontend) + cargo test (Rust) |

### Directory layout

```text
FlynnCoding/
├── src/                    # Frontend code
│   ├── features/           # Feature modules (one folder per feature)
│   ├── components/         # Shared UI components
│   ├── services/           # Business logic; tauri.ts is the frontend↔Rust bridge
│   ├── i18n/               # English / Chinese UI strings
│   ├── styles/             # Global styles
│   └── lib/ utils/         # Utility functions
├── src-tauri/              # Rust backend
├── scripts/                # Build, check, and diagnostic scripts
└── docs/                   # Architecture docs, performance baselines
```

### Everyday commands

| Command | What it does |
| --- | --- |
| `npm run tauri:dev` | Start the full app (dev mode) |
| `npm run dev` | Frontend only (browser debugging) |
| `npm run lint` | Code style check |
| `npm run typecheck` | TypeScript type check |
| `npm run test` | Run unit tests |
| `npm run test:watch` | Watch mode |

### Coding rules

1. Run `npm run lint && npm run typecheck && npm run test` before committing.
2. UI text must go through i18n (both English and Chinese). No hardcoding.
3. Keep components inside their feature folder; promote to `src/components/` only when genuinely reused.
4. Prefix CSS classes by feature.
5. Keep files under 3000 lines (`npm run check:large-files` enforces this).
6. TypeScript strict mode — no `any`.
7. Rust file writes go through the shared atomic write in `storage.rs`.
8. Search `command_registry` before adding a new Tauri command.
9. Never commit secrets.

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/): `type(scope): what you did`.

---

## License

[MIT](./LICENSE)

FlynnCoding is a personal fork of [desktop-flynncoding](https://github.com/zhukunpenglinyutong/desktop-flynncoding). Thanks to the original author and contributors.
