import { afterEach, describe, expect, it, vi } from "vitest";
import { applyTheme, isDark } from "../../src/lib/theme";

function fakeMedia(matches: boolean) {
  const listeners = new Set<() => void>();
  const media = {
    matches,
    addEventListener: (_: string, fn: () => void) => listeners.add(fn),
    removeEventListener: (_: string, fn: () => void) => listeners.delete(fn),
    change(next: boolean) {
      media.matches = next;
      for (const fn of listeners) fn();
    },
    listeners,
  };
  vi.stubGlobal("matchMedia", () => media);
  return media;
}

afterEach(() => {
  vi.unstubAllGlobals();
  document.documentElement.classList.remove("dark");
});

describe("theme", () => {
  it("decides from the setting and the desktop", () => {
    expect(isDark("dark", false)).toBe(true);
    expect(isDark("light", true)).toBe(false);
    expect(isDark("system", true)).toBe(true);
    expect(isDark(undefined, false)).toBe(false);
  });

  it("follows the desktop only for the system theme", () => {
    const media = fakeMedia(false);
    const dark = () => document.documentElement.classList.contains("dark");
    applyTheme(undefined);
    expect(dark()).toBe(false);
    media.change(true);
    expect(dark()).toBe(true);

    applyTheme("light");
    expect(dark()).toBe(false);
    expect(media.listeners.size).toBe(0);
    media.change(true);
    expect(dark()).toBe(false);

    applyTheme("dark");
    expect(dark()).toBe(true);
  });
});
