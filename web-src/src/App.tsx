import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  AlertTriangle,
  ArrowLeftRight,
  Code2,
  Columns2,
  Download,
  Eye,
  Globe,
  Maximize2,
  Monitor,
  Pencil,
  RotateCcw,
  Save,
  Search,
  Sparkles,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import {
  extractAckVersion,
  getBridge,
  getExtension,
  saveBytesToDisk,
  stripExtension,
  subscribeTheme,
} from "@/core/bridge";
import {
  exportMermaidToPng,
  normalizeStandaloneSvg,
  renderMermaidSvg,
  type MermaidLook,
  type MermaidThemeName,
} from "@/core/exporter";
import {
  extractMermaidBlocks,
  replaceMermaidBlock,
  type MarkdownMermaidBlock,
} from "@/core/markdown";
import { MERMAID_TEMPLATES } from "@/core/templates";
import { SUPPORTED_LANGUAGES, setUserLanguage } from "@/i18n";
import styles from "./App.module.less";

type LayoutMode = "split" | "preview" | "code";
type CanvasBg = "dots" | "clean" | "checker";

const DEFAULT_SCRATCHPAD = MERMAID_TEMPLATES[0].code;
const FLOW_DIRS = ["LR", "TD", "RL", "BT"] as const;
const FLOW_DIR_RE = /^(\s*(?:flowchart|graph)\s+)(LR|TD|TB|RL|BT)\b/m;

function detectFlowDirection(source: string): string | null {
  const m = source.match(FLOW_DIR_RE);
  if (!m) return null;
  return m[2] === "TB" ? "TD" : m[2];
}

function cycleFlowDirection(source: string): string {
  const current = detectFlowDirection(source);
  if (!current) return source;
  const idx = FLOW_DIRS.indexOf(current as (typeof FLOW_DIRS)[number]);
  const next = FLOW_DIRS[(idx + 1) % FLOW_DIRS.length];
  return source.replace(FLOW_DIR_RE, `$1${next}`);
}

export function App() {
  const { t, i18n } = useTranslation();

  const [hostDark, setHostDark] = useState(true);
  const [docMode, setDocMode] = useState<"mmd" | "markdown" | "scratchpad">("scratchpad");
  const [fileName, setFileName] = useState("diagram.mmd");
  const [readOnly, setReadOnly] = useState(false);
  const [syncStatus, setSyncStatus] = useState<"synced" | "pending" | "error">("synced");
  const [syncError, setSyncError] = useState<string | null>(null);

  const [rawDocText, setRawDocText] = useState(DEFAULT_SCRATCHPAD);
  const [code, setCode] = useState(DEFAULT_SCRATCHPAD);
  const [selectedMdIdx, setSelectedMdIdx] = useState(0);

  const [layout, setLayout] = useState<LayoutMode>("split");
  const [splitPct, setSplitPct] = useState(40);
  const [theme, setTheme] = useState<MermaidThemeName>("auto");
  const [look, setLook] = useState<MermaidLook>("classic");
  const [canvasBg, setCanvasBg] = useState<CanvasBg>("dots");
  const [pngScale, setPngScale] = useState<1 | 2 | 3>(2);
  const [presentMode, setPresentMode] = useState(false);

  const [nodeSearch, setNodeSearch] = useState("");
  const [matchCount, setMatchCount] = useState(0);

  const [svgMarkup, setSvgMarkup] = useState("");
  const [renderError, setRenderError] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const dragRef = useRef<{ active: boolean; startX: number; startY: number; origX: number; origY: number }>({
    active: false,
    startX: 0,
    startY: 0,
    origX: 0,
    origY: 0,
  });

  const docVersionRef = useRef(0);
  const lastPushedTextRef = useRef<string | null>(null);
  const pendingWriteRef = useRef<string | null>(null);
  const writeInFlightRef = useRef(false);
  const writeTimerRef = useRef<number | null>(null);
  const workspaceRef = useRef<HTMLDivElement>(null);
  const previewPaneRef = useRef<HTMLDivElement>(null);
  const svgWrapRef = useRef<HTMLDivElement>(null);
  const gutterRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    subscribeTheme(setHostDark);
  }, []);

  useEffect(() => {
    if (!presentMode) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPresentMode(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [presentMode]);

  const mdBlocks = useMemo<MarkdownMermaidBlock[]>(() => {
    if (docMode !== "markdown") return [];
    return extractMermaidBlocks(rawDocText);
  }, [docMode, rawDocText]);

  // Connect to OpenIDEA host document API (in native `layout = "split"`, left side is OpenIDEA's own editor!)
  useEffect(() => {
    const api = getBridge();
    if (!api?.document) {
      setDocMode("scratchpad");
      setLayout("split");
      return;
    }

    let cancelled = false;

    const applyHostDocument = (name: string | undefined, text: string, version: number, ro: boolean) => {
      docVersionRef.current = version;
      pendingWriteRef.current = null;
      setSyncStatus("synced");
      setSyncError(null);
      setReadOnly(ro);
      const safeName = name || "diagram.mmd";
      setFileName(safeName);
      document.title = safeName;
      // OpenIDEA already displays its native code editor on the left in `layout = "split"`,
      // so default our right pane to pure Preview (user can still toggle Split/Code anytime).
      setLayout("preview");

      const ext = getExtension(safeName);
      if (ext === "md" || ext === "markdown") {
        setDocMode("markdown");
        setRawDocText(text);
        const blocks = extractMermaidBlocks(text);
        setSelectedMdIdx((prev) => {
          const clamped = blocks.length > 0 ? Math.min(prev, blocks.length - 1) : 0;
          setCode(blocks[clamped]?.code ?? "");
          return clamped;
        });
      } else {
        setDocMode("mmd");
        setRawDocText(text);
        setCode(text);
      }
    };

    api.document
      .get()
      .then((doc) => {
        if (cancelled) return;
        if (!doc || (doc.name === undefined && doc.text === undefined)) {
          setDocMode("scratchpad");
          setLayout("split");
          return;
        }
        applyHostDocument(doc.name, doc.text ?? "", doc.version ?? 0, Boolean(doc.readOnly));
      })
      .catch(() => {
        if (!cancelled) {
          setDocMode("scratchpad");
          setLayout("split");
        }
      });

    api.document.onChange?.((state) => {
      if (cancelled) return;
      docVersionRef.current = state.version;
      if (lastPushedTextRef.current === state.text) {
        lastPushedTextRef.current = null;
        return;
      }
      pendingWriteRef.current = null;
      setSyncStatus("synced");
      setSyncError(null);
      setRawDocText(state.text);
      setDocMode((currentMode) => {
        if (currentMode === "markdown") {
          const blocks = extractMermaidBlocks(state.text);
          setSelectedMdIdx((idx) => {
            const safe = blocks.length > 0 ? Math.min(idx, blocks.length - 1) : 0;
            setCode(blocks[safe]?.code ?? "");
            return safe;
          });
        } else {
          setCode(state.text);
        }
        return currentMode;
      });
    });

    return () => {
      cancelled = true;
      if (writeTimerRef.current) window.clearTimeout(writeTimerRef.current);
    };
  }, []);

  const flushHostSync = useCallback(async () => {
    const api = getBridge();
    if (!api?.document?.replace || readOnly || docMode === "scratchpad") return;
    if (writeInFlightRef.current) return;
    writeInFlightRef.current = true;
    try {
      while (pendingWriteRef.current !== null) {
        const nextFullText = pendingWriteRef.current;
        pendingWriteRef.current = null;
        lastPushedTextRef.current = nextFullText;
        try {
          const ack = await api.document.replace(docVersionRef.current, nextFullText);
          const nextVer = extractAckVersion(ack);
          if (nextVer === null) {
            throw new Error("invalid-version-ack");
          }
          docVersionRef.current = nextVer;
        } catch (err) {
          lastPushedTextRef.current = null;
          // Check whether host already has the exact text; otherwise keep visibly unsynced
          let alreadyMatches = false;
          try {
            const latest = await api.document.get();
            if (typeof latest?.version === "number") {
              docVersionRef.current = latest.version;
            }
            if (latest?.text === nextFullText) {
              alreadyMatches = true;
            }
          } catch {
            // ignore secondary fetch failure; stay in error state
          }
          if (!alreadyMatches) {
            if (pendingWriteRef.current === null) {
              pendingWriteRef.current = nextFullText;
            }
            setSyncStatus("error");
            setSyncError(err instanceof Error ? err.message : String(err));
            return;
          }
        }
      }
      setSyncStatus("synced");
      setSyncError(null);
    } finally {
      writeInFlightRef.current = false;
    }
  }, [docMode, readOnly]);

  const scheduleHostSync = useCallback(
    (nextFullText: string) => {
      const api = getBridge();
      if (!api?.document?.replace || readOnly || docMode === "scratchpad") return;
      pendingWriteRef.current = nextFullText;
      setSyncStatus("pending");
      setSyncError(null);
      if (writeTimerRef.current) window.clearTimeout(writeTimerRef.current);
      writeTimerRef.current = window.setTimeout(() => {
        writeTimerRef.current = null;
        void flushHostSync();
      }, 200);
    },
    [docMode, readOnly, flushHostSync]
  );

  const handleReloadFromHost = useCallback(async () => {
    const api = getBridge();
    if (!api?.document?.get) return;
    try {
      const latest = await api.document.get();
      if (typeof latest?.version === "number") {
        docVersionRef.current = latest.version;
      }
      const nextText = latest?.text ?? "";
      pendingWriteRef.current = null;
      lastPushedTextRef.current = null;
      setRawDocText(nextText);
      if (docMode === "markdown") {
        const blocks = extractMermaidBlocks(nextText);
        const safe = blocks.length > 0 ? Math.min(selectedMdIdx, blocks.length - 1) : 0;
        setSelectedMdIdx(safe);
        setCode(blocks[safe]?.code ?? "");
      } else {
        setCode(nextText);
      }
      setSyncStatus("synced");
      setSyncError(null);
    } catch (err) {
      setSyncStatus("error");
      setSyncError(err instanceof Error ? err.message : String(err));
    }
  }, [docMode, selectedMdIdx]);

  const handleCodeEdit = useCallback(
    (nextCode: string) => {
      setCode(nextCode);
      if (docMode === "mmd") {
        setRawDocText(nextCode);
        scheduleHostSync(nextCode);
      } else if (docMode === "markdown") {
        const activeBlock = mdBlocks[selectedMdIdx];
        if (activeBlock) {
          const nextMd = replaceMermaidBlock(rawDocText, activeBlock, nextCode);
          setRawDocText(nextMd);
          scheduleHostSync(nextMd);
        }
      }
    },
    [docMode, mdBlocks, selectedMdIdx, rawDocText, scheduleHostSync]
  );

  // Render Mermaid diagram (debounced)
  useEffect(() => {
    const trimmed = code.trim();
    if (!trimmed) {
      setSvgMarkup("");
      setRenderError(null);
      return;
    }

    let cancelled = false;
    const timer = window.setTimeout(async () => {
      try {
        const svg = await renderMermaidSvg(trimmed, {
          theme,
          isHostDark: hostDark,
          look,
          htmlLabels: true,
        });
        if (!cancelled) {
          setSvgMarkup(svg);
          setRenderError(null);
        }
      } catch (err) {
        if (!cancelled) {
          setRenderError(err instanceof Error ? err.message : String(err));
        }
      }
    }, 140);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [code, theme, hostDark, look]);

  // Highlight matching nodes in rendered SVG when searching
  useEffect(() => {
    const host = svgWrapRef.current;
    if (!host) return;
    const q = nodeSearch.trim().toLowerCase();
    const groups = Array.from(
      host.querySelectorAll<SVGGElement>("g.node, g.cluster, g.actor, g.classGroup, g.statediagram-state, g.er.entityBox")
    );
    groups.forEach((g) => {
      g.classList.remove("ms-node-hit", "ms-node-dim");
    });

    if (!q) {
      setMatchCount(0);
      return;
    }

    let hits = 0;
    for (const g of groups) {
      const txt = (g.textContent || "").toLowerCase();
      if (txt.includes(q)) {
        g.classList.add("ms-node-hit");
        hits++;
      } else {
        g.classList.add("ms-node-dim");
      }
    }
    setMatchCount(hits);
  }, [nodeSearch, svgMarkup]);

  const handleFitView = useCallback(() => {
    const pane = previewPaneRef.current;
    const svg = svgWrapRef.current?.querySelector("svg");
    if (!pane || !svg) {
      setZoom(1);
      setPan({ x: 0, y: 0 });
      return;
    }
    const paneRect = pane.getBoundingClientRect();
    const vb = svg.getAttribute("viewBox")?.trim().split(/[\s,]+/).map(Number);
    const svgW = (vb && vb.length === 4 ? vb[2] : svg.getBoundingClientRect().width / zoom) || 600;
    const svgH = (vb && vb.length === 4 ? vb[3] : svg.getBoundingClientRect().height / zoom) || 400;
    const scaleX = (paneRect.width - 72) / Math.max(1, svgW);
    const scaleY = (paneRect.height - 96) / Math.max(1, svgH);
    const nextZoom = Math.max(0.2, Math.min(2.0, Number(Math.min(scaleX, scaleY).toFixed(2))));
    setZoom(nextZoom);
    setPan({ x: 0, y: 0 });
  }, [zoom]);

  const handleExportSvg = useCallback(async () => {
    if (!svgMarkup) return;
    const standalone = normalizeStandaloneSvg(svgMarkup);
    const suffix = docMode === "markdown" ? `_diagram${selectedMdIdx + 1}` : "";
    await saveBytesToDisk(`${stripExtension(fileName)}${suffix}.svg`, standalone, [
      { name: "SVG Image", extensions: ["svg"] },
    ]);
  }, [svgMarkup, docMode, selectedMdIdx, fileName]);

  const handleExportPng = useCallback(async () => {
    if (!code.trim()) return;
    setExporting(true);
    try {
      const pngBytes = await exportMermaidToPng(code, {
        theme,
        isHostDark: hostDark,
        look,
        scale: pngScale,
        transparentBg: canvasBg === "checker",
      });
      const suffix = docMode === "markdown" ? `_diagram${selectedMdIdx + 1}` : "";
      await saveBytesToDisk(`${stripExtension(fileName)}${suffix}@${pngScale}x.png`, pngBytes, [
        { name: "PNG Image", extensions: ["png"] },
      ]);
    } catch (err) {
      setRenderError(err instanceof Error ? err.message : String(err));
    } finally {
      setExporting(false);
    }
  }, [code, theme, hostDark, look, pngScale, canvasBg, docMode, selectedMdIdx, fileName]);

  const handleSaveMmd = useCallback(async () => {
    await saveBytesToDisk(`${stripExtension(fileName)}.mmd`, code, [
      { name: "Mermaid Diagram", extensions: ["mmd", "mermaid"] },
    ]);
  }, [fileName, code]);

  const startSplitterDrag = (e: React.MouseEvent) => {
    e.preventDefault();
    const ws = workspaceRef.current;
    if (!ws) return;
    const rect = ws.getBoundingClientRect();
    const onMove = (ev: MouseEvent) => {
      const pct = ((ev.clientX - rect.left) / Math.max(1, rect.width)) * 100;
      setSplitPct(Math.max(20, Math.min(75, pct)));
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const flowDir = useMemo(() => detectFlowDirection(code), [code]);
  const lineCount = useMemo(() => Math.max(1, code.split("\n").length), [code]);
  const canvasBgClass =
    canvasBg === "dots" ? "ms-dots-bg" : canvasBg === "checker" ? "ms-checker-bg" : "";
  const effectiveLayout: LayoutMode = presentMode ? "preview" : layout;

  return (
    <div className={styles.app}>
      {!presentMode && (
        <header className={styles.toolbar}>
          <div className={styles.left}>
            <span className={styles.badge}>
              {docMode === "markdown" ? "MD" : docMode === "mmd" ? "MMD" : "STUDIO"}
            </span>
            <span className={styles.fileName} title={fileName}>
              {docMode === "scratchpad" ? t("app.scratchpad") : fileName}
            </span>
          </div>

          <div className={styles.actions}>
            {docMode === "scratchpad" && (
              <>
                <div className="ms-group">
                  <button
                    type="button"
                    className={`ms-btn ${layout === "split" ? "active" : ""}`}
                    onClick={() => setLayout("split")}
                  >
                    <Columns2 size={13} />
                    {t("app.layoutSplit")}
                  </button>
                  <button
                    type="button"
                    className={`ms-btn ${layout === "preview" ? "active" : ""}`}
                    onClick={() => setLayout("preview")}
                  >
                    <Eye size={13} />
                    {t("app.layoutPreview")}
                  </button>
                  <button
                    type="button"
                    className={`ms-btn ${layout === "code" ? "active" : ""}`}
                    onClick={() => setLayout("code")}
                  >
                    <Code2 size={13} />
                    {t("app.layoutCode")}
                  </button>
                </div>
                <div className="ms-sep" />
              </>
            )}

            <select
              className="ms-select"
              value=""
              aria-label={t("app.templatePlaceholder")}
              onChange={(e) => {
                const tpl = MERMAID_TEMPLATES.find((item) => item.id === e.target.value);
                if (tpl) {
                  handleCodeEdit(tpl.code);
                  setZoom(1);
                  setPan({ x: 0, y: 0 });
                }
              }}
            >
              <option value="" disabled>
                {t("app.templatePlaceholder")}
              </option>
              {MERMAID_TEMPLATES.map((tpl) => (
                <option key={tpl.id} value={tpl.id}>
                  {t(tpl.labelKey)}
                </option>
              ))}
            </select>

            {flowDir && !readOnly && (
              <button
                type="button"
                className="ms-btn"
                onClick={() => handleCodeEdit(cycleFlowDirection(code))}
                title={t("app.flipDirection")}
              >
                <ArrowLeftRight size={13} />
                {flowDir}
              </button>
            )}

            <select
              className="ms-select"
              value={theme}
              onChange={(e) => setTheme(e.target.value as MermaidThemeName)}
              aria-label="Theme"
            >
              <option value="auto">{t("app.themeAuto")}</option>
              <option value="dark">{t("app.themeDark")}</option>
              <option value="default">{t("app.themeDefault")}</option>
              <option value="forest">{t("app.themeForest")}</option>
              <option value="neutral">{t("app.themeNeutral")}</option>
              <option value="base">{t("app.themeBase")}</option>
            </select>

            <button
              type="button"
              className={`ms-btn ${look === "handDrawn" ? "active" : ""}`}
              onClick={() => setLook((l) => (l === "classic" ? "handDrawn" : "classic"))}
            >
              <Pencil size={13} />
              {look === "handDrawn" ? t("app.lookHandDrawn") : t("app.lookClassic")}
            </button>

            <button
              type="button"
              className="ms-btn"
              onClick={() => setPresentMode(true)}
              title={t("app.presentMode")}
            >
              <Monitor size={13} />
              {t("app.presentMode")}
            </button>

            <div className="ms-sep" />

            {docMode === "scratchpad" && (
              <button type="button" className="ms-btn" onClick={() => void handleSaveMmd()}>
                <Save size={13} />
                {t("app.saveMmd")}
              </button>
            )}

            <button
              type="button"
              className="ms-btn"
              disabled={!svgMarkup}
              onClick={() => void handleExportSvg()}
            >
              <Download size={13} />
              {t("app.exportSvg")}
            </button>

            <select
              className="ms-select"
              value={pngScale}
              onChange={(e) => setPngScale(Number(e.target.value) as 1 | 2 | 3)}
              aria-label="PNG Scale"
              style={{ width: 52 }}
            >
              <option value={1}>1x</option>
              <option value={2}>2x</option>
              <option value={3}>3x</option>
            </select>

            <button
              type="button"
              className="ms-btn primary"
              disabled={!svgMarkup || exporting}
              onClick={() => void handleExportPng()}
            >
              <Download size={13} />
              {exporting ? t("app.exporting") : `PNG ${pngScale}x`}
            </button>

            <div className="ms-group">
              <Globe size={13} style={{ color: "var(--ms-fg-muted)" }} />
              <select
                className="ms-select"
                value={i18n.language}
                onChange={(e) => void setUserLanguage(e.target.value)}
                aria-label={t("app.language")}
              >
                {SUPPORTED_LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>
                    {l.label}
                  </option>
                ))}
              </select>
            </div>
          </div>
        </header>
      )}

      {!presentMode && docMode === "markdown" && (
        <div className={styles.mdBar} data-testid="markdown-diagram-bar">
          <span className={styles.mdMeta}>
            {t("app.diagramsFound", { count: mdBlocks.length })}
          </span>
          {mdBlocks.map((b, idx) => (
            <button
              key={`${b.startLine}-${idx}`}
              type="button"
              className={`ms-btn ${idx === selectedMdIdx ? "active" : ""}`}
              onClick={() => {
                setSelectedMdIdx(idx);
                setCode(b.code);
                setZoom(1);
                setPan({ x: 0, y: 0 });
              }}
            >
              #{idx + 1} {b.title} (L{b.startLine})
            </button>
          ))}
        </div>
      )}

      <div ref={workspaceRef} className={styles.workspace}>
        {effectiveLayout !== "preview" && (
          <section
            className={styles.editorPane}
            style={{ width: effectiveLayout === "code" ? "100%" : `${splitPct}%` }}
          >
            <div className={styles.editorWrap}>
              <div ref={gutterRef} className={styles.gutter} aria-hidden="true">
                {Array.from({ length: lineCount }, (_, i) => (
                  <div key={i}>{i + 1}</div>
                ))}
              </div>
              <textarea
                className={styles.textarea}
                value={code}
                readOnly={readOnly}
                spellCheck={false}
                data-testid="mermaid-editor-input"
                onChange={(e) => handleCodeEdit(e.target.value)}
                onScroll={(e) => {
                  if (gutterRef.current) gutterRef.current.scrollTop = e.currentTarget.scrollTop;
                }}
                onKeyDown={(e) => {
                  if (e.key === "Tab") {
                    e.preventDefault();
                    const el = e.currentTarget;
                    const start = el.selectionStart;
                    const end = el.selectionEnd;
                    const next = code.slice(0, start) + "  " + code.slice(end);
                    handleCodeEdit(next);
                    requestAnimationFrame(() => {
                      el.selectionStart = el.selectionEnd = start + 2;
                    });
                  }
                }}
              />
            </div>
          </section>
        )}

        {effectiveLayout === "split" && (
          <div className={styles.resizer} onMouseDown={startSplitterDrag} role="separator" />
        )}

        {effectiveLayout !== "code" && (
          <section
            ref={previewPaneRef}
            className={`${styles.previewPane} ${canvasBgClass}`}
            data-testid="mermaid-preview-pane"
            onWheel={(e) => {
              e.preventDefault();
              const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
              setZoom((z) => Math.max(0.2, Math.min(6, Number((z * factor).toFixed(3)))));
            }}
            onMouseDown={(e) => {
              if (e.button !== 0) return;
              dragRef.current = {
                active: true,
                startX: e.clientX,
                startY: e.clientY,
                origX: pan.x,
                origY: pan.y,
              };
            }}
            onMouseMove={(e) => {
              if (!dragRef.current.active) return;
              setPan({
                x: dragRef.current.origX + (e.clientX - dragRef.current.startX),
                y: dragRef.current.origY + (e.clientY - dragRef.current.startY),
              });
            }}
            onMouseUp={() => {
              dragRef.current.active = false;
            }}
            onMouseLeave={() => {
              dragRef.current.active = false;
            }}
          >
            {presentMode && (
              <button
                type="button"
                className={`ms-btn ${styles.exitPresentBtn}`}
                onClick={() => setPresentMode(false)}
                onMouseDown={(e) => e.stopPropagation()}
              >
                <X size={13} />
                {t("app.exitPresent")}
              </button>
            )}

            {svgMarkup && !presentMode && (
              <div className={styles.searchFloat} onMouseDown={(e) => e.stopPropagation()}>
                <Search size={12} style={{ color: "var(--ms-fg-muted)" }} />
                <input
                  type="text"
                  className={styles.searchInput}
                  value={nodeSearch}
                  onChange={(e) => setNodeSearch(e.target.value)}
                  placeholder={t("app.searchNodes")}
                />
                {nodeSearch && (
                  <>
                    <span className={styles.zoomText} style={{ minWidth: 20 }}>
                      {matchCount}
                    </span>
                    <button
                      type="button"
                      className="ms-btn"
                      style={{ height: 20, padding: "0 4px" }}
                      onClick={() => setNodeSearch("")}
                      aria-label="Clear search"
                    >
                      <X size={11} />
                    </button>
                  </>
                )}
              </div>
            )}

            {renderError && (
              <div className={styles.errorCard} data-testid="mermaid-error">
                <div className={styles.errorHead}>
                  <AlertTriangle size={14} />
                  {t("app.syntaxError")}
                </div>
                <pre className={styles.errorMsg}>{renderError}</pre>
              </div>
            )}

            {docMode === "markdown" && mdBlocks.length === 0 ? (
              <div className={styles.emptyState}>
                <span>{t("app.emptyMarkdown")}</span>
              </div>
            ) : !svgMarkup && !renderError ? (
              <div className={styles.emptyState}>
                <Sparkles size={24} style={{ color: "var(--ms-accent)" }} />
                <span>{t("app.emptyDiagram")}</span>
                <button
                  type="button"
                  className="ms-btn primary"
                  onClick={() => handleCodeEdit(MERMAID_TEMPLATES[0].code)}
                >
                  {t("app.insertTemplate")}
                </button>
              </div>
            ) : (
              <div
                ref={svgWrapRef}
                className={`${styles.canvasLayer} ${renderError ? styles.stale : ""}`}
                data-testid="mermaid-svg-host"
                style={{
                  transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})`,
                }}
                dangerouslySetInnerHTML={{ __html: svgMarkup }}
              />
            )}

            <div className={styles.floatingControls} onMouseDown={(e) => e.stopPropagation()}>
              <button
                type="button"
                className="ms-btn"
                onClick={() => setZoom((z) => Math.max(0.2, Number((z / 1.2).toFixed(2))))}
                aria-label="Zoom out"
              >
                <ZoomOut size={13} />
              </button>
              <span className={styles.zoomText}>{Math.round(zoom * 100)}%</span>
              <button
                type="button"
                className="ms-btn"
                onClick={() => setZoom((z) => Math.min(6, Number((z * 1.2).toFixed(2))))}
                aria-label="Zoom in"
              >
                <ZoomIn size={13} />
              </button>
              <button type="button" className="ms-btn" onClick={handleFitView} title={t("app.fitView")}>
                <Maximize2 size={13} />
              </button>
              <button
                type="button"
                className="ms-btn"
                onClick={() => {
                  setZoom(1);
                  setPan({ x: 0, y: 0 });
                }}
                title={t("app.resetZoom")}
              >
                <RotateCcw size={13} />
              </button>
              <button
                type="button"
                className="ms-btn"
                onClick={() =>
                  setCanvasBg((b) => (b === "dots" ? "clean" : b === "clean" ? "checker" : "dots"))
                }
              >
                {canvasBg === "dots"
                  ? t("app.bgDots")
                  : canvasBg === "clean"
                    ? t("app.bgClean")
                    : t("app.bgChecker")}
              </button>
            </div>
          </section>
        )}
      </div>

      {!presentMode && (
        <footer className={styles.statusBar}>
          <span
            data-testid="sync-status"
            data-sync-state={docMode === "scratchpad" ? "scratchpad" : readOnly ? "readonly" : syncStatus}
            className={
              syncStatus === "error"
                ? styles.syncError
                : syncStatus === "pending"
                  ? styles.syncPending
                  : undefined
            }
            title={syncError ?? undefined}
          >
            {docMode === "scratchpad" ? (
              t("app.scratchpadHint")
            ) : readOnly ? (
              `${fileName} · ${t("app.readOnly")}`
            ) : syncStatus === "error" ? (
              <>
                {fileName} · {t("app.unsynced")}
                {syncError ? ` (${syncError})` : ""}
                <button
                  type="button"
                  className={styles.syncReloadBtn}
                  data-testid="sync-reload-btn"
                  onClick={() => void handleReloadFromHost()}
                >
                  {t("app.reloadEditor")}
                </button>
              </>
            ) : syncStatus === "pending" ? (
              `${fileName} · ${t("app.syncing")}`
            ) : (
              `${fileName} · ${t("app.synced")}`
            )}
          </span>
          <span>
            {lineCount} lines · {Math.round(zoom * 100)}% · {t("app.canvasHint")}
          </span>
        </footer>
      )}
    </div>
  );
}
