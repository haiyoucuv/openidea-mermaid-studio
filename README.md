# Mermaid Studio for OpenIDEA

> **OpenIDEA 全离线 Mermaid 架构图实时工作台** — Live split editor, infinite pan/zoom canvas, Markdown multi-diagram extractor, hand-drawn & theme styles, 10 built-in templates, and SVG / Retina PNG export — 100% offline with zero host permissions.

[English](#features) | [简体中文](#功能特性)

---

## Features

- **100% Offline Mermaid v11 Engine**: Zero external network calls, zero sensitive host permissions (`code: none` pure declarative WebView plugin).
- **Live Split Editor for `.mmd` / `.mermaid`**: Bi-directional sync with OpenIDEA's document buffer (`document.get`, `document.onChange`, `document.replace`), draggable split pane, line numbers, and `Tab` indentation.
- **Markdown Multi-Diagram Extractor**: Right-click any `.md` / `.markdown` → *Open With → Mermaid Diagrams (Markdown)* to browse, edit, and export every ```` ```mermaid ```` block in your docs/READMEs.
- **Right-Sidebar Scratchpad**: Open **Mermaid Studio** from the right tool-window bar anytime to sketch diagrams and export `.svg`, `@2x.png`, or `.mmd`.
- **Infinite Pan & Zoom Canvas**: Mouse-wheel zoom (20%–600%), drag-to-pan, Fit View, Reset 100%, and Dot / Clean / Checker backgrounds.
- **Themes & Hand-Drawn Look**: Auto-syncs with OpenIDEA dark/light themes, plus `dark`, `default`, `forest`, `neutral`, `base`, and Mermaid v11 **Hand-Drawn (`handDrawn`)** mode.
- **10 Built-in Templates**: Flowchart, Sequence, ER Diagram, Class Diagram, State Machine, Gantt, Mindmap, GitGraph, Timeline, and Pie Chart.
- **Offline SVG & High-DPI PNG Export**: Export crisp standalone `.svg` or 2x Retina `.png` directly to disk.
- **Auto-Detected Multi-Language UI**: English, 简体中文, and 日本語.

---

## 功能特性

- **100% 离线运行**：内置完整 Mermaid v11，零外网依赖、零高危权限。
- **`.mmd` / `.mermaid` 实时分屏编辑**：支持与 OpenIDEA 编辑器双向同步，可拖拽分屏比例、无限缩放平移画布。
- **Markdown 多图表提取**：右键任意 `.md` 文件即可自动提取文档中全部 ```` ```mermaid ```` 代码块逐一预览、编辑与导出。
- **右侧工具栏自由画板**：随时在侧边栏打开画草图，内置 10 套架构/时序/ER/甘特/思维导图模板。
- **手绘风格 + 多套主题 + 高清导出**：支持经典/手绘双风格切换，一键导出独立 `.svg` 或 2x 高清 `.png`。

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
