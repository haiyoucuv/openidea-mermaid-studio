export interface OpenideaTheme {
  dark: boolean;
  vars?: Readonly<Record<string, string>>;
}

export interface OpenideaDocState {
  version: number;
  name?: string;
  text?: string;
  readOnly?: boolean;
}

export interface OpenideaFileFilter {
  name: string;
  extensions: string[];
}

export interface OpenideaBridge {
  readonly theme: OpenideaTheme | null;
  onThemeChange?(fn: (theme: OpenideaTheme) => void): void;
  document?: {
    get(): Promise<OpenideaDocState>;
    onChange?(fn: (state: { version: number; text: string }) => void): void;
    replace?(version: number, text: string): Promise<number>;
  };
  saveFile?(options: {
    name: string;
    data: string | Uint8Array | ArrayBuffer | Blob;
    filters?: OpenideaFileFilter[];
  }): Promise<string | null>;
}

declare global {
  interface Window {
    openidea?: OpenideaBridge;
  }
}

export function getBridge(): OpenideaBridge | undefined {
  return window.openidea;
}

export function subscribeTheme(onTheme: (dark: boolean) => void): void {
  const api = getBridge();
  const apply = (theme: OpenideaTheme | null | undefined) => {
    const dark = theme
      ? theme.dark
      : window.matchMedia?.("(prefers-color-scheme: dark)").matches !== false;
    document.documentElement.dataset.theme = dark ? "dark" : "light";
    if (theme?.vars) {
      for (const [k, v] of Object.entries(theme.vars)) {
        if (k.startsWith("--")) {
          document.documentElement.style.setProperty(k, v);
        }
      }
    }
    onTheme(dark);
  };
  apply(api?.theme);
  api?.onThemeChange?.(apply);
}

export async function saveBytesToDisk(
  name: string,
  bytes: Uint8Array | string,
  filters?: OpenideaFileFilter[]
): Promise<boolean> {
  const api = getBridge();
  const payload = typeof bytes === "string" ? new TextEncoder().encode(bytes) : bytes;
  if (api?.saveFile) {
    const res = await api.saveFile({ name, data: payload, filters });
    return res !== null;
  }
  const blob = new Blob([payload as BlobPart]);
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

export function stripExtension(name: string): string {
  const idx = name.lastIndexOf(".");
  return idx > 0 ? name.slice(0, idx) : name;
}

export function getExtension(name: string): string {
  const base = name.split(/[\\/]/).pop() ?? name;
  const idx = base.lastIndexOf(".");
  return idx > 0 ? base.slice(idx + 1).toLowerCase() : "";
}
