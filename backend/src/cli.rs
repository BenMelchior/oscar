use clap::{Parser, Subcommand};
use sqlx::PgPool;

use crate::{
    config::Config,
    error::AppResult,
    models::CreateUser,
    services::{mail::imap_idle, AlarmService, AuthService, RosterProcessor},
};

#[derive(Parser)]
#[command(name = "oscar")]
#[command(about = "Oscar Backend Server", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Create an admin user
    CreateAdmin {
        /// Admin's first name (optional)
        #[arg(long)]
        firstname: Option<String>,

        /// Admin's last name (optional)
        #[arg(long)]
        name: Option<String>,

        /// Admin's email address
        #[arg(long)]
        email: String,

        /// Admin's handle (4 letters + 2 digits, e.g., ADMN01)
        #[arg(long)]
        handle: String,
    },

    /// Process roster JSON files from pending and/or failures folder
    ProcessRosterFiles {
        /// Process files in tmp/pending
        #[arg(long)]
        pending: bool,

        /// Process files in tmp/failures (retry)
        #[arg(long)]
        failures: bool,
    },

    /// Replay roster emails from the IMAP failed folder (IMAP_FAILED_FOLDER)
    ProcessRoster {
        /// Import shifts even when a roster does not start today (development/testing).
        /// Files are applied in archive order, so each unit ends up with its newest roster.
        #[arg(long)]
        ignore_date: bool,
    },

    /// Replay alarm emails from the IMAP failed folder (IMAP_FAILED_FOLDER)
    ProcessAlarm,

    /// Start the server (default)
    Serve,
}

pub async fn run_create_admin(
    pool: &PgPool,
    config: &Config,
    firstname: Option<String>,
    name: Option<String>,
    email: String,
    handle: String,
) -> AppResult<()> {
    let auth_service = AuthService::new(pool.clone(), config.clone());

    let create_user = CreateUser {
        firstname,
        name,
        email: email.clone(),
        handle: handle.clone(),
    };

    let user = auth_service.create_admin(create_user).await?;

    // Get user with permissions for display
    let user_with_perms = auth_service.get_user_with_permissions(user.id).await?;

    println!("Admin user ready!");
    println!("  ID:          {}", user_with_perms.id);
    println!("  Name:        {}", user_with_perms.display_name());
    println!(
        "  Email:       {}",
        user_with_perms.email.as_deref().unwrap_or("(none)")
    );
    println!("  Handle:      {}", user_with_perms.handle);
    println!("  Roles:       {}", user_with_perms.roles.join(", "));
    println!("  Permissions: {} total", user_with_perms.permissions.len());

    Ok(())
}

pub async fn run_process_roster_files(
    pool: &PgPool,
    config: &Config,
    pending: bool,
    failures: bool,
) -> AppResult<()> {
    let processor = RosterProcessor::new(pool.clone(), config.roster_export.clone());

    // If neither flag set, process both
    let process_pending = pending || !failures;
    let process_failures = failures || !pending;

    if process_pending {
        let (success, failed) = processor.process_folder("pending").await?;
        println!("Pending: {success} succeeded, {failed} failed");
    }
    if process_failures {
        let (success, failed) = processor.process_folder("failures").await?;
        println!("Failures: {success} succeeded, {failed} failed");
    }

    Ok(())
}

/// The IMAP reader queues work with `try_send`, which drops items once the channel is full.
/// A replay reads the whole archive at once, so size the channel for it instead of for live mail.
const REPLAY_CHANNEL_CAPACITY: usize = 16_384;

pub async fn run_process_roster(
    pool: &PgPool,
    config: &Config,
    ignore_date: bool,
) -> AppResult<()> {
    let (roster_tx, mut roster_rx) =
        tokio::sync::mpsc::channel::<std::path::PathBuf>(REPLAY_CHANNEL_CAPACITY);
    let (alarm_tx, mut alarm_rx) =
        tokio::sync::mpsc::channel::<imap_idle::AlarmIngestRequest>(REPLAY_CHANNEL_CAPACITY);

    let roster_processor = RosterProcessor::new(pool.clone(), config.roster_export.clone())
        .with_ignore_shift_date(ignore_date);
    let alarm_service = AlarmService::new(pool.clone())
        .with_detail_retention_hours(config.alarm_mail.detail_retention_hours);

    let roster_worker = tokio::spawn(async move {
        let mut ok = 0usize;
        let mut failed = 0usize;
        while let Some(path) = roster_rx.recv().await {
            match roster_processor.process_file(&path).await {
                Ok(_) => {
                    ok += 1;
                    if let Err(e) = RosterProcessor::move_after_processing(
                        roster_processor.config(),
                        &path,
                        true,
                    ) {
                        tracing::error!("Failed to delete processed roster file: {}", e);
                    }
                }
                Err(e) => {
                    failed += 1;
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
        (ok, failed)
    });

    let alarm_worker = tokio::spawn(async move {
        let mut ok = 0usize;
        let mut failed = 0usize;
        while let Some(request) = alarm_rx.recv().await {
            match alarm_service.ingest_payload(request.payload).await {
                Ok(_) => ok += 1,
                Err(e) => {
                    failed += 1;
                    tracing::error!("Failed to ingest alarm mail payload: {}", e);
                }
            }
        }
        (ok, failed)
    });

    let (mail_ok, mail_failed) = imap_idle::process_roster_archive_once(
        config.imap.clone(),
        config.roster_export.clone(),
        config.alarm_mail.clone(),
        config.mail_auth.clone(),
        pool.clone(),
        Some(roster_tx.clone()),
        Some(alarm_tx.clone()),
        None,
    )
    .await?;

    drop(roster_tx);
    drop(alarm_tx);

    let (roster_ok, roster_failed) = roster_worker
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("Roster worker failed: {e}")))?;
    let (alarm_ok, alarm_failed) = alarm_worker
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("Alarm worker failed: {e}")))?;

    println!("Roster replay from the failed folder complete:");
    println!("  Archive mails processed: {mail_ok} ok, {mail_failed} failed");
    println!("  Roster files processed: {roster_ok} ok, {roster_failed} failed");
    println!("  Alarm payloads ingested: {alarm_ok} ok, {alarm_failed} failed");

    Ok(())
}

pub async fn run_process_alarm(pool: &PgPool, config: &Config) -> AppResult<()> {
    let (alarm_tx, mut alarm_rx) =
        tokio::sync::mpsc::channel::<imap_idle::AlarmIngestRequest>(REPLAY_CHANNEL_CAPACITY);
    let alarm_service = AlarmService::new(pool.clone())
        .with_detail_retention_hours(config.alarm_mail.detail_retention_hours);

    let alarm_worker = tokio::spawn(async move {
        let mut ok = 0usize;
        let mut failed = 0usize;
        while let Some(request) = alarm_rx.recv().await {
            match alarm_service.ingest_payload(request.payload).await {
                Ok(_) => ok += 1,
                Err(e) => {
                    failed += 1;
                    tracing::error!("Failed to ingest alarm mail payload: {}", e);
                }
            }
        }
        (ok, failed)
    });

    let (mail_ok, mail_failed) = imap_idle::process_alarm_archive_once(
        config.imap.clone(),
        config.roster_export.clone(),
        config.alarm_mail.clone(),
        config.mail_auth.clone(),
        pool.clone(),
        None,
        Some(alarm_tx.clone()),
        None,
    )
    .await?;

    drop(alarm_tx);

    let (alarm_ok, alarm_failed) = alarm_worker
        .await
        .map_err(|e| crate::error::AppError::Internal(format!("Alarm worker failed: {e}")))?;

    println!("Alarm replay from the failed folder complete:");
    println!("  Archive mails processed: {mail_ok} ok, {mail_failed} failed");
    println!("  Alarm payloads ingested: {alarm_ok} ok, {alarm_failed} failed");

    Ok(())
}
