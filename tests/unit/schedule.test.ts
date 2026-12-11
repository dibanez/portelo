import { afterEach, describe, expect, it } from "vitest";
import { setLanguage } from "../../src/lib/i18n";
import {
  clock,
  countdown,
  fromLocalInput,
  hoursAllow,
  nextAlert,
  parseClock,
  reminderGroup,
  sortReminders,
  toLocalInput,
  weekday,
  whenLabel,
} from "../../src/lib/schedule";
import type { NotificationHours, Reminder } from "../../src/lib/types";

/** A local date: 2026-12-14 is a Monday. */
const at = (day: number, hour: number, minute = 0) => new Date(2026, 11, 14 + day, hour, minute);

afterEach(() => setLanguage("es"));

describe("notification hours", () => {
  const office: NotificationHours = { days: [0, 1, 2, 3, 4], from: 9 * 60, to: 18 * 60 };

  it("numbers the days from Monday", () => {
    expect(weekday(at(0, 12))).toBe(0);
    expect(weekday(at(6, 12))).toBe(6);
  });

  it("allows office hours on weekdays only", () => {
    expect(hoursAllow(office, at(0, 9))).toBe(true);
    expect(hoursAllow(office, at(4, 17, 59))).toBe(true);
    expect(hoursAllow(office, at(4, 18))).toBe(false);
    expect(hoursAllow(office, at(2, 8, 59))).toBe(false);
    expect(hoursAllow(office, at(5, 12))).toBe(false);
  });

  it("carries a night over to the next day", () => {
    const nights: NotificationHours = { days: [4, 5], from: 22 * 60, to: 2 * 60 };
    expect(hoursAllow(nights, at(4, 23))).toBe(true);
    expect(hoursAllow(nights, at(5, 1, 59))).toBe(true);
    expect(hoursAllow(nights, at(6, 1))).toBe(true);
    expect(hoursAllow(nights, at(6, 2))).toBe(false);
    expect(hoursAllow(nights, at(4, 1))).toBe(false);
  });

  it("treats equal times as the whole day", () => {
    const weekend: NotificationHours = { days: [5, 6], from: 0, to: 0 };
    expect(hoursAllow(weekend, at(5, 0))).toBe(true);
    expect(hoursAllow(weekend, at(6, 23, 59))).toBe(true);
    expect(hoursAllow(weekend, at(0, 12))).toBe(false);
  });

  it("reads and writes clock times", () => {
    expect(clock(9 * 60 + 5)).toBe("09:05");
    expect(parseClock("9:05")).toBe(545);
    expect(parseClock(" 23:59 ")).toBe(1439);
    for (const bad of ["24:00", "12:60", "", "noon"]) expect(parseClock(bad)).toBeNull();
  });
});

describe("pomodoro", () => {
  it("counts down in minutes and seconds", () => {
    expect(countdown(25 * 60_000, 0)).toBe("25:00");
    expect(countdown(61_000, 500)).toBe("1:01");
    expect(countdown(0, 5_000)).toBe("0:00");
  });
});

describe("reminders", () => {
  const now = at(0, 12).getTime();
  const reminder = (extra: Partial<Reminder>): Reminder => ({ id: extra.text ?? "r", text: "r", ...extra });

  it("round-trips the date field in local time", () => {
    expect(toLocalInput(at(1, 9, 30).getTime())).toBe("2026-12-15T09:30");
    expect(fromLocalInput("2026-12-15T09:30")).toBe(at(1, 9, 30).getTime());
    expect(fromLocalInput("")).toBeNull();
  });

  it("groups and sorts them", () => {
    const list = [
      reminder({ text: "sin fecha" }),
      reminder({ text: "hecho", done: true, due: now - 1 }),
      reminder({ text: "mañana", due: at(1, 9).getTime() }),
      reminder({ text: "esta tarde", due: at(0, 18).getTime() }),
      reminder({ text: "avisado", fired: true, due: now - 60_000 }),
      reminder({ text: "pospuesto", due: now - 60_000, snoozedUntil: at(0, 13).getTime() }),
    ];
    expect(list.map((r) => reminderGroup(r, now))).toEqual(["undated", "done", "later", "today", "due", "today"]);
    expect(sortReminders(list, now).map((r) => r.text)).toEqual([
      "avisado",
      "pospuesto",
      "esta tarde",
      "mañana",
      "sin fecha",
      "hecho",
    ]);
  });

  it("knows when one notifies next", () => {
    expect(nextAlert(reminder({ due: 5 }))).toBe(5);
    expect(nextAlert(reminder({ due: 5, snoozedUntil: 9 }))).toBe(9);
    expect(nextAlert(reminder({ due: 5, fired: true }))).toBeNull();
    expect(nextAlert(reminder({ due: 5, done: true }))).toBeNull();
    expect(nextAlert(reminder({}))).toBeNull();
  });

  it("names the day in words when it is close", () => {
    expect(whenLabel(at(0, 18).getTime(), now)).toBe("hoy, 18:00");
    expect(whenLabel(at(1, 9, 30).getTime(), now)).toBe("mañana, 09:30");
    expect(whenLabel(at(-1, 9).getTime(), now)).toBe("ayer, 09:00");
    expect(whenLabel(at(4, 10).getTime(), now)).toMatch(/18.*dic.*10:00/);
    setLanguage("en");
    expect(whenLabel(at(1, 9, 30).getTime(), now)).toBe("tomorrow, 09:30");
  });
});
