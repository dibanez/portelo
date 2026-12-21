import { describe, expect, it } from "vitest";
import { parseInline, parseMarkdown, safeHref } from "../../src/lib/markdown";

const text = (t: string) => ({ type: "text", text: t });

describe("parseInline", () => {
  it("reads emphasis, code and strikethrough", () => {
    expect(parseInline("a **b** *c* _d_ `e*f` ~~g~~")).toEqual([
      text("a "),
      { type: "strong", children: [text("b")] },
      text(" "),
      { type: "em", children: [text("c")] },
      text(" "),
      { type: "em", children: [text("d")] },
      text(" "),
      { type: "code", text: "e*f" },
      text(" "),
      { type: "del", children: [text("g")] },
    ]);
  });

  it("nests emphasis", () => {
    expect(parseInline("*a **b** c*")).toEqual([
      { type: "em", children: [text("a "), { type: "strong", children: [text("b")] }, text(" c")] },
    ]);
  });

  it("leaves unfinished or loose markers as text", () => {
    expect(parseInline("**bold in progress")).toEqual([text("**bold in progress")]);
    expect(parseInline("2 * 3 * 4")).toEqual([text("2 * 3 * 4")]);
    expect(parseInline("snake_case_name")).toEqual([text("snake_case_name")]);
    expect(parseInline("`open")).toEqual([text("`open")]);
  });

  it("honours escapes", () => {
    expect(parseInline("\\*not em\\*")).toEqual([text("*not em*")]);
  });

  it("turns line breaks into breaks", () => {
    expect(parseInline("a\nb")).toEqual([text("a"), { type: "break" }, text("b")]);
  });

  it("only links to web addresses", () => {
    expect(parseInline("[docs](https://example.com/a)")).toEqual([
      { type: "link", href: "https://example.com/a", children: [text("docs")] },
    ]);
    expect(parseInline("[x](javascript:alert(1))")).toEqual([text("x"), text(")")]);
    expect(parseInline("[file](file:///etc/passwd)")).toEqual([text("file")]);
    expect(parseInline("[rel](/local)")).toEqual([text("rel")]);
  });

  it("finds bare addresses without the punctuation after them", () => {
    expect(parseInline("See https://example.com/a_b. Or (https://example.com/x)")).toEqual([
      text("See "),
      { type: "link", href: "https://example.com/a_b", children: [text("https://example.com/a_b")] },
      text(". Or ("),
      { type: "link", href: "https://example.com/x", children: [text("https://example.com/x")] },
      text(")"),
    ]);
  });
});

describe("parseMarkdown", () => {
  it("reads headings, paragraphs and rules", () => {
    expect(parseMarkdown("# Title\n\nOne\ntwo\n\n---\n")).toEqual([
      { type: "heading", level: 1, children: [text("Title")] },
      { type: "paragraph", children: [text("One"), { type: "break" }, text("two")] },
      { type: "rule" },
    ]);
  });

  it("reads lists, nested and ordered", () => {
    const [list] = parseMarkdown("- a\n- b\n  - c\n- d");
    expect(list).toMatchObject({ type: "list", ordered: false });
    expect(list!.type === "list" && list!.items.length).toBe(3);
    expect(list!.type === "list" && list!.items[1]).toEqual([
      { type: "paragraph", children: [text("b")] },
      { type: "list", ordered: false, start: 1, items: [[{ type: "paragraph", children: [text("c")] }]] },
    ]);
    expect(parseMarkdown("3. x\n4. y")[0]).toMatchObject({ type: "list", ordered: true, start: 3 });
  });

  it("keeps a loose list together", () => {
    const blocks = parseMarkdown("1. a\n\n2. b\n\nafter");
    expect(blocks).toHaveLength(2);
    expect(blocks[0]!.type === "list" && blocks[0]!.items).toHaveLength(2);
  });

  it("reads code blocks verbatim, also unfinished ones", () => {
    expect(parseMarkdown("```js\nconst a = **1**;\n```")).toEqual([{ type: "code", lang: "js", text: "const a = **1**;" }]);
    expect(parseMarkdown("```\nstreaming")).toEqual([{ type: "code", lang: "", text: "streaming" }]);
  });

  it("reads quotes", () => {
    expect(parseMarkdown("> **a**\n> b")).toEqual([
      { type: "quote", children: [{ type: "paragraph", children: [{ type: "strong", children: [text("a")] }, { type: "break" }, text("b")] }] },
    ]);
  });

  it("reads tables", () => {
    expect(parseMarkdown("| A | B |\n|:--|--:|\n| 1 | **2** |\n| 3 |")).toEqual([
      {
        type: "table",
        align: ["left", "right"],
        header: [[text("A")], [text("B")]],
        rows: [
          [[text("1")], [{ type: "strong", children: [text("2")] }]],
          [[text("3")], []],
        ],
      },
    ]);
  });
});

describe("safeHref", () => {
  it("accepts only http and https", () => {
    expect(safeHref(" https://a.example/x ")).toBe("https://a.example/x");
    expect(safeHref("HTTP://a.example")).toBe("HTTP://a.example");
    for (const bad of ["javascript:alert(1)", "data:text/html,x", "mailto:a@b.c", "//a.example", "https://a b"]) {
      expect(safeHref(bad)).toBeNull();
    }
  });
});
