//! When service notifications are silenced besides "do not disturb" and a
//! muted service: outside the notification hours of a workspace, and during
//! the focus time of a pomodoro (for services not allowed to interrupt it).

use std::sync::Mutex;

use chrono::{Datelike, Local, Timelike};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, EventTarget, Manager, Runtime};

use crate::config::{AppConfig, ConfigStore};
use crate::error::{AppError, AppResult};
use crate::i18n;
use crate::views::MAIN_WEBVIEW;

pub const MINUTES_PER_DAY: u16 = 24 * 60;

/// The days and hours a workspace notifies: outside them its services are
/// silent. `from` and `to` are minutes after midnight; `to` before `from` is
/// a night that ends the next day, and `from == to` is the whole day.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NotificationHours {
    /// Days of the week, 0 (Monday) to 6 (Sunday), in order.
    pub days: Vec<u8>,
    pub from: u16,
    pub to: u16,
}

/// A local moment: the day of the week (0 is Monday) and the minute of the day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalMoment {
    pub weekday: u8,
    pub minute: u16,
}

impl LocalMoment {
    pub fn now() -> Self {
        let now = Local::now();
        Self {
            weekday: now.weekday().num_days_from_monday() as u8,
            minute: (now.hour() * 60 + now.minute()) as u16,
        }
    }
}

impl NotificationHours {
    /// Checks and normalizes hours sent by the interface.
    pub fn validated(mut self) -> AppResult<Self> {
        self.days.sort_unstable();
        self.days.dedup();
        if self.days.is_empty()
            || self.days.iter().any(|d| *d > 6)
            || self.from >= MINUTES_PER_DAY
            || self.to >= MINUTES_PER_DAY
        {
            return Err(AppError::InvalidHours);
        }
        Ok(self)
    }

    /// Whether notifications may show at `moment`.
    pub fn allows(&self, moment: LocalMoment) -> bool {
        let on = |day: u8| self.days.contains(&day);
        let yesterday = (moment.weekday + 6) % 7;
        match self.from.cmp(&self.to) {
            std::cmp::Ordering::Equal => on(moment.weekday),
            std::cmp::Ordering::Less => {
                on(moment.weekday) && (self.from..self.to).contains(&moment.minute)
            }
            // A night: the evening of a chosen day and the early hours after it.
            std::cmp::Ordering::Greater => {
                (on(moment.weekday) && moment.minute >= self.from)
                    || (on(yesterday) && moment.minute < self.to)
            }
        }
    }
}

/// Accepted length of the pomodoro's focus time and break, in minutes.
pub const FOCUS_MINUTES: std::ops::RangeInclusive<u32> = 5..=180;
pub const BREAK_MINUTES: std::ops::RangeInclusive<u32> = 1..=60;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum FocusPhase {
    /// Notifications are silenced, except for the allowed services.
    Focus,
    Break,
}

/// The pomodoro in progress, if any. It lasts only for this session.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FocusStatus {
    pub phase: FocusPhase,
    /// When the phase ends, in milliseconds since the Unix epoch.
    pub ends_at: i64,
    /// Length of the phase, in minutes.
    pub minutes: u32,
}

#[derive(Default)]
pub struct Focus(Mutex<Option<FocusStatus>>);

pub const FOCUS_EVENT: &str = "focus-changed";

pub fn now_ms() -> i64 {
    Local::now().timestamp_millis()
}

impl Focus {
    pub fn status(&self) -> Option<FocusStatus> {
        *self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn set(&self, status: Option<FocusStatus>) {
        *self.0.lock().unwrap_or_else(|p| p.into_inner()) = status;
    }

    /// Whether the focus time (not the break) is running.
    pub fn focusing(&self) -> bool {
        self.status().is_some_and(|s| s.phase == FocusPhase::Focus)
    }

    pub fn start(&self, config: &AppConfig, now: i64) -> FocusStatus {
        let status = phase(FocusPhase::Focus, config.focus_minutes, now);
        self.set(Some(status));
        status
    }

    pub fn stop(&self) {
        self.set(None);
    }

    /// Ends the current phase now: focus goes on to the break, the break
    /// ends the pomodoro. Returns the new status.
    pub fn advance(&self, config: &AppConfig, now: i64) -> Option<FocusStatus> {
        let next = match self.status()?.phase {
            FocusPhase::Focus => Some(phase(FocusPhase::Break, config.break_minutes, now)),
            FocusPhase::Break => None,
        };
        self.set(next);
        next
    }

    /// The phase that ended by `now`, if one did, after moving on from it.
    pub fn tick(&self, config: &AppConfig, now: i64) -> Option<(FocusPhase, Option<FocusStatus>)> {
        let current = self.status()?;
        if current.ends_at > now {
            return None;
        }
        Some((current.phase, self.advance(config, now)))
    }
}

fn phase(phase: FocusPhase, minutes: u32, now: i64) -> FocusStatus {
    FocusStatus {
        phase,
        ends_at: now + i64::from(minutes) * 60_000,
        minutes,
    }
}

/// Whether the desktop notifications of a service must not be shown now.
pub fn notifications_silenced(
    config: &AppConfig,
    service_id: &str,
    focusing: bool,
    moment: LocalMoment,
) -> bool {
    let Ok(service) = config.service(service_id) else {
        return true;
    };
    if config.do_not_disturb || service.muted {
        return true;
    }
    if focusing && !service.notify_during_focus {
        return true;
    }
    config
        .workspace(&service.workspace_id)
        .ok()
        .and_then(|w| w.notification_hours.as_ref())
        .is_some_and(|hours| !hours.allows(moment))
}

/// [`notifications_silenced`] for the current config, pomodoro and time.
#[cfg(not(target_os = "macos"))]
pub fn silenced<R: Runtime>(app: &AppHandle<R>, service_id: &str) -> bool {
    let config = app.state::<ConfigStore>().snapshot();
    let focusing = app.state::<Focus>().focusing();
    notifications_silenced(&config, service_id, focusing, LocalMoment::now())
}

/// Tells the interface about a new pomodoro status.
pub fn emit_status<R: Runtime>(app: &AppHandle<R>, status: Option<FocusStatus>) {
    let _ = app.emit_to(EventTarget::webview(MAIN_WEBVIEW), FOCUS_EVENT, status);
}

/// Moves the pomodoro on when its phase ends, with a notification.
pub fn tick<R: Runtime>(app: &AppHandle<R>, now: i64) {
    let config = app.state::<ConfigStore>().snapshot();
    let Some((ended, next)) = app.state::<Focus>().tick(&config, now) else {
        return;
    };
    let texts = i18n::texts(config.language());
    let (title, body) = match ended {
        FocusPhase::Focus => (
            texts.focus_ended,
            texts
                .break_of
                .replace("{n}", &config.break_minutes.to_string()),
        ),
        FocusPhase::Break => (texts.break_ended, texts.start_again.to_string()),
    };
    crate::alerts::show(app, title, &body, None);
    emit_status(app, next);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hours(days: &[u8], from: u16, to: u16) -> NotificationHours {
        NotificationHours {
            days: days.to_vec(),
            from,
            to,
        }
    }

    fn at(weekday: u8, hour: u16, minute: u16) -> LocalMoment {
        LocalMoment {
            weekday,
            minute: hour * 60 + minute,
        }
    }

    #[test]
    fn allows_office_hours_on_weekdays() {
        let office = hours(&[0, 1, 2, 3, 4], 9 * 60, 18 * 60);
        assert!(office.allows(at(0, 9, 0)));
        assert!(office.allows(at(4, 17, 59)));
        assert!(!office.allows(at(4, 18, 0)));
        assert!(!office.allows(at(2, 8, 59)));
        assert!(!office.allows(at(5, 12, 0)));
    }

    #[test]
    fn a_night_ends_the_next_day() {
        // Friday and Saturday nights, 22:00 to 02:00.
        let nights = hours(&[4, 5], 22 * 60, 2 * 60);
        assert!(nights.allows(at(4, 23, 0)));
        assert!(nights.allows(at(5, 1, 59)));
        assert!(nights.allows(at(6, 1, 0)));
        assert!(!nights.allows(at(6, 2, 0)));
        assert!(!nights.allows(at(4, 1, 0)));
        assert!(!nights.allows(at(0, 1, 0)));
    }

    #[test]
    fn equal_times_are_the_whole_day() {
        let weekend = hours(&[5, 6], 0, 0);
        assert!(weekend.allows(at(5, 0, 0)));
        assert!(weekend.allows(at(6, 23, 59)));
        assert!(!weekend.allows(at(0, 12, 0)));
    }

    #[test]
    fn validates_hours() {
        let sorted = hours(&[4, 0, 4], 60, 120).validated().unwrap();
        assert_eq!(sorted.days, vec![0, 4]);
        for bad in [
            hours(&[], 0, 60),
            hours(&[7], 0, 60),
            hours(&[0], 1440, 0),
            hours(&[0], 0, 1440),
        ] {
            assert_eq!(bad.validated().unwrap_err().code(), "invalid_hours");
        }
    }

    #[test]
    fn the_pomodoro_goes_from_focus_to_break_to_the_end() {
        let config = AppConfig::default();
        let focus = Focus::default();
        assert!(!focus.focusing());
        let started = focus.start(&config, 1_000);
        assert_eq!(started.ends_at, 1_000 + 25 * 60_000);
        assert!(focus.focusing());
        assert_eq!(focus.tick(&config, started.ends_at - 1), None);
        let (ended, next) = focus.tick(&config, started.ends_at).unwrap();
        assert_eq!(ended, FocusPhase::Focus);
        let pause = next.unwrap();
        assert_eq!((pause.phase, pause.minutes), (FocusPhase::Break, 5));
        assert!(!focus.focusing());
        let (ended, next) = focus.tick(&config, pause.ends_at + 10).unwrap();
        assert_eq!((ended, next), (FocusPhase::Break, None));
        assert_eq!(focus.status(), None);
    }

    #[test]
    fn silences_by_focus_and_by_hours() {
        let mut config = AppConfig::default();
        let ws = config.workspaces[0].id.clone();
        config.services = vec![
            crate::config::tests::service("a", &ws),
            crate::config::tests::service("b", &ws),
        ];
        config.services[1].notify_during_focus = true;
        let monday_noon = at(0, 12, 0);
        assert!(!notifications_silenced(&config, "a", false, monday_noon));
        assert!(notifications_silenced(&config, "a", true, monday_noon));
        assert!(!notifications_silenced(&config, "b", true, monday_noon));

        config.workspaces[0].notification_hours = Some(hours(&[0, 1, 2, 3, 4], 9 * 60, 18 * 60));
        assert!(!notifications_silenced(&config, "b", false, monday_noon));
        assert!(notifications_silenced(&config, "b", false, at(0, 20, 0)));
        assert!(notifications_silenced(&config, "b", false, at(6, 12, 0)));

        config.do_not_disturb = true;
        assert!(notifications_silenced(&config, "b", false, monday_noon));
        assert!(notifications_silenced(
            &config,
            "missing",
            false,
            monday_noon
        ));
    }
}
