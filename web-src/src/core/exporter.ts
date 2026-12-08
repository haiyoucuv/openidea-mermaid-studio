import mermaid from "mermaid";

export type MermaidThemeName = "auto" | "default" | "dark" | "forest" | "neutral" | "base";
export type MermaidLook = "classic" | "handDrawn";

export function resolveMermaidTheme(theme: MermaidThemeName, isHostDark: boolean): "default" | "dark" | "forest" | "neutral" | "base" {
  if (theme === "auto") return isHostDark ? "dark" : "default";
  return theme;
}

let renderCounter = 0;

export async function renderMermaidSvg(
  code: string,
  options: {
    theme: MermaidThemeName;
    isHostDark: boolean;
    look: MermaidLook;
    htmlLabels?: boolean;
  }
): Promise<string> {
  const resolvedTheme = resolveMermaidTheme(options.theme, options.isHostDark);
  const useHtmlLabels = options.htmlLabels ?? true;

  mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    theme: resolvedTheme,
    look: options.look,
    suppressErrorRendering: true,
    flowchart: { htmlLabels: useHtmlLabels },
    class: { htmlLabels: useHtmlLabels },
  });

  const id = `mmd_svg_${++renderCounter}`;
  const { svg } = await mermaid.render(id, code.trim());
  return svg;
}

export function normalizeStandaloneSvg(svgMarkup: string): string {
  const parser = new DOMParser();
  const doc = parser.parseFromString(svgMarkup, "image/svg+xml");
  const svgEl = doc.documentElement;
  if (!svgEl.getAttribute("xmlns")) {
    svgEl.setAttribute("xmlns", "http://www.w3.org/2000/svg");
  }
  if (!svgEl.getAttribute("xmlns:xlink")) {
    svgEl.setAttribute("xmlns:xlink", "http://www.w3.org/1999/xlink");
  }
  return new XMLSerializer().serializeToString(svgEl);
}

/**
 * Renders Mermaid source into a pure-SVG (`htmlLabels: false`) bitmap PNG so
 * `canvas.toDataURL("image/png")` NEVER hits a Chromium foreignObject tainted-canvas error.
 */
export async function exportMermaidToPng(
  code: string,
  options: {
    theme: MermaidThemeName;
    isHostDark: boolean;
    look: MermaidLook;
    scale: number;
    transparentBg: boolean;
  }
): Promise<Uint8Array> {
  const pureSvg = normalizeStandaloneSvg(
    await renderMermaidSvg(code, {
      theme: options.theme,
      isHostDark: options.isHostDark,
      look: options.look,
      htmlLabels: false,
    })
  );

  const parser = new DOMParser();
  const doc = parser.parseFromString(pureSvg, "image/svg+xml");
  const svgEl = doc.documentElement;
  const vb = svgEl.getAttribute("viewBox")?.trim().split(/[\s,]+/).map(Number);

  let width = parseFloat(svgEl.getAttribute("width") || "0");
  let height = parseFloat(svgEl.getAttribute("height") || "0");
  if ((!width || !height || svgEl.getAttribute("width")?.includes("%")) && vb && vb.length === 4) {
    width = vb[2];
    height = vb[3];
  }
  width = Math.max(64, Math.ceil(width || 800));
  height = Math.max(64, Math.ceil(height || 600));

  svgEl.setAttribute("width", String(width));
  svgEl.setAttribute("height", String(height));
  const sizedSvg = new XMLSerializer().serializeToString(svgEl);
  const dataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(sizedSvg)}`;

  const img = await new Promise<HTMLImageElement>((resolve, reject) => {
    const el = new Image();
    el.onload = () => resolve(el);
    el.onerror = () => reject(new Error("Failed to rasterize SVG to PNG"));
    el.src = dataUrl;
  });

  const pad = 24;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round((width + pad * 2) * options.scale);
  canvas.height = Math.round((height + pad * 2) * options.scale);
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D context unavailable");

  if (!options.transparentBg) {
    const resolvedTheme = resolveMermaidTheme(options.theme, options.isHostDark);
    ctx.fillStyle = resolvedTheme === "dark" ? "#161922" : "#ffffff";
    ctx.fillRect(0, 0, canvas.width, canvas.height);
  }

  ctx.scale(options.scale, options.scale);
  ctx.drawImage(img, pad, pad, width, height);

  const pngDataUrl = canvas.toDataURL("image/png");
  const res = await fetch(pngDataUrl);
  return new Uint8Array(await res.arrayBuffer());
}
