import type { Theme } from "./types";

const DARK_QUERY = "(prefers-color-scheme: dark)";

let stopFollowing: (() => void) | null = null;

/** Whether the interface should be dark for this theme setting right now. */
export function isDark(theme: Theme | undefined, systemDark: boolean): boolean {
  return theme === "dark" || ((theme ?? "system") === "system" && systemDark);
}

/** Puts the `dark` class on the document, following the desktop for "system". */
export function applyTheme(theme: Theme | undefined): void {
  stopFollowing?.();
  stopFollowing = null;
  const media = typeof window.matchMedia === "function" ? window.matchMedia(DARK_QUERY) : null;
  const update = () =>
    document.documentElement.classList.toggle("dark", isDark(theme, media?.matches ?? false));
  update();
  if (media && (theme ?? "system") === "system") {
    media.addEventListener("change", update);
    stopFollowing = () => media.removeEventListener("change", update);
  }
}
