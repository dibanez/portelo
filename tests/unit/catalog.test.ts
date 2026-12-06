import { describe, expect, it } from "vitest";
import { CATALOG, CATEGORIES, catalogEntry, searchCatalog, siteUrl } from "../../src/lib/catalog";

describe("catalog data", () => {
  it("has unique ids that the backend accepts", () => {
    const ids = CATALOG.map((e) => e.id);
    expect(new Set(ids).size).toBe(ids.length);
    // Same rule as sanitize_catalog_id in src-tauri/src/commands.rs.
    for (const id of ids) expect(id).toMatch(/^[a-z0-9-]{1,40}$/);
  });

  it("gives every entry exactly one way to get its address", () => {
    for (const entry of CATALOG) {
      const kinds = [entry.url, entry.site, entry.selfHosted].filter(Boolean);
      expect(kinds, entry.id).toHaveLength(1);
    }
  });

  it("uses valid https addresses for fixed services", () => {
    for (const entry of CATALOG.filter((e) => e.url)) {
      const url = new URL(entry.url as string);
      expect(url.protocol, entry.id).toBe("https:");
    }
    for (const entry of CATALOG.filter((e) => e.iconPage)) {
      expect(new URL(entry.iconPage as string).protocol, entry.id).toBe("https:");
    }
  });

  it("builds site templates around a {site} placeholder", () => {
    for (const entry of CATALOG.filter((e) => e.site)) {
      expect(entry.site?.template, entry.id).toContain("{site}");
      expect(() => new URL(siteUrl(entry, "acme"))).not.toThrow();
    }
  });

  it("uses known categories and hex colours", () => {
    for (const entry of CATALOG) {
      expect(CATEGORIES, entry.id).toContain(entry.category);
      expect(entry.color, entry.id).toMatch(/^#[0-9a-f]{6}$/i);
    }
    for (const category of CATEGORIES) {
      expect(CATALOG.some((e) => e.category === category), category).toBe(true);
    }
  });

  it("bundles drawable logos", () => {
    for (const entry of CATALOG.filter((e) => e.icon)) {
      expect(entry.icon?.path.length, entry.id).toBeGreaterThan(10);
      expect(entry.icon?.hex, entry.id).toMatch(/^[0-9A-F]{6}$/i);
    }
  });
});

describe("catalogEntry", () => {
  it("finds entries by id", () => {
    expect(catalogEntry("slack")?.name).toBe("Slack");
    expect(catalogEntry("nope")).toBeUndefined();
    expect(catalogEntry(null)).toBeUndefined();
    expect(catalogEntry(undefined)).toBeUndefined();
  });
});

describe("searchCatalog", () => {
  it("returns everything for an empty query", () => {
    expect(searchCatalog("")).toHaveLength(CATALOG.length);
    expect(searchCatalog("   ")).toHaveLength(CATALOG.length);
  });

  it("ignores case and accents", () => {
    expect(searchCatalog("TELEGRAM").map((e) => e.id)).toEqual(["telegram"]);
    expect(searchCatalog("mensajeria").length).toBeGreaterThan(3);
    expect(searchCatalog("MENSAJERÍA")).toEqual(searchCatalog("mensajeria"));
  });

  it("matches keywords and requires every term", () => {
    expect(searchCatalog("docker").map((e) => e.id)).toContain("portainer");
    const calendar = searchCatalog("google calendar").map((e) => e.id);
    expect(calendar).toContain("google-calendar");
    expect(calendar).not.toContain("google-drive");
    expect(searchCatalog("slack zzz")).toEqual([]);
  });
});

describe("siteUrl", () => {
  const jira = catalogEntry("jira");

  it("builds the Atlassian address from the site name", () => {
    expect(jira).toBeDefined();
    if (!jira) return;
    expect(siteUrl(jira, "acme")).toBe(jira.site?.template.replace("{site}", "acme"));
  });

  it("cleans pasted URLs and stray characters", () => {
    if (!jira) return;
    const expected = siteUrl(jira, "acme-corp");
    expect(siteUrl(jira, "  https://ACME-corp.atlassian.net/jira/your-work ")).toBe(expected);
    expect(siteUrl(jira, "acme corp!")).toBe(siteUrl(jira, "acmecorp"));
  });

  it("returns nothing for entries without a site template", () => {
    const slack = catalogEntry("slack");
    if (slack) expect(siteUrl(slack, "acme")).toBe("");
  });
});
