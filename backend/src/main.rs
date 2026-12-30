use clap::Parser;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::time::MissedTickBehavior;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use oscar_backend::models::CreateAuditLog;
use oscar_backend::{
    cli::{Cli, Commands},
    config::Config,
    db,
    handlers::AppState,
    routes::create_router,
    services::{
        activities, alarm::AlarmIngestResult, alarm_responses::BackupRequest, mail::imap_idle,
        AlarmResponseService, AlarmService, AuthService, InternshipRequestService, MailService,
        NotificationMessage, NotificationRecipient, NotificationService, PushNotificationService,
        RosterProcessor, RosterService,
    },
};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    oscar_backend::middleware::client_ip::init_trusted_proxies(
        std::env::var("TRUSTED_PROXIES").ok().as_deref(),
    )
    .map_err(anyhow::Error::msg)?;
    // Initialize tracing
    tracing_subscriber::registry()
        .with(
            // Without RUST_LOG, production stays at info and logs no request lines:
            // tower_http=debug prints every URI with its query string, which for the
            // calendar feed (`?token=`) and CalDAV profile tickets is a credential.
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                let production = std::env::var("ENVIRONMENT")
                    .is_ok_and(|v| v.eq_ignore_ascii_case("production"));
                if production {
                    "oscar_backend=info,tower_http=warn".into()
                } else {
                    "oscar_backend=debug,tower_http=debug".into()
                }
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    // Parse CLI arguments
    let cli = Cli::parse();

    // Load configuration
    let config = Config::from_env()?;

    // Create database pool
    let pool = db::create_pool(&config.database_url).await?;

    // Handle CLI commands
    match cli.command {
        Some(Commands::CreateAdmin {
            firstname,
            name,
            email,
            handle,
        }) => {
            oscar_backend::cli::run_create_admin(&pool, &config, firstname, name, email, handle)
                .await?;
            return Ok(());
        }
        Some(Commands::ProcessRosterFiles { pending, failures }) => {
            oscar_backend::cli::run_process_roster_files(&pool, &config, pending, failures).await?;
            return Ok(());
        }
        Some(Commands::ProcessRoster { ignore_date }) => {
            oscar_backend::cli::run_process_roster(&pool, &config, ignore_date).await?;
            return Ok(());
        }
        Some(Commands::ProcessAlarm) => {
            oscar_backend::cli::run_process_alarm(&pool, &config).await?;
            return Ok(());
        }
        Some(Commands::Serve) | None => {
            // Continue to start server
        }
    }

    // Create services (single instance shared across app)
    let auth_service = Arc::new(AuthService::new(pool.clone(), config.clone()));
    let mail_service = MailService::new(
        &config.smtp,
        &config.frontend_url,
        config.is_production,
        config.smtp_allow_insecure,
    )?;
    let notification_service = NotificationService::new(config.notifications.stream_buffer);
    // Generated once by migration 020; identifies this backend to phones signed in to several.
    let instance_id: uuid::Uuid = sqlx::query_scalar("SELECT id FROM instance")
        .fetch_one(&pool)
        .await?;
    let push_notification_service = PushNotificationService::new(
        pool.clone(),
        auth_service.clone(),
        &config.notifications,
        instance_id,
        config.instance_name.clone(),
    )?;
    // Expo-era tokens cannot be delivered through APNs/FCM; drop them once.
    // Not fatal: the server is useful without push.
    match push_notification_service.prune_legacy_tokens().await {
        Ok(0) => {}
        Ok(count) => tracing::info!(count, "Pruned legacy Expo push tokens"),
        Err(error) => tracing::error!("Failed to prune legacy Expo push tokens: {error}"),
    }

    let geocoding_service =
        oscar_backend::services::GeocodingService::new(config.geocoding.clone());
    let caldav_client = oscar_backend::services::CalDavClient::new(&config.caldav);

    let kiosk_ical_service = oscar_backend::services::KioskIcalService::new(pool.clone());
    let activity_service = oscar_backend::services::ActivityService::new(
        pool.clone(),
        config.activities.survey_close_hours_before_start,
    );
    let alarm_response_service = oscar_backend::services::AlarmResponseService::new(
        pool.clone(),
        config.alarms.response_window_minutes,
    );

    // Alarm ingest queue, fed by IMAP IDLE.
    let (alarm_tx, mut alarm_rx) = tokio::sync::mpsc::channel::<imap_idle::AlarmIngestRequest>(64);

    // Create app state
    let app_state = Arc::new(AppState {
        instance_id,
        auth_service: auth_service.clone(),
        mail_service,
        user_data_service: oscar_backend::services::UserDataService::new(pool.clone()),
        alarm_service: AlarmService::new(pool.clone())
            .with_detail_retention_hours(config.alarm_mail.detail_retention_hours),
        geocoding_service: geocoding_service.clone(),
        roster_service: RosterService::new(pool.clone()),
        internship_request_service: InternshipRequestService::new(pool.clone()),
        notification_service: notification_service.clone(),
        push_notification_service: push_notification_service.clone(),
        kiosk_display_service: oscar_backend::services::KioskDisplayService::new(pool.clone()),
        kiosk_ical_service: kiosk_ical_service.clone(),
        intervention_notification_service:
            oscar_backend::services::InterventionNotificationService::new(pool.clone()),
        calendar_service: oscar_backend::services::CalendarService::new(
            pool.clone(),
            caldav_client,
            kiosk_ical_service.clone(),
        ),
        caldav_access_service: oscar_backend::services::CalDavAccessService::new(
            pool.clone(),
            auth_service.clone(),
            &config.caldav,
        ),
        activity_service: activity_service.clone(),
        alarm_response_service: alarm_response_service.clone(),
        alarm_feedback_rule_service: oscar_backend::services::AlarmFeedbackRuleService::new(
            pool.clone(),
        ),
        vehicle_service: oscar_backend::services::VehicleService::new(pool.clone()),
    });
    app_state
        .caldav_access_service
        .log_profile_signing_status()
        .await;
    let app_state_for_activities = app_state.clone();

    // Create router
    let app = create_router(
        app_state,
        auth_service.clone(),
        config.cors_allow_all,
        config.is_production,
        &config.frontend_url,
    );

    // Channel for roster files saved by IMAP -> processed async (IMAP stays responsive)
    let (roster_tx, mut roster_rx) = tokio::sync::mpsc::channel::<std::path::PathBuf>(64);
    let roster_processor = RosterProcessor::new(pool.clone(), config.roster_export.clone());
    let alarm_service = AlarmService::new(pool.clone())
        .with_detail_retention_hours(config.alarm_mail.detail_retention_hours);
    let alarm_cleanup_service = AlarmService::new(pool.clone());
    let notification_service_for_alarm = notification_service.clone();
    let push_notification_service_for_alarm = push_notification_service.clone();
    let intervention_notification_service_for_alarm =
        oscar_backend::services::InterventionNotificationService::new(pool.clone());
    let alarm_response_service_for_alarm = alarm_response_service.clone();
    let auth_service_for_alarm = auth_service.clone();

    // Process any pending files from previous runs on startup
    match roster_processor.process_folder("pending").await {
        Ok((success, failed)) => {
            if success > 0 || failed > 0 {
                tracing::info!(
                    "Startup: processed {} pending roster file(s), {} failed",
                    success,
                    failed
                );
            }
        }
        Err(e) => tracing::warn!("Startup: failed to process pending roster folder: {}", e),
    }

    tokio::spawn(async move {
        while let Some(path) = roster_rx.recv().await {
            match roster_processor.process_file(&path).await {
                Ok(_) => {
                    if let Err(e) = RosterProcessor::move_after_processing(
                        roster_processor.config(),
                        &path,
                        true,
                    ) {
                        tracing::error!("Failed to delete processed roster file: {}", e);
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to process roster {:?}: {}", path, e);
                    if let Err(move_e) = RosterProcessor::move_after_processing(
                        roster_processor.config(),
                        &path,
                        false,
                    ) {
                        tracing::error!("Failed to move to failures: {}", move_e);
                    }
                }
            }
        }
    });

    tokio::spawn(async move {
        while let Some(request) = alarm_rx.recv().await {
            let ingested = alarm_service.ingest_payload(request.payload.clone()).await;
            // Ack before the notification fan-out: the IMAP reader only needs to know the alarm
            // is stored to archive its mail.
            request.acknowledge(ingested.is_ok());
            match ingested {
                Ok(result) => {
                    // Updates from follow-up mails send no intervention fan-out to the crew. The
                    // backup rules are evaluated again for every called vehicle (a follow-up may
                    // add one), though, and a match starts a new response round, notified exactly
                    // like one on a new alarm (push + web toast).
                    if result.updated {
                        if let Err(e) = auth_service_for_alarm
                            .create_audit_log(
                                CreateAuditLog::new("alarm_updated")
                                    .with_resource("alarm", result.alarm_id)
                                    .with_details(serde_json::json!({
                                        "incidentNumber": result.incident_number,
                                        "keyword": result.keyword,
                                    })),
                            )
                            .await
                        {
                            tracing::error!(
                                alarm_id = %result.alarm_id,
                                "Failed to audit alarm_updated: {}",
                                e
                            );
                        }
                        let Some(backup_user_ids) = request_backup(
                            &alarm_response_service_for_alarm,
                            &push_notification_service_for_alarm,
                            &auth_service_for_alarm,
                            &result,
                            true,
                        )
                        .await
                        else {
                            continue;
                        };
                        if !backup_user_ids.is_empty() {
                            notification_service_for_alarm.notify(
                                NotificationMessage::InterventionCreated {
                                    alarm_id: result.alarm_id,
                                    incident_number: result.incident_number.clone(),
                                    keyword: result.keyword.clone(),
                                    resource_called: result.resource_called.clone(),
                                    roster_id: result.roster_id,
                                    alarm_datetime: result.alarm_datetime,
                                    recipients: backup_user_ids
                                        .into_iter()
                                        .map(|user_id| NotificationRecipient { user_id })
                                        .collect(),
                                },
                            );
                        }
                        // Open response views reset to the new round's counts.
                        broadcast_response_counts(
                            &alarm_response_service_for_alarm,
                            &notification_service_for_alarm,
                            &result,
                        )
                        .await;
                        continue;
                    }
                    if !result.inserted {
                        continue;
                    }

                    let on_duty_ids = match result.roster_id {
                        Some(roster_id) => {
                            match alarm_service
                                .list_on_duty_member_ids_for_roster(roster_id)
                                .await
                            {
                                Ok(ids) => ids,
                                Err(e) => {
                                    tracing::error!(
                                        alarm_id = %result.alarm_id,
                                        "Failed to resolve on-duty recipients: {}",
                                        e
                                    );
                                    continue;
                                }
                            }
                        }
                        None => {
                            tracing::warn!(
                                alarm_id = %result.alarm_id,
                                incident_number = %result.incident_number,
                                "Skipping live notification: no roster_id resolved for alarm"
                            );
                            Vec::new()
                        }
                    };

                    // Backup groups: shift status or keyword rule of every called vehicle, or
                    // without a shift a manual vehicle named like the called resource. Every
                    // failure only logs; the normal fan-out below continues regardless.
                    let backup_round = match request_backup(
                        &alarm_response_service_for_alarm,
                        &push_notification_service_for_alarm,
                        &auth_service_for_alarm,
                        &result,
                        false,
                    )
                    .await
                    {
                        Some(ids) => Some(ids),
                        None if result.roster_id.is_none() => {
                            request_manual_vehicle_backup(
                                &alarm_response_service_for_alarm,
                                &push_notification_service_for_alarm,
                                &auth_service_for_alarm,
                                &result,
                            )
                            .await
                        }
                        None => None,
                    };
                    let backup_user_ids = match backup_round {
                        Some(ids) => {
                            // Open clients pick up the new round (overlay, dashboard box)
                            // without a reload, exactly as on a follow-up round.
                            broadcast_response_counts(
                                &alarm_response_service_for_alarm,
                                &notification_service_for_alarm,
                                &result,
                            )
                            .await;
                            ids
                        }
                        None => Vec::new(),
                    };

                    let subscriber_recipients = match result.roster_id {
                        Some(roster_id) => intervention_notification_service_for_alarm
                            .resolve_recipients_for_roster_shift(roster_id)
                            .await
                            .unwrap_or_else(|e| {
                                tracing::error!(
                                    alarm_id = %result.alarm_id,
                                    "Failed to resolve intervention notification subscribers: {}",
                                    e
                                );
                                oscar_backend::services::intervention_notifications::InterventionNotificationRecipients {
                                    push_user_ids: Vec::new(),
                                    frontend_user_ids: Vec::new(),
                                }
                            }),
                        None => {
                            oscar_backend::services::intervention_notifications::InterventionNotificationRecipients {
                                push_user_ids: Vec::new(),
                                frontend_user_ids: Vec::new(),
                            }
                        }
                    };

                    let mut push_recipient_ids = on_duty_ids.clone();
                    push_recipient_ids.extend(subscriber_recipients.push_user_ids);
                    push_recipient_ids.sort_unstable();
                    push_recipient_ids.dedup();
                    // Backup members get the round push instead.
                    let push_recipient_ids =
                        without_round_recipients(push_recipient_ids, &backup_user_ids);

                    let mut frontend_recipient_ids = on_duty_ids;
                    frontend_recipient_ids.extend(subscriber_recipients.frontend_user_ids);
                    // Backup members get the existing interventionCreated toast on the web.
                    frontend_recipient_ids.extend(backup_user_ids);
                    frontend_recipient_ids.sort_unstable();
                    frontend_recipient_ids.dedup();

                    if push_recipient_ids.is_empty() && frontend_recipient_ids.is_empty() {
                        tracing::warn!(
                            alarm_id = %result.alarm_id,
                            incident_number = %result.incident_number,
                            roster_id = ?result.roster_id,
                            "Skipping live notification: no recipients found"
                        );
                    }

                    let frontend_recipients: Vec<NotificationRecipient> = frontend_recipient_ids
                        .iter()
                        .copied()
                        .map(|user_id| NotificationRecipient { user_id })
                        .collect();

                    let incident_number = result.incident_number.clone();
                    notification_service_for_alarm.notify(
                        NotificationMessage::InterventionCreated {
                            alarm_id: result.alarm_id,
                            incident_number: incident_number.clone(),
                            keyword: result.keyword.clone(),
                            resource_called: result.resource_called.clone(),
                            roster_id: result.roster_id,
                            alarm_datetime: result.alarm_datetime,
                            recipients: frontend_recipients,
                        },
                    );

                    // Provider round-trips (up to 10 s each) must not hold up the next
                    // alarm in this loop.
                    {
                        let push = push_notification_service_for_alarm.clone();
                        let incident_number = result.incident_number.clone();
                        let keyword = result.keyword.clone();
                        let resource_called = result.resource_called.clone();
                        let alarm_id = result.alarm_id;
                        let recipients = push_recipient_ids.clone();
                        tokio::spawn(async move {
                            push.send_intervention_created(
                                &incident_number,
                                keyword.as_deref(),
                                resource_called.as_deref(),
                                alarm_id,
                                &recipients,
                            )
                            .await;
                        });
                    }
                }
                Err(e) => tracing::error!("Failed to ingest alarm mail payload: {}", e),
            }
        }
    });

    // Scrub alarm details once they expire (ALARM_DETAIL_RETENTION_HOURS after the last mail
    // about the alarm). The tick is short because it adds to that retention.
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(5 * 60));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            match alarm_cleanup_service.scrub_expired_details().await {
                Ok(0) => {}
                Ok(count) => {
                    tracing::info!("Alarm cleanup: scrubbed the details of {count} alarm(s)")
                }
                Err(e) => tracing::error!("Alarm cleanup failed: {}", e),
            }
        }
    });

    // Daily retention pass over technical data (expired tokens, stale devices, audit log).
    let retention_service =
        oscar_backend::services::RetentionService::new(pool.clone(), config.retention.clone());
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            match retention_service.run_once().await {
                Ok(report) if report.total() > 0 => {
                    tracing::info!("Retention pass: {:?}", report)
                }
                Ok(_) => {}
                Err(e) => tracing::error!("Retention pass failed: {}", e),
            }
        }
    });

    // Daily cleanup of roster export files (names and handles): failed ones are kept for
    // debugging as long as failed mails are, and the archive/ of earlier versions is emptied —
    // processed files are deleted right away now.
    let roster_archive_config = config.roster_export.clone();
    let roster_failure_retention =
        Duration::from_secs(config.imap.failed_retention_days * 24 * 60 * 60);
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(24 * 60 * 60));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            let cfg = roster_archive_config.clone();
            match tokio::task::spawn_blocking(move || {
                let failures = RosterProcessor::cleanup_files_older_than(
                    &cfg,
                    "failures",
                    roster_failure_retention,
                )?;
                let archived =
                    RosterProcessor::cleanup_files_older_than(&cfg, "archive", Duration::ZERO)?;
                Ok::<_, oscar_backend::error::AppError>(failures + archived)
            })
            .await
            {
                Ok(Ok(n)) if n > 0 => {
                    tracing::info!("Roster file cleanup: removed {} file(s)", n);
                }
                Ok(Ok(_)) => {}
                Ok(Err(e)) => tracing::error!("Roster file cleanup failed: {}", e),
                Err(e) => tracing::error!("Roster file cleanup task failed: {}", e),
            }
        }
    });

    // Channel for audit logs from IMAP (system actions, user_id = None)
    let (audit_tx, mut audit_rx) = tokio::sync::mpsc::channel::<CreateAuditLog>(128);
    let auth_service_for_audit = auth_service.clone();
    tokio::spawn(async move {
        while let Some(audit) = audit_rx.recv().await {
            if let Err(e) = auth_service_for_audit.create_audit_log(audit).await {
                tracing::error!("Failed to write audit log: {}", e);
            }
        }
    });

    // Poll external iCal calendars (display-linked ones by their display interval, the rest
    // every few minutes for the calendar page).
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(30));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            let stale = match kiosk_ical_service.list_stale_feeds().await {
                Ok(ids) => ids,
                Err(e) => {
                    tracing::warn!("kiosk iCal: list stale feeds: {}", e);
                    continue;
                }
            };
            for feed_id in stale {
                if let Err(e) = kiosk_ical_service.fetch_and_cache_feed(feed_id).await {
                    tracing::warn!(feed_id = %feed_id, "kiosk iCal fetch failed: {}", e);
                }
            }
        }
    });

    // Activity surveys: open the ones scheduled for now (mail + push) and close the ones whose
    // close time has passed. Both are audited as system actions (no user).
    tokio::spawn(async move {
        let state = app_state_for_activities;
        let mut ticker = tokio::time::interval(Duration::from_secs(60));
        ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            ticker.tick().await;
            let now = chrono::Utc::now();

            match activity_service.list_due_scheduled_opens(now).await {
                Ok(due) => {
                    for item in due {
                        let hours = activity_service.survey_close_hours();
                        if !activities::can_open_survey(now, item.start_at, hours) {
                            tracing::warn!(
                                activity_id = %item.id,
                                "Scheduled survey open skipped: close time already passed"
                            );
                            match activity_service.clear_scheduled_open(item.id, now).await {
                                Ok(true) => {}
                                // Rescheduled or opened by hand since the due list was read.
                                Ok(false) => continue,
                                Err(e) => {
                                    tracing::error!(activity_id = %item.id, "Failed to clear scheduled survey open: {}", e);
                                    continue;
                                }
                            }
                            if let Err(e) = state
                                .auth_service
                                .create_audit_log(
                                    CreateAuditLog::new("activity_survey_open_skipped")
                                        .with_resource("activity", item.id)
                                        .with_details(serde_json::json!({
                                            "reason": "close_time_passed",
                                            "startAt": item.start_at,
                                        })),
                                )
                                .await
                            {
                                tracing::error!("Failed to write audit log: {}", e);
                            }
                            continue;
                        }
                        match activity_service
                            .open_survey(item.id, activities::Viewer::system())
                            .await
                        {
                            Ok((detail, invites)) => {
                                let invited = invites.len();
                                tracing::info!(
                                    activity_id = %item.id,
                                    invited,
                                    "Scheduled survey opened"
                                );
                                oscar_backend::handlers::activities::deliver_survey_invites(
                                    state.clone(),
                                    &detail,
                                    invites,
                                );
                                if let Err(e) = state
                                    .auth_service
                                    .create_audit_log(
                                        CreateAuditLog::new("activity_survey_opened")
                                            .with_resource("activity", item.id)
                                            .with_details(serde_json::json!({
                                                "trigger": "scheduled",
                                                "invited": invited,
                                                "surveyClosesAt": detail.item.survey_closes_at,
                                            })),
                                    )
                                    .await
                                {
                                    tracing::error!("Failed to write audit log: {}", e);
                                }
                            }
                            Err(e) => tracing::error!(
                                activity_id = %item.id,
                                "Scheduled survey open failed: {}",
                                e
                            ),
                        }
                    }
                }
                Err(e) => tracing::error!("Activity scheduler: list due survey opens: {}", e),
            }

            match activity_service.close_due_surveys(now).await {
                Ok(closed) => {
                    for id in closed {
                        tracing::info!(activity_id = %id, "Survey closed automatically");
                        if let Err(e) = state
                            .auth_service
                            .create_audit_log(
                                CreateAuditLog::new("activity_survey_closed")
                                    .with_resource("activity", id)
                                    .with_details(serde_json::json!({ "trigger": "scheduled" })),
                            )
                            .await
                        {
                            tracing::error!("Failed to write audit log: {}", e);
                        }
                    }
                }
                Err(e) => tracing::error!("Activity scheduler: close due surveys: {}", e),
            }
        }
    });

    // Spawn IMAP IDLE listener in background (stays responsive for emergency emails)
    if config.is_production && !config.mail_auth.require_auth_results {
        tracing::warn!(
            "MAIL_REQUIRE_AUTH_RESULTS is disabled in production: inbound alarm/roster emails \
             are only checked against the forgeable From header, so anyone who knows the \
             mailbox address can raise an alarm. Enable it (and set MAIL_AUTHSERV_ID)."
        );
    }
    let imap_config = config.imap.clone();
    let roster_export_config = config.roster_export.clone();
    let alarm_mail_config = config.alarm_mail.clone();
    let mail_auth_config = config.mail_auth.clone();
    let imap_pool = pool.clone();
    let roster_tx_for_imap = roster_tx.clone();
    let alarm_tx_for_imap = alarm_tx.clone();
    let audit_tx_for_imap = audit_tx.clone();
    tokio::spawn(async move {
        tracing::info!("Starting IMAP IDLE listener...");
        if let Err(e) = imap_idle::start_imap_idle_listener(
            imap_config,
            roster_export_config,
            alarm_mail_config,
            mail_auth_config,
            imap_pool,
            Some(roster_tx_for_imap),
            Some(alarm_tx_for_imap),
            Some(audit_tx_for_imap),
        )
        .await
        {
            tracing::error!("IMAP IDLE listener error: {}", e);
        }
    });

    // Start server
    let addr = config.server_addr();
    tracing::info!("Starting server on {}", addr);

    let listener = TcpListener::bind(&addr).await?;
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;

    Ok(())
}

/// Evaluates the backup rules (shift status, keyword rule) for the shift of every vehicle the
/// alarm called and, if any requests backup, starts one response round asking all of their
/// groups (a new alarm at most once, every matching follow-up mail again) via
/// [`start_backup_round`]. Returns the asked backup members, or `None` when no round was
/// started. Every failure only logs.
async fn request_backup(
    alarm_responses: &AlarmResponseService,
    push: &PushNotificationService,
    auth: &AuthService,
    result: &AlarmIngestResult,
    from_follow_up: bool,
) -> Option<Vec<uuid::Uuid>> {
    let request = match alarm_responses
        .resolve_backup_request(result.alarm_id, result.keyword.as_deref())
        .await
    {
        Ok(Some(request)) => request,
        Ok(None) => return None,
        Err(e) => {
            tracing::error!(
                alarm_id = %result.alarm_id,
                "Failed to resolve backup alert: {}",
                e
            );
            return None;
        }
    };
    start_backup_round(alarm_responses, push, auth, result, request, from_follow_up).await
}

/// New alarms without a roster shift only: a manual vehicle named like the called resource asks
/// its backup group unconditionally. Follow-up mails never get here, so there is no repeat
/// push. Same return value and logging as [`request_backup`].
async fn request_manual_vehicle_backup(
    alarm_responses: &AlarmResponseService,
    push: &PushNotificationService,
    auth: &AuthService,
    result: &AlarmIngestResult,
) -> Option<Vec<uuid::Uuid>> {
    let resource_called = result.resource_called.as_deref()?;
    let request = match alarm_responses
        .resolve_manual_vehicle_backup(resource_called)
        .await
    {
        Ok(Some(alert)) => BackupRequest {
            alerts: vec![alert],
        },
        Ok(None) => return None,
        Err(e) => {
            tracing::error!(
                alarm_id = %result.alarm_id,
                "Failed to resolve manual vehicle backup: {}",
                e
            );
            return None;
        }
    };
    start_backup_round(alarm_responses, push, auth, result, request, false).await
}

/// Starts the response round for a resolved request, pushes the members of every asked group
/// (each person once) and audits it. Returns the asked backup members, or `None` when no round
/// was started (one already exists for a new alarm, or the insert failed). Every failure only
/// logs.
async fn start_backup_round(
    alarm_responses: &AlarmResponseService,
    push: &PushNotificationService,
    auth: &AuthService,
    result: &AlarmIngestResult,
    request: BackupRequest,
    from_follow_up: bool,
) -> Option<Vec<uuid::Uuid>> {
    let round_id = match alarm_responses
        .start_round(result.alarm_id, &request, from_follow_up)
        .await
    {
        Ok(Some(round_id)) => round_id,
        Ok(None) => {
            tracing::warn!(
                alarm_id = %result.alarm_id,
                "Backup already requested; skipping push"
            );
            return None;
        }
        Err(e) => {
            tracing::error!(
                alarm_id = %result.alarm_id,
                "Failed to start response round: {}",
                e
            );
            return None;
        }
    };

    let user_ids = request.user_ids();
    for alert in request.alerts.iter().filter(|a| a.user_ids.is_empty()) {
        tracing::warn!(
            alarm_id = %result.alarm_id,
            unit = %alert.unit_name,
            group = %alert.group_name,
            "Backup requested but the group has no active members"
        );
    }
    if !user_ids.is_empty() {
        let push = push.clone();
        let incident_number = result.incident_number.clone();
        let keyword = result.keyword.clone();
        let unit_names = request.unit_names();
        let alarm_id = result.alarm_id;
        let recipients = user_ids.clone();
        tokio::spawn(async move {
            push.send_alarm_backup_requested(
                &incident_number,
                keyword.as_deref(),
                &unit_names,
                alarm_id,
                &recipients,
            )
            .await;
        });
    }

    let groups: Vec<serde_json::Value> = request
        .alerts
        .iter()
        .map(|alert| {
            serde_json::json!({
                "reason": alert.reason.as_str(),
                "ruleId": alert.reason.rule_id(),
                "unitId": alert.unit_id,
                "unitName": alert.unit_name,
                "groupId": alert.group_id,
                "groupName": alert.group_name,
                "shiftStatus": alert.shift_status,
                "recipients": alert.user_ids.len(),
            })
        })
        .collect();
    tracing::info!(
        alarm_id = %result.alarm_id,
        round_id = %round_id,
        units = %request.unit_names(),
        groups = %request.group_names().join(", "),
        recipients = user_ids.len(),
        "Response round started"
    );
    if let Err(e) = auth
        .create_audit_log(
            CreateAuditLog::new("alarm_backup_requested")
                .with_resource("alarm", result.alarm_id)
                .with_details(serde_json::json!({
                    "roundId": round_id,
                    "fromFollowUp": from_follow_up,
                    "groups": groups,
                    "recipients": user_ids.len(),
                })),
        )
        .await
    {
        tracing::error!(
            alarm_id = %result.alarm_id,
            "Failed to audit alarm_backup_requested: {}",
            e
        );
    }

    Some(user_ids)
}

/// Drops the users a round push went to from the alarm push, so nobody gets two pushes for one
/// alarm. An empty round leaves the alarm push untouched.
fn without_round_recipients(push: Vec<uuid::Uuid>, round: &[uuid::Uuid]) -> Vec<uuid::Uuid> {
    if round.is_empty() {
        return push;
    }
    let round: std::collections::HashSet<&uuid::Uuid> = round.iter().collect();
    push.into_iter().filter(|id| !round.contains(id)).collect()
}

/// Sends the alarm's current response counts to everyone allowed to see them (same audience as
/// the broadcast after an answer). Failures only log.
async fn broadcast_response_counts(
    alarm_responses: &AlarmResponseService,
    notifications: &NotificationService,
    result: &AlarmIngestResult,
) {
    let summary = match alarm_responses.summary(result.alarm_id).await {
        Ok(summary) => summary,
        Err(e) => {
            tracing::warn!(alarm_id = %result.alarm_id, "Failed to load response counts: {}", e);
            return;
        }
    };
    let audience = match alarm_responses.notification_audience(result.alarm_id).await {
        Ok(ids) => ids
            .into_iter()
            .map(|user_id| NotificationRecipient { user_id })
            .collect(),
        Err(e) => {
            tracing::warn!(alarm_id = %result.alarm_id, "Failed to load response audience: {}", e);
            return;
        }
    };
    notifications.notify(NotificationMessage::AlarmResponseUpdated {
        alarm_id: result.alarm_id,
        incident_number: result.incident_number.clone(),
        counts: summary.counts,
        audience,
    });
}

#[cfg(test)]
mod tests {
    use super::without_round_recipients;
    use uuid::Uuid;

    #[test]
    fn round_recipients_are_removed_from_the_alarm_push() {
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        assert_eq!(without_round_recipients(vec![a, b, c], &[b]), vec![a, c]);
    }

    #[test]
    fn disjoint_round_leaves_the_alarm_push_unchanged() {
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        assert_eq!(without_round_recipients(vec![a, b], &[c]), vec![a, b]);
    }

    #[test]
    fn empty_round_leaves_the_alarm_push_untouched() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        assert_eq!(without_round_recipients(vec![a, b], &[]), vec![a, b]);
    }
}
