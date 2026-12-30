pub mod activities;
pub mod admin;
pub mod alarm_feedback_rules;
pub mod alarms;
pub mod auth;
pub mod caldav_access;
pub mod calendar;
pub mod calendars;
pub mod dav;
pub mod instance;
pub mod internship_requests;
pub mod intervention_notifications;
pub mod kiosk_display;
pub mod kiosk_ical;
pub mod rosters;
pub mod tiles;

pub use activities::{
    close_activity, close_activity_survey, create_activity, create_activity_category,
    delete_activity, delete_activity_category, delete_activity_participant, get_activity,
    list_activities, list_activity_categories, list_activity_groups, list_my_open_surveys,
    open_activity_survey, reopen_activity, respond_activity_survey, respond_activity_survey_token,
    set_activity_participant, update_activity, update_activity_category,
};
pub use admin::{
    add_entity_user, add_group_user, add_member_internship_prolongation, add_role_permission,
    assign_group_role, assign_internship_evaluation_point, assign_user_entity, audit_log_facets,
    create_evaluation_point, create_evaluation_point_category, create_group, create_internship,
    create_member_internship, create_role, create_vehicle, delete_entity, delete_evaluation_point,
    delete_evaluation_point_category, delete_group, delete_internship, delete_role, delete_user,
    delete_vehicle, export_audit_logs, export_lehrrettungswache_catalog, get_member_internship,
    get_member_internship_evaluation_stats, get_vehicle, import_lehrrettungswache_catalog,
    list_audit_logs, list_entities, list_entity_users, list_evaluation_point_categories,
    list_evaluation_points, list_group_users, list_groups, list_internship_evaluation_points,
    list_internships, list_member_internship_evaluation_feedbacks, list_member_internships,
    list_permissions, list_roles, list_user_audit_logs, list_users, list_vehicles,
    remove_entity_user, remove_group_role, remove_group_user, remove_internship_evaluation_point,
    remove_member_internship_prolongation, remove_role_permission, remove_user_entity,
    set_primary_entity, update_entity, update_evaluation_point, update_evaluation_point_category,
    update_group, update_internship, update_internship_evaluation_point, update_member_internship,
    update_role, update_user, update_vehicle,
};
pub use alarm_feedback_rules::{
    create_alarm_feedback_rule, delete_alarm_feedback_rule, list_alarm_feedback_rules,
    update_alarm_feedback_rule,
};
pub use alarms::{
    get_alarm_detail, get_alarm_location, get_my_alarm_response, intervention_stats,
    intervention_stats_by_unit, list_alarm_responses, list_my_pending_alarm_responses,
    list_recent_interventions, search_alarms, stream_alarm_notifications, submit_my_alarm_response,
};
pub use auth::{
    confirm_email_change, create_user, delete_calendar_feed, delete_home_assistant_token,
    delete_me, delete_my_avatar, export_my_data, get_calendar_feed_status,
    get_home_assistant_roster_status, get_home_assistant_token_status, get_my_avatar,
    get_overview_calendars, issue_calendar_feed, issue_home_assistant_token, login, logout, me,
    my_audit_log, patch_me, patch_my_preferences, post_my_avatar, refresh, register_my_push_token,
    send_my_test_push_notification, unregister_my_push_token, verify, AppState, AuthResponse,
    CalendarFeedIssueResponse, CalendarFeedStatusResponse, HomeAssistantRosterStatusResponse,
    HomeAssistantTokenIssueResponse, HomeAssistantTokenStatusResponse, MessageResponse,
    UserResponse,
};
pub use caldav_access::{
    create_caldav_profile_ticket, download_caldav_profile, get_caldav_account,
    issue_caldav_app_password, revoke_caldav_app_password,
};
pub use calendar::get_shift_calendar_ics;
pub use calendars::{
    create_calendar, create_event, delete_calendar, delete_event, get_calendar_admin, get_event,
    list_all_events, list_calendar_events, list_calendars, list_calendars_admin, refresh_calendar,
    set_calendar_access, update_calendar, update_event,
};
pub use dav::{dav, well_known_caldav};
pub use instance::{get_instance_info, InstanceInfoResponse};
pub use internship_requests::{
    complete_internship_request, create_internship_request, create_manual_training_evaluation,
    get_internship_request, get_my_member_internship_evaluation_stats, list_active_template_points,
    list_internship_requests, list_manual_evaluation_member_internships,
    list_manual_evaluation_template_points, list_my_active_member_internships,
    list_my_member_internship_evaluation_feedbacks, list_my_member_internships,
    list_preceptor_candidates, list_reserved_interventions, list_reserved_shifts,
    list_trainee_interventions, reject_internship_request,
};
pub use intervention_notifications::{
    get_my_intervention_notifications, put_my_intervention_notifications,
};
pub use kiosk_display::{
    create_kiosk_display, delete_kiosk_display, get_kiosk_active_alarm, get_kiosk_display_admin,
    get_kiosk_rosters_data, list_kiosk_displays, rotate_kiosk_display_token, update_kiosk_display,
};
pub use kiosk_ical::{get_kiosk_calendars, list_kiosk_calendars};
pub use rosters::{
    get_my_current_shift, get_unit_roster, list_member_shifts, list_my_shifts, list_units,
    search_roster_members,
};
pub use tiles::{get_kiosk_tile, get_tile};
