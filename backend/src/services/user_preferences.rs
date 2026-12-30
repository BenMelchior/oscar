//! Per-user preferences stored in `users.preferences` JSONB.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{AppError, AppResult};
use crate::services::calendar_window::{CalendarWindowConfig, CalendarWindowMode};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum OverviewDashboardWidgetId {
    CurrentShift,
    Calendar,
    InterventionStats,
    RecentInterventions,
    Rosters,
    ActivitySurveys,
}

/// A native page of the iOS and Android apps that can sit in the bottom bar.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum MobileTabId {
    Overview,
    Shifts,
    Rosters,
    Interventions,
    Calendar,
}

impl MobileTabId {
    /// Übersicht and Dienstpläne can be reordered but never leave the bar.
    pub fn is_required(self) -> bool {
        matches!(self, Self::Overview | Self::Rosters)
    }
}

pub const MOBILE_TAB_BAR_MIN: usize = 2;
pub const MOBILE_TAB_BAR_MAX: usize = 5;

pub fn default_mobile_tab_bar() -> Vec<MobileTabId> {
    vec![
        MobileTabId::Overview,
        MobileTabId::Shifts,
        MobileTabId::Rosters,
        MobileTabId::Interventions,
        MobileTabId::Calendar,
    ]
}

/// Dedupes keeping the first occurrence. `None` unless the result has 2–5 entries and holds
/// every required tab.
pub fn normalize_mobile_tab_bar(input: &[MobileTabId]) -> Option<Vec<MobileTabId>> {
    let mut seen = HashSet::new();
    let out: Vec<MobileTabId> = input
        .iter()
        .copied()
        .filter(|id| seen.insert(*id))
        .collect();
    let has_required = [MobileTabId::Overview, MobileTabId::Rosters]
        .iter()
        .all(|id| out.contains(id));
    let in_range = (MOBILE_TAB_BAR_MIN..=MOBILE_TAB_BAR_MAX).contains(&out.len());
    (has_required && in_range).then_some(out)
}

/// Stored value → bar; anything missing, unparseable or invalid reads as the default.
fn mobile_tab_bar_from_value(value: &Value) -> Vec<MobileTabId> {
    serde_json::from_value::<Vec<MobileTabId>>(value.clone())
        .ok()
        .and_then(|parsed| normalize_mobile_tab_bar(&parsed))
        .unwrap_or_else(default_mobile_tab_bar)
}

/// Lenient on read, so one bad stored bar never knocks the other preferences into the fallback.
fn deserialize_mobile_tab_bar<'de, D>(deserializer: D) -> Result<Vec<MobileTabId>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    Ok(mobile_tab_bar_from_value(&value))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OverviewDashboardWidget {
    pub id: OverviewDashboardWidgetId,
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserOverviewCalendarPreferences {
    #[serde(default)]
    pub overview_calendar_window_mode: CalendarWindowMode,
    #[serde(default = "default_overview_calendar_window_days")]
    pub overview_calendar_window_days: i32,
    #[serde(default = "default_overview_calendar_window_events")]
    pub overview_calendar_window_events: i32,
    #[serde(default = "default_overview_dashboard_widgets")]
    pub overview_dashboard_widgets: Vec<OverviewDashboardWidget>,
    #[serde(default = "default_recent_interventions_hours")]
    pub recent_interventions_hours: i32,
    #[serde(default)]
    pub overview_current_shift_expanded: bool,
    #[serde(default)]
    pub overview_rosters_expanded: bool,
    #[serde(
        default = "default_mobile_tab_bar",
        deserialize_with = "deserialize_mobile_tab_bar"
    )]
    pub mobile_tab_bar: Vec<MobileTabId>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PatchUserPreferencesRequest {
    pub overview_calendar_window_mode: Option<CalendarWindowMode>,
    pub overview_calendar_window_days: Option<i32>,
    pub overview_calendar_window_events: Option<i32>,
    pub overview_dashboard_widgets: Option<Vec<OverviewDashboardWidget>>,
    pub recent_interventions_hours: Option<i32>,
    pub overview_current_shift_expanded: Option<bool>,
    pub overview_rosters_expanded: Option<bool>,
    pub mobile_tab_bar: Option<Vec<MobileTabId>>,
}

fn default_overview_calendar_window_days() -> i32 {
    7
}

fn default_overview_calendar_window_events() -> i32 {
    20
}

fn default_recent_interventions_hours() -> i32 {
    2
}

pub const RECENT_INTERVENTIONS_HOURS_MIN: i32 = 1;
pub const RECENT_INTERVENTIONS_HOURS_MAX: i32 = 48;

pub fn default_overview_dashboard_widgets() -> Vec<OverviewDashboardWidget> {
    vec![
        OverviewDashboardWidget {
            id: OverviewDashboardWidgetId::CurrentShift,
            visible: true,
        },
        OverviewDashboardWidget {
            id: OverviewDashboardWidgetId::Calendar,
            visible: true,
        },
        OverviewDashboardWidget {
            id: OverviewDashboardWidgetId::InterventionStats,
            visible: true,
        },
        OverviewDashboardWidget {
            id: OverviewDashboardWidgetId::RecentInterventions,
            visible: true,
        },
        OverviewDashboardWidget {
            id: OverviewDashboardWidgetId::Rosters,
            visible: true,
        },
        OverviewDashboardWidget {
            id: OverviewDashboardWidgetId::ActivitySurveys,
            visible: true,
        },
    ]
}

const ALL_DASHBOARD_WIDGETS: [OverviewDashboardWidgetId; 6] = [
    OverviewDashboardWidgetId::CurrentShift,
    OverviewDashboardWidgetId::Calendar,
    OverviewDashboardWidgetId::InterventionStats,
    OverviewDashboardWidgetId::RecentInterventions,
    OverviewDashboardWidgetId::Rosters,
    OverviewDashboardWidgetId::ActivitySurveys,
];

impl Default for UserOverviewCalendarPreferences {
    fn default() -> Self {
        Self {
            overview_calendar_window_mode: CalendarWindowMode::default(),
            overview_calendar_window_days: default_overview_calendar_window_days(),
            overview_calendar_window_events: default_overview_calendar_window_events(),
            overview_dashboard_widgets: default_overview_dashboard_widgets(),
            recent_interventions_hours: default_recent_interventions_hours(),
            overview_current_shift_expanded: false,
            overview_rosters_expanded: false,
            mobile_tab_bar: default_mobile_tab_bar(),
        }
    }
}

impl UserOverviewCalendarPreferences {
    pub fn clamp(&mut self) {
        self.overview_calendar_window_days = self.overview_calendar_window_days.clamp(1, 30);
        self.overview_calendar_window_events = self.overview_calendar_window_events.clamp(1, 100);
        self.recent_interventions_hours = self.recent_interventions_hours.clamp(
            RECENT_INTERVENTIONS_HOURS_MIN,
            RECENT_INTERVENTIONS_HOURS_MAX,
        );
        self.overview_dashboard_widgets =
            normalize_dashboard_widgets(&self.overview_dashboard_widgets);
        self.mobile_tab_bar =
            normalize_mobile_tab_bar(&self.mobile_tab_bar).unwrap_or_else(default_mobile_tab_bar);
    }

    pub fn calendar_window_config(&self) -> CalendarWindowConfig {
        CalendarWindowConfig {
            mode: self.overview_calendar_window_mode,
            days: self.overview_calendar_window_days,
            events: self.overview_calendar_window_events,
        }
        .clamped()
    }

    pub fn merge_from_json(&mut self, prefs: &Value) {
        if let Ok(partial) =
            serde_json::from_value::<UserOverviewCalendarPreferences>(prefs.clone())
        {
            self.overview_calendar_window_mode = partial.overview_calendar_window_mode;
            self.overview_calendar_window_days = partial.overview_calendar_window_days;
            self.overview_calendar_window_events = partial.overview_calendar_window_events;
            if !partial.overview_dashboard_widgets.is_empty() {
                self.overview_dashboard_widgets = partial.overview_dashboard_widgets;
            }
            self.recent_interventions_hours = partial.recent_interventions_hours;
            self.overview_current_shift_expanded = partial.overview_current_shift_expanded;
            self.overview_rosters_expanded = partial.overview_rosters_expanded;
            self.mobile_tab_bar = partial.mobile_tab_bar;
        } else if let Some(obj) = prefs.as_object() {
            if let Some(mode) = obj
                .get("overviewCalendarWindowMode")
                .or_else(|| obj.get("overview_calendar_window_mode"))
            {
                if let Ok(m) = serde_json::from_value::<CalendarWindowMode>(mode.clone()) {
                    self.overview_calendar_window_mode = m;
                }
            }
            if let Some(days) = obj
                .get("overviewCalendarWindowDays")
                .or_else(|| obj.get("overview_calendar_window_days"))
            {
                if let Some(d) = days.as_i64() {
                    self.overview_calendar_window_days = d as i32;
                }
            }
            if let Some(events) = obj
                .get("overviewCalendarWindowEvents")
                .or_else(|| obj.get("overview_calendar_window_events"))
            {
                if let Some(e) = events.as_i64() {
                    self.overview_calendar_window_events = e as i32;
                }
            }
            if let Some(widgets) = obj
                .get("overviewDashboardWidgets")
                .or_else(|| obj.get("overview_dashboard_widgets"))
            {
                if let Ok(parsed) =
                    serde_json::from_value::<Vec<OverviewDashboardWidget>>(widgets.clone())
                {
                    self.overview_dashboard_widgets = parsed;
                }
            }
            if let Some(hours) = obj
                .get("recentInterventionsHours")
                .or_else(|| obj.get("recent_interventions_hours"))
            {
                if let Some(h) = hours.as_i64() {
                    self.recent_interventions_hours = h as i32;
                }
            }
            if let Some(expanded) = obj
                .get("overviewCurrentShiftExpanded")
                .or_else(|| obj.get("overview_current_shift_expanded"))
            {
                if let Some(e) = expanded.as_bool() {
                    self.overview_current_shift_expanded = e;
                }
            }
            if let Some(expanded) = obj
                .get("overviewRostersExpanded")
                .or_else(|| obj.get("overview_rosters_expanded"))
            {
                if let Some(e) = expanded.as_bool() {
                    self.overview_rosters_expanded = e;
                }
            }
            if let Some(bar) = obj
                .get("mobileTabBar")
                .or_else(|| obj.get("mobile_tab_bar"))
            {
                self.mobile_tab_bar = mobile_tab_bar_from_value(bar);
            }
        }
        self.clamp();
    }
}

pub fn normalize_dashboard_widgets(
    input: &[OverviewDashboardWidget],
) -> Vec<OverviewDashboardWidget> {
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(ALL_DASHBOARD_WIDGETS.len());

    for widget in input {
        if ALL_DASHBOARD_WIDGETS.contains(&widget.id) && seen.insert(widget.id) {
            out.push(widget.clone());
        }
    }

    for id in ALL_DASHBOARD_WIDGETS {
        if !seen.contains(&id) {
            out.push(OverviewDashboardWidget { id, visible: true });
        }
    }

    out
}

pub async fn get_user_preferences(
    pool: &PgPool,
    user_id: Uuid,
) -> AppResult<UserOverviewCalendarPreferences> {
    let raw: Value = sqlx::query_scalar("SELECT preferences FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(pool)
        .await?;

    let mut prefs = UserOverviewCalendarPreferences::default();
    prefs.merge_from_json(&raw);
    Ok(prefs)
}

pub async fn patch_user_preferences(
    pool: &PgPool,
    user_id: Uuid,
    patch: &PatchUserPreferencesRequest,
) -> AppResult<UserOverviewCalendarPreferences> {
    let mut prefs = get_user_preferences(pool, user_id).await?;

    if let Some(mode) = patch.overview_calendar_window_mode {
        prefs.overview_calendar_window_mode = mode;
    }
    if let Some(days) = patch.overview_calendar_window_days {
        prefs.overview_calendar_window_days = days;
    }
    if let Some(events) = patch.overview_calendar_window_events {
        prefs.overview_calendar_window_events = events;
    }
    if let Some(widgets) = &patch.overview_dashboard_widgets {
        prefs.overview_dashboard_widgets = widgets.clone();
    }
    if let Some(hours) = patch.recent_interventions_hours {
        prefs.recent_interventions_hours = hours;
    }
    if let Some(expanded) = patch.overview_current_shift_expanded {
        prefs.overview_current_shift_expanded = expanded;
    }
    if let Some(expanded) = patch.overview_rosters_expanded {
        prefs.overview_rosters_expanded = expanded;
    }
    if let Some(bar) = &patch.mobile_tab_bar {
        prefs.mobile_tab_bar = normalize_mobile_tab_bar(bar).ok_or_else(|| {
            AppError::Validation(
                "Die Navigationsleiste muss Übersicht und Dienstpläne enthalten und höchstens 5 Seiten haben."
                    .to_string(),
            )
        })?;
    }
    prefs.clamp();

    let patch_json = json!({
        "overviewCalendarWindowMode": prefs.overview_calendar_window_mode,
        "overviewCalendarWindowDays": prefs.overview_calendar_window_days,
        "overviewCalendarWindowEvents": prefs.overview_calendar_window_events,
        "overviewDashboardWidgets": prefs.overview_dashboard_widgets,
        "recentInterventionsHours": prefs.recent_interventions_hours,
        "overviewCurrentShiftExpanded": prefs.overview_current_shift_expanded,
        "overviewRostersExpanded": prefs.overview_rosters_expanded,
        "mobileTabBar": prefs.mobile_tab_bar,
    });

    sqlx::query(
        r#"UPDATE users
           SET preferences = COALESCE(preferences, '{}'::jsonb) || $2::jsonb,
               updated_at = NOW()
           WHERE id = $1"#,
    )
    .bind(user_id)
    .bind(patch_json)
    .execute(pool)
    .await?;

    Ok(prefs)
}

pub async fn update_user_overview_calendar_preferences(
    pool: &PgPool,
    user_id: Uuid,
    update: &UserOverviewCalendarPreferences,
) -> AppResult<UserOverviewCalendarPreferences> {
    patch_user_preferences(
        pool,
        user_id,
        &PatchUserPreferencesRequest {
            overview_calendar_window_mode: Some(update.overview_calendar_window_mode),
            overview_calendar_window_days: Some(update.overview_calendar_window_days),
            overview_calendar_window_events: Some(update.overview_calendar_window_events),
            overview_dashboard_widgets: None,
            recent_interventions_hours: None,
            overview_current_shift_expanded: None,
            overview_rosters_expanded: None,
            mobile_tab_bar: None,
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_dashboard_widgets_preserves_order_and_fills_missing() {
        let input = vec![
            OverviewDashboardWidget {
                id: OverviewDashboardWidgetId::Rosters,
                visible: false,
            },
            OverviewDashboardWidget {
                id: OverviewDashboardWidgetId::CurrentShift,
                visible: true,
            },
        ];
        let out = normalize_dashboard_widgets(&input);
        assert_eq!(out.len(), 6);
        assert_eq!(out[0].id, OverviewDashboardWidgetId::Rosters);
        assert_eq!(out[1].id, OverviewDashboardWidgetId::CurrentShift);
        assert_eq!(out[2].id, OverviewDashboardWidgetId::Calendar);
        assert_eq!(out[3].id, OverviewDashboardWidgetId::InterventionStats);
        assert_eq!(out[4].id, OverviewDashboardWidgetId::RecentInterventions);
        assert!(out[4].visible);
        assert_eq!(out[5].id, OverviewDashboardWidgetId::ActivitySurveys);
        assert!(out[5].visible);
    }

    #[test]
    fn merge_from_json_reads_recent_interventions_hours() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "overviewCalendarWindowMode": "days",
            "overviewCalendarWindowDays": 7,
            "overviewCalendarWindowEvents": 20,
            "recentInterventionsHours": 12,
        }));
        assert_eq!(prefs.recent_interventions_hours, 12);
    }

    #[test]
    fn merge_from_json_reads_overview_current_shift_expanded() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "overviewCalendarWindowMode": "days",
            "overviewCurrentShiftExpanded": true,
        }));
        assert!(prefs.overview_current_shift_expanded);
    }

    #[test]
    fn merge_from_json_defaults_overview_current_shift_expanded_to_false() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "recentInterventionsHours": 12,
        }));
        assert!(!prefs.overview_current_shift_expanded);
    }

    #[test]
    fn merge_from_json_fallback_reads_overview_current_shift_expanded() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "overviewCalendarWindowDays": "not a number",
            "overviewCurrentShiftExpanded": true,
        }));
        assert!(prefs.overview_current_shift_expanded);
        assert_eq!(prefs.overview_calendar_window_days, 7);
    }

    #[test]
    fn merge_from_json_reads_overview_rosters_expanded() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "overviewCalendarWindowMode": "days",
            "overviewRostersExpanded": true,
        }));
        assert!(prefs.overview_rosters_expanded);
    }

    #[test]
    fn merge_from_json_defaults_overview_rosters_expanded_to_false() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "recentInterventionsHours": 12,
        }));
        assert!(!prefs.overview_rosters_expanded);
    }

    #[test]
    fn merge_from_json_fallback_reads_overview_rosters_expanded() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "overviewCalendarWindowDays": "not a number",
            "overview_rosters_expanded": true,
        }));
        assert!(prefs.overview_rosters_expanded);
        assert_eq!(prefs.overview_calendar_window_days, 7);
    }

    use MobileTabId::{Calendar, Interventions, Overview, Rosters, Shifts};

    #[test]
    fn default_mobile_tab_bar_has_all_five_tabs() {
        assert_eq!(
            default_mobile_tab_bar(),
            vec![Overview, Shifts, Rosters, Interventions, Calendar]
        );
    }

    #[test]
    fn normalize_mobile_tab_bar_dedupes_keeping_first_occurrence() {
        assert_eq!(
            normalize_mobile_tab_bar(&[Calendar, Overview, Calendar, Rosters, Overview]),
            Some(vec![Calendar, Overview, Rosters])
        );
    }

    #[test]
    fn normalize_mobile_tab_bar_accepts_only_the_required_tabs() {
        assert_eq!(
            normalize_mobile_tab_bar(&[Rosters, Overview]),
            Some(vec![Rosters, Overview])
        );
    }

    #[test]
    fn normalize_mobile_tab_bar_rejects_a_missing_required_tab() {
        assert_eq!(normalize_mobile_tab_bar(&[Overview, Calendar]), None);
        assert_eq!(normalize_mobile_tab_bar(&[Rosters, Shifts, Calendar]), None);
        assert_eq!(normalize_mobile_tab_bar(&[]), None);
    }

    #[test]
    fn normalize_mobile_tab_bar_caps_six_entries_at_five_after_dedup() {
        // Only five ids exist, so more than five entries always carry a duplicate.
        let six = [Overview, Shifts, Rosters, Interventions, Calendar, Overview];
        assert_eq!(
            normalize_mobile_tab_bar(&six),
            Some(default_mobile_tab_bar())
        );
    }

    #[test]
    fn merge_from_json_reads_mobile_tab_bar() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({ "mobileTabBar": ["rosters", "calendar", "overview"] }));
        assert_eq!(prefs.mobile_tab_bar, vec![Rosters, Calendar, Overview]);
    }

    #[test]
    fn merge_from_json_falls_back_on_garbage_mobile_tab_bar() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "mobileTabBar": ["overview", "foo"],
            "recentInterventionsHours": 12,
        }));
        assert_eq!(prefs.mobile_tab_bar, default_mobile_tab_bar());
        // The bad bar doesn't cost the other preferences.
        assert_eq!(prefs.recent_interventions_hours, 12);

        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({ "mobileTabBar": "not a list" }));
        assert_eq!(prefs.mobile_tab_bar, default_mobile_tab_bar());
    }

    #[test]
    fn merge_from_json_falls_back_when_a_required_tab_is_missing() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({ "mobileTabBar": ["overview", "calendar"] }));
        assert_eq!(prefs.mobile_tab_bar, default_mobile_tab_bar());
    }

    #[test]
    fn merge_from_json_fallback_reads_mobile_tab_bar() {
        let mut prefs = UserOverviewCalendarPreferences::default();
        prefs.merge_from_json(&json!({
            "overviewCalendarWindowDays": "not a number",
            "mobile_tab_bar": ["overview", "rosters"],
        }));
        assert_eq!(prefs.mobile_tab_bar, vec![Overview, Rosters]);
    }

    #[test]
    fn patch_rejects_unknown_mobile_tab_id() {
        let parsed = serde_json::from_value::<PatchUserPreferencesRequest>(
            json!({ "mobileTabBar": ["foo", "bar"] }),
        );
        assert!(parsed.is_err());
    }
}
