//! Shared calendar visibility window (days vs next N events).

use chrono::{DateTime, Duration, TimeZone, Utc};
use chrono_tz::Europe::Luxembourg;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum CalendarWindowMode {
    #[default]
    Days,
    Events,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarWindowConfig {
    pub mode: CalendarWindowMode,
    pub days: i32,
    pub events: i32,
}

impl CalendarWindowConfig {
    pub fn overview_default() -> Self {
        Self {
            mode: CalendarWindowMode::Days,
            days: 7,
            events: 20,
        }
    }

    pub fn kiosk_default() -> Self {
        Self {
            mode: CalendarWindowMode::Days,
            days: 14,
            events: 20,
        }
    }

    pub fn clamp(&mut self) {
        self.days = self.days.clamp(1, 30);
        self.events = self.events.clamp(1, 100);
    }

    pub fn clamped(mut self) -> Self {
        self.clamp();
        self
    }
}

fn start_of_today_luxembourg() -> DateTime<Utc> {
    let now_local = Utc::now().with_timezone(&Luxembourg);
    Luxembourg
        .from_local_datetime(
            &now_local
                .date_naive()
                .and_hms_opt(0, 0, 0)
                .expect("midnight"),
        )
        .unwrap()
        .with_timezone(&Utc)
}

/// Drop events whose end time has passed, sort by start, then apply window across all feeds merged.
pub fn apply_calendar_window_to_tagged<E>(
    tagged: Vec<(Uuid, E)>,
    config: CalendarWindowConfig,
    end_at: impl Fn(&E) -> DateTime<Utc>,
    start_at: impl Fn(&E) -> DateTime<Utc>,
) -> Vec<(Uuid, E)> {
    let config = config.clamped();
    let now = Utc::now();
    let start_of_today = start_of_today_luxembourg();

    let mut filtered: Vec<(Uuid, E)> = tagged
        .into_iter()
        .filter(|(_, e)| end_at(e) > now)
        .collect();
    filtered.sort_by_key(|(_, e)| start_at(e));

    match config.mode {
        CalendarWindowMode::Days => {
            let end = start_of_today + Duration::days(config.days as i64);
            filtered
                .into_iter()
                .filter(|(_, e)| start_at(e) < end)
                .collect()
        }
        CalendarWindowMode::Events => {
            let n = config.events as usize;
            filtered.into_iter().take(n).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    struct TestEvent {
        start_at: DateTime<Utc>,
        end_at: DateTime<Utc>,
    }

    #[test]
    fn events_mode_limits_across_feeds() {
        let feed_a = Uuid::new_v4();
        let feed_b = Uuid::new_v4();
        let tomorrow = Utc::now() + Duration::days(1);
        let make = |_feed: Uuid| TestEvent {
            start_at: tomorrow,
            end_at: tomorrow + Duration::hours(1),
        };
        let tagged = vec![
            (feed_a, make(feed_a)),
            (feed_a, make(feed_a)),
            (feed_b, make(feed_b)),
            (feed_b, make(feed_b)),
            (feed_a, make(feed_a)),
        ];
        let config = CalendarWindowConfig {
            mode: CalendarWindowMode::Events,
            days: 7,
            events: 3,
        };
        let out = apply_calendar_window_to_tagged(tagged, config, |e| e.end_at, |e| e.start_at);
        assert_eq!(out.len(), 3);
    }
}
