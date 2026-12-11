//! Reminders: things to do ("call Ana"), with or without a date, that may
//! repeat and may belong to a service. When one is due Portelo shows a
//! notification, and the reminder waits in the interface until it is done or
//! snoozed.

use chrono::{DateTime, Datelike, Days, Local, Months, NaiveDateTime, TimeZone, Weekday};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};

use crate::config::{new_id, AppConfig, ConfigStore};
use crate::error::{AppError, AppResult};
use crate::views::MAIN_WEBVIEW;

/// Longest text of a reminder, in characters.
pub const MAX_TEXT: usize = 200;
/// Longest snooze, in minutes (a week).
pub const MAX_SNOOZE_MINUTES: u32 = 7 * 24 * 60;

pub const CONFIG_EVENT: &str = "config-changed";

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Repeat {
    #[default]
    Never,
    Daily,
    /// Monday to Friday.
    Weekdays,
    Weekly,
    /// The same day of every month (the last one in shorter months).
    Monthly,
}

impl Repeat {
    fn is_never(&self) -> bool {
        *self == Repeat::Never
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub text: String,
    /// When it is due, in milliseconds since the Unix epoch; `None` is a
    /// task without a date, which never notifies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<i64>,
    #[serde(default, skip_serializing_if = "Repeat::is_never")]
    pub repeat: Repeat,
    /// Service it is about, opened from the reminder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_id: Option<String>,
    /// Postponed until then; a repeating reminder keeps its own times.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snoozed_until: Option<i64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub done: bool,
    /// Its notification was shown and it waits for the user.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fired: bool,
}

impl Reminder {
    /// When it notifies next, if it does.
    pub fn next_alert(&self) -> Option<i64> {
        if self.done || self.fired {
            return None;
        }
        self.snoozed_until.or(self.due)
    }
}

/// A reminder as the interface sends it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderInput {
    pub text: String,
    pub due: Option<i64>,
    #[serde(default)]
    pub repeat: Repeat,
    pub service_id: Option<String>,
}

impl ReminderInput {
    fn validated(self, config: &AppConfig) -> AppResult<Self> {
        let text = self.text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Err(AppError::ReminderTextEmpty);
        }
        if text.chars().count() > MAX_TEXT {
            return Err(AppError::ReminderTextTooLong(MAX_TEXT));
        }
        if self.due.is_none() && !self.repeat.is_never() {
            return Err(AppError::ReminderRepeatWithoutDate);
        }
        if let Some(id) = &self.service_id {
            config.service(id)?;
        }
        Ok(Self { text, ..self })
    }
}

fn reminder_mut<'a>(config: &'a mut AppConfig, id: &str) -> AppResult<&'a mut Reminder> {
    config
        .reminders
        .iter_mut()
        .find(|r| r.id == id)
        .ok_or_else(|| AppError::ReminderNotFound(id.to_string()))
}

pub fn add(config: &mut AppConfig, input: ReminderInput) -> AppResult<String> {
    let input = input.validated(config)?;
    let id = new_id();
    config.reminders.push(Reminder {
        id: id.clone(),
        text: input.text,
        due: input.due,
        repeat: input.repeat,
        service_id: input.service_id,
        snoozed_until: None,
        done: false,
        fired: false,
    });
    Ok(id)
}

/// Replaces what a reminder says and when; it notifies again at its new time.
pub fn update(config: &mut AppConfig, id: &str, input: ReminderInput) -> AppResult<()> {
    let input = input.validated(config)?;
    let reminder = reminder_mut(config, id)?;
    reminder.text = input.text;
    reminder.due = input.due;
    reminder.repeat = input.repeat;
    reminder.service_id = input.service_id;
    reminder.snoozed_until = None;
    reminder.fired = false;
    Ok(())
}

pub fn remove(config: &mut AppConfig, id: &str) -> AppResult<()> {
    reminder_mut(config, id)?;
    config.reminders.retain(|r| r.id != id);
    Ok(())
}

/// Marks a reminder done, or not done again. A repeating one is never done:
/// it moves on to its next time after `now`.
pub fn set_done(config: &mut AppConfig, id: &str, done: bool, now: i64) -> AppResult<()> {
    let reminder = reminder_mut(config, id)?;
    reminder.fired = false;
    reminder.snoozed_until = None;
    match (done, reminder.due) {
        (true, Some(due)) if !reminder.repeat.is_never() => {
            reminder.due = next_due(&Local, due, reminder.repeat, now).or(Some(due));
        }
        _ => reminder.done = done,
    }
    Ok(())
}

pub fn snooze(config: &mut AppConfig, id: &str, minutes: u32, now: i64) -> AppResult<()> {
    if minutes == 0 || minutes > MAX_SNOOZE_MINUTES {
        return Err(AppError::InvalidSnooze);
    }
    let reminder = reminder_mut(config, id)?;
    reminder.snoozed_until = Some(now + i64::from(minutes) * 60_000);
    reminder.fired = false;
    reminder.done = false;
    Ok(())
}

pub fn clear_done(config: &mut AppConfig) {
    config.reminders.retain(|r| !r.done);
}

/// Marks the reminders due by `now` as fired and returns them.
pub fn fire_due(config: &mut AppConfig, now: i64) -> Vec<Reminder> {
    let mut fired = Vec::new();
    for reminder in &mut config.reminders {
        if reminder.next_alert().is_some_and(|at| at <= now) {
            reminder.fired = true;
            fired.push(reminder.clone());
        }
    }
    fired
}

/// The first time of a repeating reminder after `after`, keeping its time
/// of day in `tz`.
pub fn next_due<Tz: TimeZone>(tz: &Tz, due: i64, repeat: Repeat, after: i64) -> Option<i64> {
    let first = tz.timestamp_millis_opt(due).earliest()?.naive_local();
    let step = |n: u32| -> Option<NaiveDateTime> {
        match repeat {
            Repeat::Never => None,
            Repeat::Daily => first.checked_add_days(Days::new(u64::from(n))),
            Repeat::Weekly => first.checked_add_days(Days::new(7 * u64::from(n))),
            // From the first date each time, so the 31st stays the 31st
            // after a shorter month.
            Repeat::Monthly => first.checked_add_months(Months::new(n)),
            Repeat::Weekdays => None,
        }
    };
    if repeat == Repeat::Weekdays {
        let mut day = first;
        for _ in 0..4000 {
            day = day.checked_add_days(Days::new(1))?;
            if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
                continue;
            }
            let at = local_ms(tz, day)?;
            if at > after {
                return Some(at);
            }
        }
        return None;
    }
    // A reminder far in the past jumps ahead without walking every step.
    for n in 1..=40_000 {
        let at = local_ms(tz, step(n)?)?;
        if at > after {
            return Some(at);
        }
    }
    None
}

/// Milliseconds of a local date and time; a time that a clock change skips
/// is taken an hour later.
fn local_ms<Tz: TimeZone>(tz: &Tz, at: NaiveDateTime) -> Option<i64> {
    let local: Option<DateTime<Tz>> = tz.from_local_datetime(&at).earliest().or_else(|| {
        tz.from_local_datetime(&(at + chrono::Duration::hours(1)))
            .earliest()
    });
    local.map(|t| t.timestamp_millis())
}

/// Tells the interface the configuration changed outside a command.
pub fn emit_config<R: Runtime>(app: &AppHandle<R>, config: &AppConfig) {
    let _ = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), CONFIG_EVENT, config);
}

/// Shows the reminders that are due, once each.
pub fn tick<R: Runtime>(app: &AppHandle<R>, now: i64) {
    let store = app.state::<ConfigStore>();
    let due = store
        .snapshot()
        .reminders
        .iter()
        .any(|r| r.next_alert().is_some_and(|at| at <= now));
    if !due {
        return;
    }
    let (fired, config) = match store.update(|c| Ok(fire_due(c, now))) {
        Ok(result) => result,
        Err(e) => {
            log::warn!("cannot store the reminders that are due: {e}");
            return;
        }
    };
    let texts = crate::i18n::texts(config.language());
    for reminder in &fired {
        let service = reminder
            .service_id
            .as_ref()
            .and_then(|id| config.service(id).ok())
            .map(|s| s.name.as_str());
        crate::alerts::show(
            app,
            &reminder.text,
            service.unwrap_or(texts.reminder),
            Some(&reminder.id),
        );
    }
    emit_config(app, &config);
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, NaiveDate};

    fn ms(tz: &FixedOffset, y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        let at = NaiveDate::from_ymd_opt(y, m, d)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap();
        tz.from_local_datetime(&at).unwrap().timestamp_millis()
    }

    fn input(text: &str, due: Option<i64>, repeat: Repeat) -> ReminderInput {
        ReminderInput {
            text: text.into(),
            due,
            repeat,
            service_id: None,
        }
    }

    #[test]
    fn repeats_keep_the_time_of_day() {
        let tz = FixedOffset::east_opt(3600).unwrap();
        // Friday 2026-12-11 09:00.
        let due = ms(&tz, 2026, 12, 11, 9, 0);
        let next = |repeat, after| next_due(&tz, due, repeat, after);
        assert_eq!(next(Repeat::Daily, due), Some(ms(&tz, 2026, 12, 12, 9, 0)));
        assert_eq!(
            next(Repeat::Weekdays, due),
            Some(ms(&tz, 2026, 12, 14, 9, 0))
        );
        assert_eq!(next(Repeat::Weekly, due), Some(ms(&tz, 2026, 12, 18, 9, 0)));
        assert_eq!(next(Repeat::Monthly, due), Some(ms(&tz, 2027, 1, 11, 9, 0)));
        assert_eq!(next(Repeat::Never, due), None);
        // Done late, it skips the times already past.
        let later = ms(&tz, 2026, 12, 20, 10, 0);
        assert_eq!(
            next(Repeat::Daily, later),
            Some(ms(&tz, 2026, 12, 21, 9, 0))
        );
        assert_eq!(
            next(Repeat::Weekdays, later),
            Some(ms(&tz, 2026, 12, 21, 9, 0))
        );
    }

    #[test]
    fn monthly_reminders_stay_on_their_day() {
        let tz = FixedOffset::east_opt(0).unwrap();
        let due = ms(&tz, 2027, 1, 31, 18, 30);
        let feb = next_due(&tz, due, Repeat::Monthly, due).unwrap();
        assert_eq!(feb, ms(&tz, 2027, 2, 28, 18, 30));
        assert_eq!(
            next_due(&tz, due, Repeat::Monthly, feb),
            Some(ms(&tz, 2027, 3, 31, 18, 30))
        );
    }

    #[test]
    fn validates_what_it_stores() {
        let mut config = AppConfig::default();
        let code = |r: AppResult<String>| r.unwrap_err().code();
        let mut c = config.clone();
        assert_eq!(
            code(add(&mut c, input("  ", None, Repeat::Never))),
            "reminder_text_empty"
        );
        assert_eq!(
            code(add(&mut c, input(&"x".repeat(201), None, Repeat::Never))),
            "reminder_text_too_long"
        );
        assert_eq!(
            code(add(&mut c, input("Llamar", None, Repeat::Daily))),
            "reminder_repeat_without_date"
        );
        let mut with_service = input("Llamar", None, Repeat::Never);
        with_service.service_id = Some("gone".into());
        assert_eq!(code(add(&mut c, with_service)), "service_not_found");
        let id = add(
            &mut config,
            input("  Llamar   a Ana ", Some(10), Repeat::Never),
        )
        .unwrap();
        assert_eq!(config.reminders[0].text, "Llamar a Ana");
        assert_eq!(
            remove(&mut config, "nope").unwrap_err().code(),
            "reminder_not_found"
        );
        remove(&mut config, &id).unwrap();
        assert!(config.reminders.is_empty());
    }

    #[test]
    fn fires_once_and_waits_for_the_user() {
        let mut config = AppConfig::default();
        let call = add(
            &mut config,
            input("Llamar a Ana", Some(1_000), Repeat::Never),
        )
        .unwrap();
        add(&mut config, input("Sin fecha", None, Repeat::Never)).unwrap();
        add(
            &mut config,
            input("Mañana", Some(100_000_000), Repeat::Never),
        )
        .unwrap();
        assert!(fire_due(&mut config, 999).is_empty());
        let fired = fire_due(&mut config, 1_000);
        assert_eq!(fired.len(), 1);
        assert_eq!(fired[0].id, call);
        assert!(fire_due(&mut config, 2_000).is_empty());

        // Snoozed, it comes back later.
        snooze(&mut config, &call, 10, 2_000).unwrap();
        assert!(fire_due(&mut config, 2_000 + 10 * 60_000 - 1).is_empty());
        assert_eq!(fire_due(&mut config, 2_000 + 10 * 60_000).len(), 1);
        assert_eq!(
            snooze(&mut config, &call, 0, 0).unwrap_err().code(),
            "invalid_snooze"
        );

        set_done(&mut config, &call, true, 3_000).unwrap();
        let done = &config.reminders[0];
        assert!(done.done && !done.fired && done.snoozed_until.is_none());
        set_done(&mut config, &call, false, 3_000).unwrap();
        assert!(!config.reminders[0].done);
        set_done(&mut config, &call, true, 3_000).unwrap();
        clear_done(&mut config);
        assert_eq!(config.reminders.len(), 2);
    }

    #[test]
    fn a_repeating_reminder_moves_on_when_done() {
        let mut config = AppConfig::default();
        let day = 24 * 60 * 60_000;
        let id = add(
            &mut config,
            input("Revisar el correo", Some(day), Repeat::Daily),
        )
        .unwrap();
        assert_eq!(fire_due(&mut config, day).len(), 1);
        // Snoozing does not move its own time.
        snooze(&mut config, &id, 30, day).unwrap();
        assert_eq!(config.reminders[0].due, Some(day));
        set_done(&mut config, &id, true, day + 60_000).unwrap();
        let reminder = &config.reminders[0];
        assert!(!reminder.done && !reminder.fired);
        assert!(reminder.due.unwrap() > day + 60_000);
        assert!(reminder.due.unwrap() <= 2 * day + 2 * 60 * 60_000);
    }

    #[test]
    fn editing_a_fired_reminder_notifies_again() {
        let mut config = AppConfig::default();
        let id = add(
            &mut config,
            input("Enviar el informe", Some(1), Repeat::Never),
        )
        .unwrap();
        fire_due(&mut config, 1);
        update(
            &mut config,
            &id,
            input("Enviar el informe a Luis", Some(50), Repeat::Never),
        )
        .unwrap();
        let reminder = &config.reminders[0];
        assert_eq!(
            (reminder.text.as_str(), reminder.fired),
            ("Enviar el informe a Luis", false)
        );
        assert_eq!(fire_due(&mut config, 50).len(), 1);
    }
}
