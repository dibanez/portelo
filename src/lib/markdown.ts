/**
 * A small Markdown reader for the assistant's answers. It returns a tree that
 * is drawn with Vue nodes, never as HTML, so whatever the model writes stays
 * text. It covers what chat models use: headings, paragraphs, lists, quotes,
 * code, tables, rules, emphasis and links. Unfinished syntax, as while an
 * answer streams in, is shown as it is.
 */

export type Inline =
  | { type: "text"; text: string }
  | { type: "strong" | "em" | "del"; children: Inline[] }
  | { type: "code"; text: string }
  | { type: "link"; href: string; children: Inline[] }
  | { type: "break" };

export type Align = "left" | "center" | "right" | null;

export type Block =
  | { type: "heading"; level: number; children: Inline[] }
  | { type: "paragraph"; children: Inline[] }
  | { type: "code"; lang: string; text: string }
  | { type: "quote"; children: Block[] }
  | { type: "list"; ordered: boolean; start: number; items: Block[][] }
  | { type: "table"; align: Align[]; header: Inline[][]; rows: Inline[][][] }
  | { type: "rule" };

const FENCE = /^ {0,3}(`{3,}|~{3,})\s*([\w+#.-]*)/;
const HEADING = /^ {0,3}(#{1,6})\s+(.*?)\s*#*\s*$/;
const RULE = /^ {0,3}([-*_])(\s*\1){2,}\s*$/;
const QUOTE = /^ {0,3}>\s?/;
const ITEM = /^( {0,3})([-*+]|\d{1,9}[.)])\s+(.*)$/;
const TABLE_DIVIDER = /^\s*\|?\s*:?-+:?\s*(\|\s*:?-+:?\s*)*\|?\s*$/;

/** Only these links can be opened; anything else stays text. */
export function safeHref(href: string): string | null {
  const trimmed = href.trim();
  return /^https?:\/\/[^\s]+$/i.test(trimmed) ? trimmed : null;
}

export function parseMarkdown(source: string): Block[] {
  return parseBlocks(source.replace(/\r\n?/g, "\n").replace(/\t/g, "    ").split("\n"));
}

function isBlank(line: string) {
  return line.trim() === "";
}

function indentOf(line: string) {
  return line.length - line.trimStart().length;
}

/** Whether `line` starts a block other than a paragraph. */
function startsBlock(line: string) {
  return FENCE.test(line) || HEADING.test(line) || RULE.test(line) || QUOTE.test(line) || ITEM.test(line);
}

function splitRow(line: string): string[] {
  let row = line.trim();
  if (row.startsWith("|")) row = row.slice(1);
  if (row.endsWith("|") && !row.endsWith("\\|")) row = row.slice(0, -1);
  const cells: string[] = [];
  let cell = "";
  for (let i = 0; i < row.length; i++) {
    if (row[i] === "\\" && row[i + 1] === "|") {
      cell += "|";
      i++;
    } else if (row[i] === "|") {
      cells.push(cell.trim());
      cell = "";
    } else {
      cell += row[i];
    }
  }
  cells.push(cell.trim());
  return cells;
}

function alignOf(cell: string): Align {
  const left = cell.startsWith(":");
  const right = cell.endsWith(":");
  return left && right ? "center" : right ? "right" : left ? "left" : null;
}

function parseBlocks(lines: string[]): Block[] {
  const blocks: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i]!;
    if (isBlank(line)) {
      i++;
      continue;
    }

    const fence = FENCE.exec(line);
    if (fence) {
      const marker = fence[1]!;
      const body: string[] = [];
      i++;
      while (i < lines.length && !lines[i]!.trim().startsWith(marker)) body.push(lines[i++]!);
      i++; // The closing fence, if there is one.
      blocks.push({ type: "code", lang: fence[2] ?? "", text: body.join("\n") });
      continue;
    }

    const heading = HEADING.exec(line);
    if (heading) {
      blocks.push({ type: "heading", level: heading[1]!.length, children: parseInline(heading[2]!) });
      i++;
      continue;
    }

    if (RULE.test(line)) {
      blocks.push({ type: "rule" });
      i++;
      continue;
    }

    if (QUOTE.test(line)) {
      const body: string[] = [];
      while (i < lines.length && QUOTE.test(lines[i]!)) body.push(lines[i++]!.replace(QUOTE, ""));
      blocks.push({ type: "quote", children: parseBlocks(body) });
      continue;
    }

    const item = ITEM.exec(line);
    if (item) {
      const ordered = /\d/.test(item[2]!);
      const items: Block[][] = [];
      const base = item[1]!.length;
      while (i < lines.length) {
        const current = ITEM.exec(lines[i]!);
        if (!current || current[1]!.length !== base || /\d/.test(current[2]!) !== ordered) break;
        const contentIndent = base + current[2]!.length + 1;
        const body = [current[3]!];
        i++;
        while (i < lines.length) {
          const next = lines[i]!;
          if (isBlank(next)) {
            // A blank line ends the item unless indented content follows.
            const after = lines[i + 1];
            if (after !== undefined && !isBlank(after) && indentOf(after) >= contentIndent) {
              body.push("");
              i++;
              continue;
            }
            break;
          }
          if (indentOf(next) >= contentIndent || (indentOf(next) > base && ITEM.test(next))) {
            body.push(next.slice(Math.min(indentOf(next), contentIndent)));
          } else if (!startsBlock(next) && indentOf(next) > base) {
            body.push(next.trim());
          } else if (!startsBlock(next) && !isBlank(body[body.length - 1]!) && indentOf(next) === 0 && !ITEM.test(next)) {
            // A lazy continuation of the item's paragraph.
            body.push(next);
          } else {
            break;
          }
          i++;
        }
        items.push(parseBlocks(body));
        // Items of a loose list are separated by blank lines.
        let j = i;
        while (j < lines.length && isBlank(lines[j]!)) j++;
        const following = j < lines.length ? ITEM.exec(lines[j]!) : null;
        if (j > i && following && following[1]!.length === base && /\d/.test(following[2]!) === ordered) i = j;
      }
      blocks.push({ type: "list", ordered, start: ordered ? parseInt(item[2]!, 10) : 1, items });
      continue;
    }

    const divider = lines[i + 1];
    if (line.includes("|") && divider !== undefined && TABLE_DIVIDER.test(divider) && divider.includes("-")) {
      const header = splitRow(line);
      const align = splitRow(divider).map(alignOf);
      const rows: Inline[][][] = [];
      i += 2;
      while (i < lines.length && lines[i]!.includes("|") && !isBlank(lines[i]!)) {
        const cells = splitRow(lines[i++]!);
        rows.push(header.map((_, c) => parseInline(cells[c] ?? "")));
      }
      blocks.push({ type: "table", align: header.map((_, c) => align[c] ?? null), header: header.map((cell) => parseInline(cell)), rows });
      continue;
    }

    const paragraph = [line.trim()];
    i++;
    while (i < lines.length && !isBlank(lines[i]!) && !startsBlock(lines[i]!)) paragraph.push(lines[i++]!.trim());
    blocks.push({ type: "paragraph", children: parseInline(paragraph.join("\n")) });
  }
  return blocks;
}

const ESCAPABLE = "\\`*_{}[]()#+-.!|~<>";
const URL_AT = /^https?:\/\/[^\s<>]+/i;

/** Finds the closing `marker` after `from`, not escaped and not followed by space. */
function closing(text: string, marker: string, from: number): number {
  for (let j = from; j <= text.length - marker.length; j++) {
    if (text[j] === "\\") {
      j++;
      continue;
    }
    if (text.startsWith(marker, j) && !/\s/.test(text[j - 1] ?? " ")) return j;
  }
  return -1;
}

export function parseInline(text: string): Inline[] {
  const out: Inline[] = [];
  let buffer = "";
  const flush = () => {
    if (buffer) out.push({ type: "text", text: buffer });
    buffer = "";
  };
  const push = (node: Inline) => {
    flush();
    out.push(node);
  };

  let i = 0;
  while (i < text.length) {
    const c = text[i]!;
    const rest = text.slice(i);

    if (c === "\\" && i + 1 < text.length && ESCAPABLE.includes(text[i + 1]!)) {
      buffer += text[i + 1];
      i += 2;
      continue;
    }

    if (c === "\n") {
      push({ type: "break" });
      i++;
      continue;
    }

    if (c === "`") {
      const ticks = /^`+/.exec(rest)![0];
      const end = text.indexOf(ticks, i + ticks.length);
      if (end !== -1) {
        push({ type: "code", text: text.slice(i + ticks.length, end).replace(/^ (.*) $/s, "$1") });
        i = end + ticks.length;
        continue;
      }
      buffer += ticks;
      i += ticks.length;
      continue;
    }

    if (c === "[") {
      const link = /^\[((?:\\.|[^\]\\])*)\]\(\s*<?([^\s)>]*)>?(?:\s+"[^"]*")?\s*\)/.exec(rest);
      if (link) {
        const children = parseInline(link[1]!);
        const href = safeHref(link[2]!);
        if (href) push({ type: "link", href, children });
        else {
          flush();
          out.push(...children);
        }
        i += link[0].length;
        continue;
      }
    }

    if ((c === "h" || c === "H") && !/\w/.test(text[i - 1] ?? "")) {
      const url = URL_AT.exec(rest);
      if (url) {
        // Trailing punctuation belongs to the sentence, not the address.
        let href = url[0].replace(/[.,;:!?'"*_]+$/, "");
        while (href.endsWith(")") && (href.match(/\(/g)?.length ?? 0) < (href.match(/\)/g)?.length ?? 0)) href = href.slice(0, -1);
        push({ type: "link", href, children: [{ type: "text", text: href }] });
        i += href.length;
        continue;
      }
    }

    if (c === "~" && rest.startsWith("~~") && !/\s/.test(text[i + 2] ?? " ")) {
      const end = closing(text, "~~", i + 2);
      if (end !== -1) {
        push({ type: "del", children: parseInline(text.slice(i + 2, end)) });
        i = end + 2;
        continue;
      }
    }

    if (c === "*" || c === "_") {
      const double = text[i + 1] === c;
      const marker = double ? c + c : c;
      const after = text[i + marker.length] ?? " ";
      // An underscore inside a word (snake_case) is not emphasis.
      const intraword = c === "_" && /\w/.test(text[i - 1] ?? "");
      if (!/\s/.test(after) && !intraword) {
        let end = closing(text, marker, i + marker.length);
        // `*a **b** c*`: a single marker skips the double ones inside.
        while (end !== -1 && !double && (text[end + 1] === c || text[end - 1] === c)) end = closing(text, marker, end + 1);
        if (end !== -1 && end > i + marker.length && !(c === "_" && /\w/.test(text[end + marker.length] ?? ""))) {
          push({ type: double ? "strong" : "em", children: parseInline(text.slice(i + marker.length, end)) });
          i = end + marker.length;
          continue;
        }
      }
      buffer += marker;
      i += marker.length;
      continue;
    }

    buffer += c;
    i++;
  }
  flush();
  return out;
}

