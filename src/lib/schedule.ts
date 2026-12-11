/**
 * Times of the notification hours, the pomodoro and the reminders, as the
 * interface shows them. The rules match `quiet.rs` and `reminders.rs`.
 */
import { localeTag, t } from "./i18n";
import type { NotificationHours, Reminder, Repeat } from "./types";

/** Day of the week as Rust numbers it: 0 is Monday, 6 is Sunday. */
export function weekday(date: Date): number {
  return (date.getDay() + 6) % 7;
}

/** Whether a workspace with these hours may notify at `date`. */
export function hoursAllow(hours: NotificationHours, date: Date): boolean {
  const day = weekday(date);
  const minute = date.getHours() * 60 + date.getMinutes();
  const on = (d: number) => hours.days.includes(d);
  if (hours.from === hours.to) return on(day);
  if (hours.from < hours.to) return on(day) && minute >= hours.from && minute < hours.to;
  return (on(day) && minute >= hours.from) || (on((day + 6) % 7) && minute < hours.to);
}

/** "09:05" from minutes after midnight. */
export function clock(minutes: number): string {
  return `${String(Math.floor(minutes / 60)).padStart(2, "0")}:${String(minutes % 60).padStart(2, "0")}`;
}

/** Minutes after midnight from "09:05"; null if it is not a time. */
export function parseClock(text: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(text.trim());
  if (!match) return null;
  const [hours, minutes] = [Number(match[1]), Number(match[2])];
  return hours < 24 && minutes < 60 ? hours * 60 + minutes : null;
}

/** "24:59" left until `endsAt`, never below zero. */
export function countdown(endsAt: number, now: number): string {
  const seconds = Math.max(0, Math.ceil((endsAt - now) / 1000));
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Value of an `<input type="datetime-local">` for a moment, in local time. */
export function toLocalInput(ms: number): string {
  const d = new Date(ms);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

/** Moment of an `<input type="datetime-local">` value; null if empty or invalid. */
export function fromLocalInput(value: string): number | null {
  if (!value) return null;
  const ms = new Date(value).getTime();
  return Number.isNaN(ms) ? null : ms;
}

/** When a reminder notifies next, if it does. */
export function nextAlert(reminder: Reminder): number | null {
  if (reminder.done || reminder.fired) return null;
  return reminder.snoozedUntil ?? reminder.due ?? null;
}

export type ReminderGroup = "due" | "today" | "later" | "undated" | "done";

/** Where a reminder is listed: waiting for the user, today, later, without a date or done. */
export function reminderGroup(reminder: Reminder, now: number): ReminderGroup {
  if (reminder.done) return "done";
  if (reminder.fired) return "due";
  const at = reminder.snoozedUntil ?? reminder.due;
  if (at === undefined) return "undated";
  if (at <= now) return "due";
  const end = new Date(now);
  end.setHours(23, 59, 59, 999);
  return at <= end.getTime() ? "today" : "later";
}

/** Reminders in the order they are listed: by group, then by time, then as added. */
export function sortReminders(reminders: Reminder[], now: number): Reminder[] {
  const order: ReminderGroup[] = ["due", "today", "later", "undated", "done"];
  return reminders
    .map((reminder, index) => ({ reminder, index }))
    .sort((a, b) => {
      const group = order.indexOf(reminderGroup(a.reminder, now)) - order.indexOf(reminderGroup(b.reminder, now));
      if (group) return group;
      const at = (r: Reminder) => r.snoozedUntil ?? r.due ?? Number.MAX_SAFE_INTEGER;
      return at(a.reminder) - at(b.reminder) || a.index - b.index;
    })
    .map((entry) => entry.reminder);
}

/** "hoy, 09:30", "mañana, 18:00" or "vie 18 dic, 10:00". */
export function whenLabel(ms: number, now: number): string {
  const date = new Date(ms);
  const time = date.toLocaleTimeString(localeTag(), { hour: "2-digit", minute: "2-digit" });
  const dayStart = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((dayStart(date) - dayStart(new Date(now))) / 86_400_000);
  if (days === 0) return t("hoy, {time}", { time });
  if (days === 1) return t("mañana, {time}", { time });
  if (days === -1) return t("ayer, {time}", { time });
  const sameYear = date.getFullYear() === new Date(now).getFullYear();
  const day = date.toLocaleDateString(localeTag(), {
    weekday: "short",
    day: "numeric",
    month: "short",
    ...(sameYear ? {} : { year: "numeric" }),
  });
  return `${day}, ${time}`;
}

export const REPEATS: Repeat[] = ["never", "daily", "weekdays", "weekly", "monthly"];
