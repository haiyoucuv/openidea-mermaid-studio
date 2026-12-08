# Mermaid Studio for OpenIDEA

> **OpenIDEA 全离线 Mermaid 语言支持与架构图实时工作台** — Native OpenIDEA split editor (`layout = "split"`), Mermaid language registration (`%%` comments, file icons, New File templates), infinite pan/zoom canvas, Markdown multi-diagram extractor, flowchart direction flip, node search highlight, presentation mode, hand-drawn & theme styles, and SVG / high-res PNG export — 100% offline with zero host permissions.

[English](#features) | [简体中文](#功能特性)

---

## Features

- **100% Offline Mermaid v11 Engine**: Zero external network calls, zero sensitive host permissions (`code: none` pure declarative plugin).
- **Native OpenIDEA Split Editor (`layout = "split"`)**: Open any `.mmd` / `.mermaid` file to edit with **OpenIDEA's own native code editor on the left** (full IDE keybindings, search/replace, multi-cursor, undo/redo, Git diff) while Mermaid Studio live-renders on the right via bi-directional `document.get` / `document.onChange` / `document.replace` sync.
- **Mermaid Language, Native WASM Highlighting, Outline & Folding**: Ships a dedicated zero-permission Rust → WASM `syntax-provider` for true Mermaid syntax highlighting (flowchart, sequence, ER, Gantt, class, state, gitGraph, pie, `%%{init:...}%%` directives & `%%` comments), **Structure View** outline (subgraphs, participants, ER entities/fields, sections), and **Code Folding** (`subgraph`/`rect`/`alt`/`loop`/`opt`/`par`/`entity` blocks), plus light/dark file icons and *New File* templates.
- **Markdown Multi-Diagram Split Preview**: Right-click any `.md` / `.markdown` → *Open With → Mermaid Diagrams (Markdown)* to edit Markdown natively on the left while browsing, searching, and exporting every ```` ```mermaid ```` block on the right.
- **Right-Sidebar Scratchpad**: Open **Mermaid Studio** from the right tool-window bar anytime to sketch diagrams with built-in split code editor and 10 templates.
- **Interactive Preview Enhancements**:
  - **Flowchart Direction Flip (`LR` / `TD` / `RL` / `BT`)**: One-click layout direction cycling that writes straight back to OpenIDEA's editor buffer.
  - **Node Search & Highlight**: Quickly filter and highlight matching nodes inside complex architecture or ER diagrams.
  - **Presentation Mode**: Full-viewport distraction-free canvas (`Esc` to exit) for architecture reviews and screen sharing.
  - **Infinite Pan & Zoom Canvas**: Mouse-wheel zoom (20%–600%), drag-to-pan, Fit View, Reset 100%, and Dot / Clean / Checker backgrounds.
  - **Themes & Hand-Drawn Look**: Auto-syncs with OpenIDEA dark/light themes, plus `dark`, `default`, `forest`, `neutral`, `base`, and Mermaid v11 **Hand-Drawn (`handDrawn`)** mode.
- **Offline SVG & Multi-DPI PNG Export**: Export crisp standalone `.svg` or `1x` / `2x` / `3x` `.png` directly to disk.
- **Auto-Detected Multi-Language UI**: English, 简体中文, and 日本語.

---

## 功能特性

- **100% 离线运行**：内置完整 Mermaid v11，零外网依赖、零高危权限（纯声明式无 WASM）。
- **OpenIDEA 原生左编右览 (`layout = "split"`)**：打开 `.mmd` / `.mermaid` 文件时，左侧直接使用 **OpenIDEA 自带原生代码编辑器**（完整保留多光标、查找替换、撤销栈、快捷键、Git 差异），右侧实时渲染架构图并支持双向同步。
- **原生 Mermaid 语法高亮 + 大纲视图 + 代码折叠 + 图标/模板**：内置零敏感权限 Rust → WASM 语法引擎（`syntax-provider`），精准高亮 flowchart / sequence / ER / Gantt / class / state / gitGraph / pie / `%%` 注释与指令，支持 **Structure View** 一键跳转（subgraph、participant、ER 实体/字段、section）与代码块折叠，并提供亮/暗色文件图标及新建文件模板。
- **Markdown 多图表分屏提取**：右键任意 `.md` 文件即可左编原生 Markdown、右览并切换文档中的全部 ```` ```mermaid ```` 图表。
- **效率增强工具**：流程图方向一键切换（`LR` / `TD` / `RL` / `BT` 并自动回写编辑器）、复杂图表节点搜索高亮、演讲/评审全屏模式（`Esc` 退出）、无限缩放平移、手绘风格、以及 `.svg` / `1x`/`2x`/`3x` 高清 `.png` 离线导出。
- **右侧工具栏自由画板**：随时在侧边栏打开画草图，内置 10 套架构/时序/ER/甘特/思维导图模板。

---

## Example Diagrams / 示例文件

Try opening the bundled showcase files under [`examples/`](./examples):
- `01-microservices-architecture.mmd` — Microservices Architecture Flowchart
- `02-oauth2-sequence.mermaid` — OAuth 2.0 + PKCE Sequence Diagram
- `03-ecommerce-erd.mmd` — E-Commerce Entity-Relationship Diagram
- `04-release-roadmap-gantt.mmd` — Product Release Gantt Roadmap
- `05-architecture-doc.md` — Multi-Diagram Markdown Document

---

## Development / 本地开发

```bash
cd web-src
bun install
bun run dev   # Local browser dev server
bun run pack  # Build ../web and pack local unsigned .oiplugin into ../dist/
```

## License

[MIT](./LICENSE) © 2026 haiyoucuv
