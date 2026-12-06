import { describe, expect, it } from "vitest";
import { badgeText, unreadFromTitle } from "../../src/lib/unread";

describe("unreadFromTitle", () => {
  it("reads leading counts", () => {
    expect(unreadFromTitle("(3) WhatsApp")).toBe(3);
    expect(unreadFromTitle("(12) Chat | Microsoft Teams")).toBe(12);
    expect(unreadFromTitle("[5] Mattermost")).toBe(5);
    expect(unreadFromTitle("(99+) Inbox")).toBe(99);
  });

  it("reads Gmail-style counts before a separator", () => {
    expect(unreadFromTitle("Recibidos (4) - ana@example.com - Gmail")).toBe(4);
    expect(unreadFromTitle("Inbox (1,234) - ana@example.com")).toBe(1234);
  });

  it("ignores titles without a count, and years", () => {
    expect(unreadFromTitle(undefined)).toBe(0);
    expect(unreadFromTitle("")).toBe(0);
    expect(unreadFromTitle("Slack | general")).toBe(0);
    expect(unreadFromTitle("Informe (2024) - Docs")).toBe(0);
    expect(unreadFromTitle("Version 2 (beta)")).toBe(0);
  });

  it("caps absurd values", () => {
    expect(unreadFromTitle("(123456789) x")).toBe(99_999);
  });
});

describe("badgeText", () => {
  it("shortens big counts", () => {
    expect(badgeText(7)).toBe("7");
    expect(badgeText(99)).toBe("99");
    expect(badgeText(100)).toBe("99+");
  });
});
