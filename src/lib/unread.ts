/**
 * Unread counts read from page titles. Most web apps announce new messages
 * as "(3) Inbox" or "Inbox (3) - user@example.com".
 */

const LEADING = /^\s*[([](\d{1,3}(?:[.,]\d{3})*|\d+)\+?[)\]]/;
// Years such as "Report (2024) - Docs" are not counts.
const BEFORE_SEPARATOR = /\((?!(?:19|20)\d\d\))(\d{1,3}(?:[.,]\d{3})*|\d+)\+?\)\s+[-–—|·]/;
const MAX_COUNT = 99_999;

export function unreadFromTitle(title: string | undefined): number {
  if (!title) return 0;
  const match = LEADING.exec(title) ?? BEFORE_SEPARATOR.exec(title);
  if (!match?.[1]) return 0;
  const count = Number(match[1].replace(/[.,]/g, ""));
  return Number.isFinite(count) ? Math.min(count, MAX_COUNT) : 0;
}

/** Short badge text: "99+" beyond two digits. */
export function badgeText(count: number): string {
  return count > 99 ? "99+" : String(count);
}
