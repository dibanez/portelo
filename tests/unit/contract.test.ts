/**
 * Cross-checks between the Rust backend and the Vue frontend, so a command or
 * an error code added on one side cannot be forgotten on the other.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { errorMessage } from "../../src/lib/messages";
import { SHORTCUT_ACTIONS } from "../../src/lib/shortcuts";

const root = resolve(__dirname, "../..");
const read = (path: string) => readFileSync(resolve(root, path), "utf8");

const matches = (text: string, pattern: RegExp) => [...text.matchAll(pattern)].map((m) => m[1] as string);

const manifestCommands = (() => {
  const block = read("src-tauri/build.rs").match(/APP_COMMANDS[^=]*= &\[([^\]]*)\]/)?.[1] ?? "";
  return matches(block, /"([a-z_]+)"/g).sort();
})();
const registeredCommands = matches(read("src-tauri/src/lib.rs"), /commands::([a-z_]+)/g).sort();
const permissions = (JSON.parse(read("src-tauri/capabilities/main.json")).permissions as string[])
  .filter((p) => p.startsWith("allow-"))
  .map((p) => p.slice("allow-".length).replaceAll("-", "_"))
  .sort();
const invokedCommands = [...new Set(matches(read("src/lib/api.ts"), /invoke<[^>]*>\("([a-z_]+)"/g))].sort();
const errorCodes = matches(read("src-tauri/src/error.rs"), /=> "([a-z_]+)"/g);

describe("backend/frontend contract", () => {
  it("lists at least the core commands", () => {
    expect(manifestCommands).toContain("get_state");
    expect(manifestCommands.length).toBeGreaterThan(15);
  });

  it("registers every manifest command in the invoke handler", () => {
    expect(registeredCommands).toEqual(manifestCommands);
  });

  it("grants every command, and only those, to the main webview", () => {
    expect(permissions).toEqual(manifestCommands);
  });

  it("only invokes commands that exist", () => {
    for (const command of invokedCommands) expect(manifestCommands).toContain(command);
  });

  it("uses every command from the interface", () => {
    expect(invokedCommands).toEqual(manifestCommands);
  });

  it("restricts the capability to the local main webview", () => {
    const capability = JSON.parse(read("src-tauri/capabilities/main.json"));
    expect(capability.webviews).toEqual(["main"]);
    expect(capability.remote).toBeUndefined();
  });

  it("has a Spanish message for every backend error code", () => {
    expect(errorCodes.length).toBeGreaterThan(10);
    expect(new Set(errorCodes).size).toBe(errorCodes.length);
    for (const code of errorCodes) {
      expect(errorMessage({ code, message: "x" }), code).not.toMatch(/^Error inesperado/);
    }
  });

  it("names the same shortcut actions on both sides", () => {
    const rust = read("src-tauri/src/shortcuts.rs");
    const rustActions = matches(rust, /=> "([a-z-]+)"\.into\(\)/g);
    expect(rust).toContain('format!("workspace:{n}")');
    const ui = SHORTCUT_ACTIONS.filter((a) => !a.startsWith("workspace:"));
    expect([...ui].sort()).toEqual([...rustActions].sort());
    expect(SHORTCUT_ACTIONS.filter((a) => a.startsWith("workspace:"))).toHaveLength(9);
  });

  it("listens to every event the backend emits", () => {
    const rustEvents = [
      ...matches(read("src-tauri/src/views.rs"), /_EVENT: &str = "([a-z-]+)"/g),
      ...matches(read("src-tauri/src/shortcuts.rs"), /_EVENT: &str = "([a-z-]+)"/g),
      ...matches(read("src-tauri/src/downloads.rs"), /_EVENT: &str = "([a-z-]+)"/g),
      ...matches(read("src-tauri/src/tray.rs"), /_EVENT: &str = "([a-z-]+)"/g),
    ].sort();
    const uiEvents = matches(read("src/lib/api.ts"), /listen<[^>]*>\("([a-z-]+)"/g).sort();
    expect(uiEvents).toEqual(rustEvents);
  });

  it("keeps the CSP free of remote sources", () => {
    const csp: string = JSON.parse(read("src-tauri/tauri.conf.json")).app.security.csp;
    expect(csp).toContain("default-src 'self'");
    expect(csp).not.toMatch(/https?:\/\/(?!ipc\.localhost)/);
    expect(csp).not.toContain("blob:");
  });
});
