# System Architecture & Workflow RFC

> Tip: Right-click this Markdown file in OpenIDEA and choose **Open With → Mermaid Diagrams (Markdown)** to browse, edit, and export all 4 diagrams below!

## 1. High-Level Data Flow

```mermaid
flowchart TD
    User[Developer in OpenIDEA] --> Editor[Split Code Editor]
    Editor -->|Debounced 150ms| Engine[Offline Mermaid v11 Engine]
    Engine -->|Valid Syntax| Canvas[Pan & Zoom SVG Canvas]
    Engine -->|Parse Error| Banner[Non-Destructive Error Card]
    Canvas --> ExportSVG[Standalone .svg]
    Canvas --> ExportPNG[Retina @2x .png]
```

## 2. Order Lifecycle State Machine

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Paid : Payment Confirmed
    Pending --> Cancelled : Timeout / User Cancel
    Paid --> Shipped : Warehouse Dispatch
    Shipped --> Delivered : Carrier Signed
    Delivered --> Refunded : Return Approved
    Delivered --> [*]
    Cancelled --> [*]
    Refunded --> [*]
```

## 3. Release Branching Model

```mermaid
gitGraph
    commit id: "v0.1.0-init"
    branch feat/hand-drawn
    checkout feat/hand-drawn
    commit id: "add-rough-look"
    commit id: "add-theme-picker"
    checkout main
    merge feat/hand-drawn tag: "v0.2.0"
    branch feat/markdown-mode
    checkout feat/markdown-mode
    commit id: "parse-fenced-blocks"
    commit id: "bi-directional-sync"
    checkout main
    merge feat/markdown-mode tag: "v0.3.0"
```

## 4. Feature Mindmap

```mermaid
mindmap
  root((Mermaid Studio))
    Editing
      Split View
      Line Numbers
      Tab Indent
      10 Templates
    Visuals
      Hand-Drawn Look
      6 Themes
      Pan & Zoom
      Dots / Checker BG
    Export
      Standalone SVG
      Retina 2x PNG
      Save .mmd
    Integration
      OpenIDEA Theme Sync
      Markdown Extractor
      Right Sidebar Scratchpad
```
