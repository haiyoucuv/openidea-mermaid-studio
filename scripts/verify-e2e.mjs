import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const webDir = path.resolve(__dirname, "..", "web");

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".wasm": "application/wasm",
};

const require = createRequire(process.env.PLAYWRIGHT_PKG || "C:\\Users\\Administrator\\package.json");
const { chromium } = require("playwright-core");

const server = http.createServer((req, res) => {
  const rel = (req.url || "/").split("?")[0].replace(/^\/+/, "") || "index.html";
  const fp = path.join(webDir, rel);
  if (!fs.existsSync(fp) || fs.statSync(fp).isDirectory()) {
    res.writeHead(404);
    res.end();
    return;
  }
  res.writeHead(200, {
    "Content-Type": MIME[path.extname(fp)] || "application/octet-stream",
    "Content-Security-Policy":
      "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; connect-src 'self' data: blob:;",
  });
  fs.createReadStream(fp).pipe(res);
});

await new Promise((r) => server.listen(0, "127.0.0.1", r));
const { port } = server.address();

const browser = await chromium.launch({
  executablePath: process.env.CHROME_PATH || "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  headless: true,
});

async function runCase(name, docInit, verifyFn) {
  const context = await browser.newContext({ locale: "en-US" });
  const page = await context.newPage();

  const errors = [];
  const externalRequests = [];
  const savedFiles = [];
  const replacedTexts = [];

  page.on("console", (m) => {
    if (m.type() === "error") errors.push(m.text());
  });
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (req) => {
    const u = req.url();
    if (!u.startsWith(`http://127.0.0.1:${port}`) && !u.startsWith("blob:") && !u.startsWith("data:")) {
      externalRequests.push(u);
    }
  });

  await page.exposeFunction("__onSave", (fileName, byteLen) => savedFiles.push({ fileName, byteLen }));
  await page.exposeFunction("__onReplace", (version, text) => replacedTexts.push({ version, text }));

  await page.addInitScript(
    ({ docInit }) => {
      let ver = 1;
      let hostText = docInit?.text ?? "";
      // Match released OpenIDEA 0.1.58 host contract:
      // - replace(expectedVer, nextText) rejects with "stale" when expectedVer !== ver
      // - on success, increments ver, does NOT echo onChange, and resolves to `{ version: ver }`
      window.__hostTestControl = {
        advanceExternal: (nextText) => {
          ver++;
          hostText = nextText;
        },
        getState: () => ({ version: ver, text: hostText }),
      };
      window.openidea = {
        theme: { dark: true, vars: {} },
        onThemeChange: () => {},
        document: docInit
          ? {
              get: () => Promise.resolve({ version: ver, name: docInit.name, text: hostText, readOnly: false }),
              onChange: () => {},
              replace: async (expectedVer, nextText) => {
                if (expectedVer !== ver) {
                  throw new Error("stale");
                }
                ver++;
                hostText = nextText;
                await window.__onReplace(ver, nextText);
                return { version: ver };
              },
            }
          : undefined,
        saveFile: async ({ name, data }) => {
          const len = data?.byteLength ?? data?.length ?? 0;
          await window.__onSave(name, len);
          return name;
        },
      };
    },
    { docInit }
  );

  await page.goto(`http://127.0.0.1:${port}/index.html`, { waitUntil: "networkidle" });
  const details = await verifyFn(page, () => ({ savedFiles, replacedTexts }));
  await context.close();

  const ok = errors.length === 0 && externalRequests.length === 0;
  console.log(JSON.stringify({ case: name, ok, details, errors, externalRequests }));
  return ok;
}

const results = [];

// 1. Native split preview mode (.mmd) + Consecutive direction flips (LR -> TD -> RL -> BT under { version } contract) + Hand-Drawn + SVG & 2x PNG export
results.push(
  await runCase(
    "mmd-native-split-and-export",
    {
      name: "arch.mmd",
      text: "flowchart LR\n  A[Client] --> B[API]\n  B --> C[(DB)]\n",
    },
    async (page, getState) => {
      await page.waitForSelector('[data-testid="mermaid-svg-host"] svg', { timeout: 15000 });
      // Flip 1: LR -> TD (version 1 -> 2)
      await page.getByRole("button", { name: "LR" }).click();
      await page.waitForTimeout(350);
      // Flip 2: TD -> RL (version 2 -> 3) — exact regression case from PR #553 review!
      await page.getByRole("button", { name: "TD" }).click();
      await page.waitForTimeout(350);
      // Flip 3: RL -> BT (version 3 -> 4)
      await page.getByRole("button", { name: "RL" }).click();
      await page.waitForTimeout(350);

      const hostAfterFlips = await page.evaluate(() => window.__hostTestControl.getState());
      const syncState = await page.locator('[data-testid="sync-status"]').getAttribute("data-sync-state");
      if (hostAfterFlips.version !== 4 || !hostAfterFlips.text.includes("flowchart BT")) {
        throw new Error(`Expected host at version 4 with flowchart BT, got ${JSON.stringify(hostAfterFlips)}`);
      }
      if (syncState !== "synced") {
        throw new Error(`Expected synced status after consecutive flips, got ${syncState}`);
      }

      // Toggle Hand-Drawn look
      await page.getByRole("button", { name: /Classic/i }).click();
      await page.waitForTimeout(300);
      // Export SVG + PNG 2x
      await page.getByRole("button", { name: "Export SVG" }).click();
      await page.getByRole("button", { name: "PNG 2x" }).click();
      await page.waitForTimeout(800);
      const st = getState();
      if (st.savedFiles.length < 2) throw new Error(`Expected SVG+PNG saves, got ${JSON.stringify(st.savedFiles)}`);
      if (!st.savedFiles.some((f) => f.fileName.endsWith(".png") && f.byteLen > 500)) {
        throw new Error(`Invalid PNG export: ${JSON.stringify(st.savedFiles)}`);
      }
      if (st.replacedTexts.length !== 3) {
        throw new Error(`Expected 3 committed replace() calls, got ${JSON.stringify(st.replacedTexts)}`);
      }
      return { ...st, hostAfterFlips, syncState };
    }
  )
);

// 2. Stale write rejection must keep UI visibly unsynced (never falsely claim "Synced with editor") and allow reload reconciliation
results.push(
  await runCase(
    "stale-write-reports-unsynced",
    {
      name: "conflict.mmd",
      text: "flowchart LR\n  A --> B\n",
    },
    async (page) => {
      await page.waitForSelector('[data-testid="mermaid-svg-host"] svg', { timeout: 15000 });
      // Simulate host buffer advancing externally without an onChange echo yet
      await page.evaluate(() => {
        window.__hostTestControl.advanceExternal("flowchart LR\n  A --> C\n");
      });
      await page.getByRole("button", { name: "LR" }).click();
      await page.waitForTimeout(350);

      const syncEl = page.locator('[data-testid="sync-status"]');
      const syncState = await syncEl.getAttribute("data-sync-state");
      const syncText = await syncEl.innerText();
      if (syncState !== "error" || !/Unsynced/i.test(syncText)) {
        throw new Error(`Expected visibly unsynced state on stale rejection, got state=${syncState} text=${syncText}`);
      }

      // Reconcile via Reload button
      await page.locator('[data-testid="sync-reload-btn"]').click();
      await page.waitForTimeout(250);
      const afterReloadState = await syncEl.getAttribute("data-sync-state");
      if (afterReloadState !== "synced") {
        throw new Error(`Expected synced after reload, got ${afterReloadState}`);
      }
      return { syncState, syncText, afterReloadState };
    }
  )
);

// 2. Markdown multi-diagram extraction + switching
results.push(
  await runCase(
    "markdown-multi-diagram",
    {
      name: "ARCHITECTURE.md",
      text: "# Overview\n\n```mermaid\nflowchart TD\n  Start --> End\n```\n\n## Sequence\n\n```mermaid\nsequenceDiagram\n  Alice->>Bob: Ping\n  Bob-->>Alice: Pong\n```\n",
    },
    async (page) => {
      await page.waitForSelector('[data-testid="markdown-diagram-bar"]', { timeout: 15000 });
      await page.waitForSelector('[data-testid="mermaid-svg-host"] svg', { timeout: 15000 });
      const barText = await page.locator('[data-testid="markdown-diagram-bar"]').innerText();
      await page.getByRole("button", { name: /#2 Sequence/ }).click();
      await page.waitForTimeout(350);
      const hasAlice = await page.evaluate(() => document.querySelector('[data-testid="mermaid-svg-host"]')?.textContent?.includes("Alice"));
      if (!hasAlice) throw new Error("Did not switch rendered SVG to diagram #2");
      return { barText };
    }
  )
);

// 3. Scratchpad mode (no backing document) + syntax error resilience
results.push(
  await runCase("scratchpad-and-error", null, async (page) => {
    await page.waitForSelector('[data-testid="mermaid-svg-host"] svg', { timeout: 15000 });
    await page.locator('[data-testid="mermaid-editor-input"]').fill("flowchart LR\n  A --> --> broken");
    await page.waitForSelector('[data-testid="mermaid-error"]', { timeout: 5000 });
    const errVisible = await page.locator('[data-testid="mermaid-error"]').isVisible();
    return { errVisible };
  })
);

await browser.close();
server.close();
if (!results.every(Boolean)) process.exit(1);
