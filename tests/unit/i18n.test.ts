/**
 * Checks of the interface translation: every text marked with t() or N_()
 * has an English translation with the same placeholders, the dictionary
 * holds nothing else, and templates show no unmarked text.
 */
import { readdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { language, setLanguage, t } from "../../src/lib/i18n";
import en from "../../src/lib/locales/en";

const root = resolve(__dirname, "../..");

function sources(dir: string): string[] {
  return readdirSync(join(root, dir), { withFileTypes: true }).flatMap((entry) => {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) return entry.name === "locales" ? [] : sources(path);
    return /\.(vue|ts)$/.test(entry.name) ? [path] : [];
  });
}

const files = sources("src").map((path) => ({ path, text: readFileSync(join(root, path), "utf8") }));

/** First argument of every t("…") / N_("…") call, decoding JS escapes. */
const marked = files.flatMap(({ path, text }) =>
  [...text.matchAll(/\b(?:t|N_)\(\s*(["'])((?:\\.|(?!\1)[^\\])*)\1/gs)].map((m) => ({
    path,
    text: JSON.parse(`"${(m[2] as string).replace(/\\'/g, "'").replace(/"/g, '\\"')}"`) as string,
  })),
);
const placeholders = (text: string) => [...text.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();

/** Visible text of a template that is not inside {{ }} or a bound attribute. */
function unmarkedTemplateText(source: string): string[] {
  const template = /<template>([\s\S]*)<\/template>\s*(?:<style|$)/.exec(source)?.[1] ?? "";
  const withoutComments = template.replace(/<!--[\s\S]*?-->/g, "");
  const textNodes = [...withoutComments.replace(/\{\{[\s\S]*?\}\}/g, " ").matchAll(/>([^<>]+)</g)].map((m) => m[1] as string);
  const attributes = [...withoutComments.matchAll(/\s(?:title|placeholder|aria-label|alt|label)="([^"]*)"/g)].map((m) => m[1] as string);
  return [...textNodes, ...attributes]
    .map((s) => s.replace(/\s+/g, " ").trim())
    // Words of two letters or more; the brand and language names stay as they are.
    .filter((s) => /\p{L}{2,}/u.test(s) && !["Portelo", "English", "Español"].includes(s));
}

afterEach(() => setLanguage("es"));

describe("translations", () => {
  it("translates every marked text, keeping its placeholders", () => {
    expect(marked.length).toBeGreaterThan(100);
    const missing = [...new Set(marked.filter((m) => !(m.text in en)).map((m) => `${m.path}: ${m.text}`))];
    expect(missing).toEqual([]);
    for (const [spanish, english] of Object.entries(en)) {
      expect(placeholders(english), spanish).toEqual(placeholders(spanish));
    }
  });

  it("has no unused translations", () => {
    const used = new Set(marked.map((m) => m.text));
    expect(Object.keys(en).filter((k) => !used.has(k))).toEqual([]);
  });

  it("leaves no unmarked text in templates", () => {
    const unmarked = files
      .filter((f) => f.path.endsWith(".vue"))
      .flatMap(({ path, text }) => unmarkedTemplateText(text).map((s) => `${path}: ${s}`));
    expect(unmarked).toEqual([]);
  });

  it("switches language and fills placeholders", () => {
    expect(t("Guardar")).toBe("Guardar");
    setLanguage("en");
    expect(language.value).toBe("en");
    expect(document.documentElement.lang).toBe("en");
    expect(t("Guardar")).toBe("Save");
    expect(t("{n} vistas cargadas", { n: 3 })).toBe("3 views loaded");
    // Unknown texts and placeholders stay as they are.
    expect(t("Texto nuevo {x}", {})).toBe("Texto nuevo {x}");
  });
});
