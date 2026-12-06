import { describe, expect, it } from "vitest";
import { SHORTCUT_ACTIONS, shortcutFor } from "../../src/lib/shortcuts";

const key = (key: string, extra: Partial<KeyboardEvent> = {}) =>
  shortcutFor({ key, code: "", ctrlKey: true, metaKey: false, shiftKey: false, altKey: false, ...extra });

describe("shortcutFor", () => {
  it("selects workspaces with Ctrl+1…9", () => {
    expect(key("1")).toBe("workspace:1");
    expect(key("9")).toBe("workspace:9");
    // Layouts where digits need Shift still report the physical key.
    expect(key("&", { code: "Digit1", shiftKey: true })).toBe("workspace:1");
    expect(key("3", { code: "Numpad3" })).toBe("workspace:3");
    expect(key("1", { ctrlKey: false })).toBeNull();
  });

  it("cycles services with Ctrl+Tab and Ctrl+PageUp/PageDown", () => {
    expect(key("Tab")).toBe("next-service");
    expect(key("Tab", { shiftKey: true })).toBe("previous-service");
    expect(key("PageDown")).toBe("next-service");
    expect(key("PageUp")).toBe("previous-service");
  });

  it("reloads, finds and zooms", () => {
    expect(key("r")).toBe("reload");
    expect(key("F5", { ctrlKey: false })).toBe("reload");
    expect(key("f")).toBe("find");
    expect(key("F", { shiftKey: true })).toBe("find");
    expect(key("+")).toBe("zoom-in");
    expect(key("=")).toBe("zoom-in");
    expect(key("-")).toBe("zoom-out");
    expect(key("0")).toBe("zoom-reset");
  });

  it("goes back and forward with Alt+arrows and the browser keys", () => {
    expect(key("ArrowLeft", { ctrlKey: false, altKey: true })).toBe("back");
    expect(key("ArrowRight", { ctrlKey: false, altKey: true })).toBe("forward");
    expect(key("BrowserBack", { ctrlKey: false })).toBe("back");
    expect(key("BrowserForward", { ctrlKey: false })).toBe("forward");
    expect(key("ArrowLeft", { altKey: true })).toBeNull();
    expect(key("ArrowLeft", { ctrlKey: false })).toBeNull();
  });

  it("accepts Cmd on macOS and leaves Alt and other keys alone", () => {
    expect(key("r", { ctrlKey: false, metaKey: true })).toBe("reload");
    expect(key("r", { altKey: true })).toBeNull();
    expect(key("c")).toBeNull();
    expect(key("f", { ctrlKey: false })).toBeNull();
  });

  it("only returns known actions", () => {
    for (const k of ["1", "Tab", "r", "f", "+", "-", "0"]) {
      expect(SHORTCUT_ACTIONS).toContain(key(k));
    }
  });
});
