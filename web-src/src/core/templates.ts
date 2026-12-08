export interface MermaidTemplate {
  id: string;
  labelKey: string;
  code: string;
}

export const MERMAID_TEMPLATES: readonly MermaidTemplate[] = [
  {
    id: "flowchart",
    labelKey: "templates.flowchart",
    code: `flowchart LR
    Client([Web / Mobile Client]) -->|HTTPS| Gateway[API Gateway]
    Gateway --> Auth{JWT Valid?}
    Auth -->|Yes| ServiceA[Order Service]
    Auth -->|No| Reject[401 Unauthorized]
    ServiceA --> Cache[(Redis Cache)]
    ServiceA --> DB[(PostgreSQL)]
    ServiceA -.->|Async Event| Queue{{Kafka Broker}}
    Queue --> Worker[Notification Worker]
`,
  },
  {
    id: "sequence",
    labelKey: "templates.sequence",
    code: `sequenceDiagram
    autonumber
    actor User
    participant App as Web App
    participant Auth as Auth Server
    participant API as Resource API

    User->>App: Click Sign In
    App->>Auth: POST /oauth/token (PKCE)
    Auth-->>App: Access Token + Refresh Token
    App->>API: GET /v1/profile (Bearer Token)
    alt Token Valid
        API-->>App: 200 OK (User JSON)
        App-->>User: Render Dashboard
    else Token Expired
        API-->>App: 401 Unauthorized
        App->>Auth: Refresh Token
    end
`,
  },
  {
    id: "er",
    labelKey: "templates.er",
    code: `erDiagram
    USERS ||--o{ ORDERS : places
    USERS {
        uuid id PK
        string email UK
        string name
        timestamp created_at
    }
    ORDERS ||--|{ ORDER_ITEMS : contains
    ORDERS {
        uuid id PK
        uuid user_id FK
        string status
        decimal total_amount
    }
    PRODUCTS ||--o{ ORDER_ITEMS : referenced_by
    PRODUCTS {
        uuid id PK
        string sku UK
        string title
        decimal price
    }
    ORDER_ITEMS {
        uuid order_id FK
        uuid product_id FK
        int quantity
    }
`,
  },
  {
    id: "class",
    labelKey: "templates.class",
    code: `classDiagram
    class PluginHost {
        +register(viewer: ViewerPlugin)
        +openDocument(path: string)
    }
    class ViewerPlugin {
        <<interface>>
        +id: string
        +extensions: string[]
        +render(doc: Document)
    }
    class MermaidStudio {
        -theme: ThemeMode
        -look: LookMode
        +exportSvg()
        +exportPng(scale: number)
    }
    PluginHost o-- ViewerPlugin
    ViewerPlugin <|.. MermaidStudio
`,
  },
  {
    id: "state",
    labelKey: "templates.state",
    code: `stateDiagram-v2
    [*] --> Draft
    Draft --> InReview : Submit PR
    InReview --> ChangesRequested : Review Issues
    ChangesRequested --> InReview : Push Fix
    InReview --> Approved : LGTM
    Approved --> Merged : CI Green
    Merged --> Released : Publish Tag
    Released --> [*]
`,
  },
  {
    id: "gantt",
    labelKey: "templates.gantt",
    code: `gantt
    title Release Roadmap v1.0
    dateFormat YYYY-MM-DD
    section Architecture
    Core Parser & Engine     :done, a1, 2026-01-01, 10d
    Offline Theme Sync       :done, a2, after a1, 6d
    section Features
    Pan/Zoom & Split Editor  :active, b1, after a2, 8d
    SVG & Retina PNG Export  :b2, after b1, 5d
    section Release
    E2E Verification         :c1, after b2, 4d
    Marketplace Launch       :milestone, after c1, 0d
`,
  },
  {
    id: "mindmap",
    labelKey: "templates.mindmap",
    code: `mindmap
  root((System Design))
    Frontend
      React 19
      TypeScript
      Offline WebView
    Backend
      API Gateway
      Event Queue
      PostgreSQL
    Observability
      Metrics
      Tracing
      Structured Logs
    Security
      Zero Trust
      Ed25519 Signing
`,
  },
  {
    id: "gitgraph",
    labelKey: "templates.gitgraph",
    code: `gitGraph
    commit id: "init"
    branch feat/mermaid-engine
    checkout feat/mermaid-engine
    commit id: "render-svg"
    commit id: "pan-zoom"
    checkout main
    merge feat/mermaid-engine tag: "v0.1.0"
    branch feat/export-png
    commit id: "retina-canvas"
    checkout main
    merge feat/export-png tag: "v0.2.0"
`,
  },
  {
    id: "timeline",
    labelKey: "templates.timeline",
    code: `timeline
    title Product Evolution
    Q1 : Prototype & Core Engine
       : Offline Sandbox Support
    Q2 : Split Live Editor
       : Markdown Multi-Diagram Mode
    Q3 : Hand-Drawn Look
       : High-DPI Export
    Q4 : Marketplace Launch
       : Community Templates
`,
  },
  {
    id: "pie",
    labelKey: "templates.pie",
    code: `pie showData
    title Tech Stack Share
    "TypeScript" : 45
    "Rust" : 25
    "Java" : 18
    "Python" : 12
`,
  },
];
