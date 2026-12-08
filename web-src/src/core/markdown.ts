export interface MarkdownMermaidBlock {
  index: number;
  title: string;
  code: string;
  startLine: number;
  /** Exact UTF-16 offset range of the code inside the Markdown document (for live write-back). */
  codeStart: number;
  codeEnd: number;
}

/**
 * Extracts all fenced ```mermaid ... ``` blocks from a Markdown document,
 * pairing each block with the closest preceding Markdown heading.
 */
export function extractMermaidBlocks(markdown: string): MarkdownMermaidBlock[] {
  const blocks: MarkdownMermaidBlock[] = [];
  const lineStarts: number[] = [0];
  for (let i = 0; i < markdown.length; i++) {
    if (markdown.charCodeAt(i) === 10) lineStarts.push(i + 1);
  }

  const lines = markdown.split(/\r?\n/);
  let currentHeading = "";
  let inMermaid = false;
  let fenceChar = "`";
  let fenceLen = 3;
  let blockStartLine = 0;
  let codeStartOffset = 0;
  let codeLines: string[] = [];

  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (!inMermaid) {
      const headingMatch = line.match(/^#{1,6}\s+(.+?)\s*#*$/);
      if (headingMatch) {
        currentHeading = headingMatch[1].trim();
        continue;
      }
      const openMatch = line.match(/^\s*(`{3,}|~{3,})\s*mermaid\b/i);
      if (openMatch) {
        inMermaid = true;
        fenceChar = openMatch[1][0];
        fenceLen = openMatch[1].length;
        blockStartLine = i + 2; // 1-based first code line
        codeStartOffset = lineStarts[i + 1] ?? markdown.length;
        codeLines = [];
      }
    } else {
      const closeRe = new RegExp(`^\\s*${fenceChar === "`" ? "`" : "~"}{${fenceLen},}\\s*$`);
      if (closeRe.test(line)) {
        const codeEndOffset = lineStarts[i] ?? markdown.length;
        const code = codeLines.join("\n");
        const firstNonEmpty = code.split("\n").find((l) => l.trim().length > 0)?.trim() ?? "";
        blocks.push({
          index: blocks.length,
          title: currentHeading || firstNonEmpty.slice(0, 32) || `Diagram #${blocks.length + 1}`,
          code,
          startLine: blockStartLine,
          codeStart: codeStartOffset,
          codeEnd: codeEndOffset,
        });
        inMermaid = false;
      } else {
        codeLines.push(line);
      }
    }
  }

  return blocks;
}

export function replaceMermaidBlock(
  markdown: string,
  block: MarkdownMermaidBlock,
  newCode: string
): string {
  const normalized = newCode.endsWith("\n") ? newCode : `${newCode}\n`;
  return markdown.slice(0, block.codeStart) + normalized + markdown.slice(block.codeEnd);
}
