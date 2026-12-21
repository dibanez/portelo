/**
 * Keyboard shortcuts of the Portelo UI. Keys pressed inside a service
 * webview are mapped in Rust (src-tauri/src/shortcuts.rs) to the same action
 * names; both lists must stay in sync (checked by the contract test).
 */

export const SHORTCUT_ACTIONS = [
  ...Array.from({ length: 9 }, (_, i) => `workspace:${i + 1}`),
  "next-service",
  "previous-service",
  "reload",
  "find",
  "zoom-in",
  "zoom-out",
  "zoom-reset",
  "back",
  "forward",
  "quick-switch",
  "assistant",
] as const;

export type ShortcutAction = (typeof SHORTCUT_ACTIONS)[number];

type KeyInput = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey">;

/** Maps a key press in the UI to a shortcut action, if any. */
export function shortcutFor(event: KeyInput): ShortcutAction | null {
  const ctrl = event.ctrlKey || event.metaKey;
  if (event.altKey) {
    if (ctrl || event.shiftKey) return null;
    if (event.key === "ArrowLeft") return "back";
    if (event.key === "ArrowRight") return "forward";
    return null;
  }
  if (!ctrl) {
    switch (event.key) {
      case "F5":
        return "reload";
      case "BrowserBack":
        return "back";
      case "BrowserForward":
        return "forward";
      default:
        return null;
    }
  }
  // `code` keeps digits working on layouts where they need Shift.
  const digit = /^(?:Digit|Numpad)([1-9])$/.exec(event.code)?.[1] ?? (/^[1-9]$/.test(event.key) ? event.key : null);
  if (digit) return `workspace:${digit}` as ShortcutAction;
  switch (event.key) {
    case "Tab":
      return event.shiftKey ? "previous-service" : "next-service";
    case "PageDown":
      return "next-service";
    case "PageUp":
      return "previous-service";
    case "r":
    case "R":
    case "F5":
      return "reload";
    case "f":
    case "F":
      return "find";
    case "k":
    case "K":
      return "quick-switch";
    case "j":
    case "J":
      return "assistant";
    case "+":
    case "=":
      return "zoom-in";
    case "-":
    case "_":
      return "zoom-out";
    case "0":
      return "zoom-reset";
    default:
      return null;
  }
}
