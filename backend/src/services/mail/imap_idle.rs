use chrono::{Duration as ChronoDuration, Utc};
use imap::extensions::idle::WaitOutcome;
use imap::Session;
use mail_parser::{MessageParser, MimeHeaders};
use native_tls::TlsStream;
use serde_json::json;
use sqlx::PgPool;
use std::fs;
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::config::{AlarmMailConfig, ImapConfig, MailAuthConfig, RosterExportConfig};
use crate::error::AppError;
use crate::models::CreateAuditLog;
use crate::services::mail::auth as mail_auth;
use crate::services::roster::MAX_ROSTER_JSON_BYTES;
use crate::services::AlarmService;

type ImapSession = Session<TlsStream<TcpStream>>;

#[derive(Clone, Copy)]
enum ArchiveReplayMode {
    Both,
    RosterOnly,
    AlarmOnly,
}

/// Sender to notify when roster JSON files are saved (for async processing).
/// Use try_send from sync context to avoid blocking IMAP IDLE.
pub type RosterFileSender = tokio::sync::mpsc::Sender<PathBuf>;

/// Sender for audit log entries (system/background actions, user_id = None).
pub type AuditLogSender = tokio::sync::mpsc::Sender<CreateAuditLog>;
pub type AlarmPayloadSender = tokio::sync::mpsc::Sender<AlarmIngestRequest>;

/// How often INBOX is searched for unseen mail when no IDLE notification arrives.
const INBOX_RESCAN_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// How long the IMAP reader waits for an alarm to be stored before leaving its mail in INBOX.
const ALARM_INGEST_ACK_TIMEOUT: Duration = Duration::from_secs(60);

/// A parsed alarm mail queued for ingest. When `ack` is set, the consumer must report whether the
/// alarm was stored; the IMAP reader only deletes the mail on `true`.
pub struct AlarmIngestRequest {
    pub payload: crate::services::AlarmIngestPayload,
    pub ack: Option<std::sync::mpsc::SyncSender<bool>>,
}

impl AlarmIngestRequest {
    /// Report the ingest outcome. The reader may have timed out and gone, so a closed channel is fine.
    pub fn acknowledge(&self, stored: bool) {
        if let Some(ref ack) = self.ack {
            let _ = ack.try_send(stored);
        }
    }
}

pub struct ImapIdleService {
    config: ImapConfig,
    roster_export: RosterExportConfig,
    alarm_mail: AlarmMailConfig,
    mail_auth: MailAuthConfig,
    #[allow(dead_code)]
    pool: PgPool,
    on_roster_saved: Option<RosterFileSender>,
    on_alarm_parsed: Option<AlarmPayloadSender>,
    on_audit_log: Option<AuditLogSender>,
    last_archive_cleanup_at: Option<SystemTime>,
}

impl ImapIdleService {
    /// The replayable mailboxes: only mails that failed are kept at all.
    fn archive_folders(&self) -> Vec<&str> {
        vec![self.config.failed_folder.as_str()]
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        config: ImapConfig,
        roster_export: RosterExportConfig,
        alarm_mail: AlarmMailConfig,
        mail_auth: MailAuthConfig,
        pool: PgPool,
        on_roster_saved: Option<RosterFileSender>,
        on_alarm_parsed: Option<AlarmPayloadSender>,
        on_audit_log: Option<AuditLogSender>,
    ) -> Self {
        Self {
            config,
            roster_export,
            alarm_mail,
            mail_auth,
            pool,
            on_roster_saved,
            on_alarm_parsed,
            on_audit_log,
            last_archive_cleanup_at: None,
        }
    }

    /// Verifies the Authentication-Results header of an inbound message before
    /// it may create alarms or rosters. Returns the rejection reason on failure.
    fn inbound_mail_auth_check(&self, raw: &[u8]) -> Result<(), String> {
        if !self.mail_auth.require_auth_results {
            return Ok(());
        }
        let parsed = MessageParser::default()
            .parse(raw)
            .ok_or_else(|| "message could not be parsed".to_string())?;
        let check = mail_auth::verify_authentication_results(&parsed, &self.mail_auth);
        if check.passed {
            Ok(())
        } else {
            Err(check.detail)
        }
    }

    fn audit_rejected_email(&self, email_type: &str, seq: u32, reason: &str) {
        if let Some(ref tx) = self.on_audit_log {
            let _ = tx.try_send(
                CreateAuditLog::new("email.rejected")
                    .with_resource_type("email")
                    .with_details(json!({
                        "type": email_type,
                        "seq": seq,
                        "reason": reason,
                    })),
            );
        }
    }

    fn connect_sync(&self) -> Result<ImapSession, AppError> {
        let addr = format!("{}:{}", self.config.host, self.config.port);
        tracing::debug!(
            "IMAP IDLE: Connecting to {} as {}",
            addr,
            self.config.username
        );

        let stream = TcpStream::connect(&addr)
            .map_err(|e| AppError::Imap(format!("Failed to connect: {e}")))?;

        // Set read timeout for IDLE (29 minutes as per RFC)
        stream
            .set_read_timeout(Some(Duration::from_secs(29 * 60)))
            .map_err(|e| AppError::Imap(format!("Failed to set timeout: {e}")))?;

        // B25: IMAP_USE_TLS=false is honored — we refuse to connect rather than silently
        // wrapping in TLS anyway (this build's session type is TLS-only).
        if !self.config.use_tls {
            return Err(AppError::Imap(
                "IMAP_USE_TLS=false: plaintext IMAP is not supported. Set IMAP_USE_TLS=true (default) or use a TLS-terminating proxy in front of the server.".to_string(),
            ));
        }

        let tls = native_tls::TlsConnector::new()
            .map_err(|e| AppError::Imap(format!("TLS connector error: {e}")))?;

        let tls_stream = tls
            .connect(&self.config.host, stream)
            .map_err(|e| AppError::Imap(format!("TLS handshake failed: {e}")))?;

        let client = imap::Client::new(tls_stream);

        let session = client
            .login(&self.config.username, &self.config.password)
            .map_err(|e| AppError::Imap(format!("Login failed: {}", e.0)))?;

        tracing::debug!("IMAP IDLE: Successfully connected and authenticated");
        Ok(session)
    }

    fn run_idle_loop_sync(&mut self) -> Result<(), AppError> {
        let mut session = self.connect_sync()?;

        // Select INBOX
        session
            .select("INBOX")
            .map_err(|e| AppError::Imap(format!("Failed to select INBOX: {e}")))?;
        self.ensure_archive_folders_sync(&mut session)?;

        tracing::info!("IMAP IDLE: Connected and watching INBOX");

        loop {
            self.maybe_cleanup_archive_sync(&mut session)?;
            // Process any existing unseen messages first
            self.process_new_emails_sync(&mut session)?;

            // Start IDLE mode and wait for new mail
            let idle_handle = session
                .idle()
                .map_err(|e| AppError::Imap(format!("Failed to start IDLE: {e}")))?;

            tracing::debug!("IMAP IDLE: Entering IDLE mode...");

            // Wait for a server notification, but no longer than the rescan interval: a mail
            // marked unread by hand may not produce one, and a failed alarm mail kept in INBOX
            // should be retried without waiting for the next delivery. The interval is also
            // well inside the 29 minutes after which RFC 2177 asks clients to re-issue IDLE.
            let result = idle_handle.wait_with_timeout(INBOX_RESCAN_INTERVAL);

            match result {
                Ok(WaitOutcome::MailboxChanged) => {
                    tracing::debug!("IMAP IDLE: Received notification, checking for new mail...");
                }
                Ok(WaitOutcome::TimedOut) => {
                    tracing::debug!("IMAP IDLE: Rescan interval elapsed, checking INBOX...");
                }
                Err(e) => {
                    tracing::warn!("IMAP IDLE wait error: {}. Reconnecting...", e);
                    return Err(AppError::Imap(format!("IDLE wait error: {e}")));
                }
            }

            // After the wait completes, the session is no longer borrowed by idle_handle.
            // We need to reconnect to get a fresh session since the handle consumed it.
            // This is a limitation of the imap crate API.
            tracing::debug!("IMAP IDLE: Reconnecting for next IDLE cycle");
            session = self.connect_sync()?;
            session
                .select("INBOX")
                .map_err(|e| AppError::Imap(format!("Failed to select INBOX: {e}")))?;
            self.ensure_archive_folders_sync(&mut session)?;
        }
    }

    fn process_archive_folders_sync(&mut self) -> Result<(usize, usize), AppError> {
        let mut session = self.connect_sync()?;
        self.ensure_archive_folders_sync(&mut session)?;

        let mut processed = 0usize;
        let mut failed = 0usize;

        for folder in self.archive_folders() {
            session.select(folder).map_err(|e| {
                AppError::Imap(format!("Failed to select archive folder {folder}: {e}"))
            })?;

            // search() returns an unordered set; replay in mailbox order (oldest first) so a
            // later roster export is applied after an earlier one.
            let mut messages: Vec<u32> = session
                .search("ALL")
                .map_err(|e| {
                    AppError::Imap(format!("Failed to search archive folder {folder}: {e}"))
                })?
                .into_iter()
                .collect();
            messages.sort_unstable();

            if messages.is_empty() {
                tracing::info!("Archive replay ({}): no messages", folder);
                continue;
            }

            tracing::info!(
                "Archive replay ({}): processing {} message(s)",
                folder,
                messages.len()
            );

            for seq in messages {
                match self.fetch_and_process_archive_email_sync(
                    &mut session,
                    seq,
                    ArchiveReplayMode::Both,
                ) {
                    Ok(_) => processed += 1,
                    Err(e) => {
                        failed += 1;
                        tracing::error!(
                            "Archive replay ({}): failed to process email {}: {}",
                            folder,
                            seq,
                            e
                        );
                    }
                }
            }
        }

        Ok((processed, failed))
    }

    fn process_archive_folder_sync(
        &mut self,
        folder: &str,
        mode: ArchiveReplayMode,
    ) -> Result<(usize, usize), AppError> {
        let mut session = self.connect_sync()?;
        self.ensure_archive_folders_sync(&mut session)?;
        session.select(folder).map_err(|e| {
            AppError::Imap(format!("Failed to select archive folder {folder}: {e}"))
        })?;

        // search() returns an unordered set; replay in mailbox order (oldest first) so a later
        // roster export is applied after an earlier one.
        let mut messages: Vec<u32> = session
            .search("ALL")
            .map_err(|e| AppError::Imap(format!("Failed to search archive folder {folder}: {e}")))?
            .into_iter()
            .collect();
        messages.sort_unstable();

        if messages.is_empty() {
            tracing::info!("Archive replay ({}): no messages", folder);
            return Ok((0, 0));
        }

        tracing::info!(
            "Archive replay ({}): processing {} message(s)",
            folder,
            messages.len()
        );

        let mut processed = 0usize;
        let mut failed = 0usize;
        for seq in messages {
            match self.fetch_and_process_archive_email_sync(&mut session, seq, mode) {
                Ok(_) => processed += 1,
                Err(e) => {
                    failed += 1;
                    tracing::error!(
                        "Archive replay ({}): failed to process email {}: {}",
                        folder,
                        seq,
                        e
                    );
                }
            }
        }

        Ok((processed, failed))
    }

    fn ensure_archive_folders_sync(&self, session: &mut ImapSession) -> Result<(), AppError> {
        for folder in self.archive_folders() {
            match session.create(folder) {
                Ok(_) => {
                    tracing::info!("Created IMAP archive folder {}", folder);
                }
                Err(e) => {
                    // Folder may already exist; verify by selecting it.
                    session.select(folder).map_err(|_| {
                        AppError::Imap(format!(
                            "Failed to create/select archive folder {folder}: {e}"
                        ))
                    })?;
                }
            }
        }

        session
            .select("INBOX")
            .map_err(|sel| AppError::Imap(format!("Failed to re-select INBOX: {sel}")))?;
        Ok(())
    }

    fn process_new_emails_sync(&self, session: &mut ImapSession) -> Result<(), AppError> {
        // Search for unseen messages
        let unseen = session
            .search("UNSEEN")
            .map_err(|e| AppError::Imap(format!("Failed to search: {e}")))?;

        if unseen.is_empty() {
            tracing::debug!("No new unseen messages");
            return Ok(());
        }

        tracing::info!("Found {} unseen message(s)", unseen.len());

        // Process higher sequence numbers first so expunge does not invalidate
        // not-yet-processed lower sequence numbers in this batch.
        let mut unseen_desc: Vec<u32> = unseen.into_iter().collect();
        unseen_desc.sort_unstable_by(|a, b| b.cmp(a));

        for seq in unseen_desc {
            match self.fetch_and_process_email_sync(session, seq) {
                Ok(_) => {
                    tracing::info!("Processed email {}", seq);
                }
                Err(e) => {
                    tracing::error!("Failed to process email {}: {}", seq, e);
                }
            }
        }

        Ok(())
    }

    fn fetch_and_process_email_sync(
        &self,
        session: &mut ImapSession,
        seq: u32,
    ) -> Result<(), AppError> {
        // Fetch the email (raw RFC 822 message)
        let messages = session
            .fetch(seq.to_string(), "BODY[]")
            .map_err(|e| AppError::Imap(format!("Failed to fetch message: {e}")))?;

        for message in messages.iter() {
            let mut is_roster = false;
            let mut is_alarm = false;
            let mut alarm_stored = true;

            if let Some(body) = message.body() {
                if let Err(reason) = self.inbound_mail_auth_check(body) {
                    if self.matches_ingest_subjects(body) {
                        tracing::warn!(
                            "Rejected email {} failing mail authentication: {}",
                            seq,
                            reason
                        );
                        self.audit_rejected_email("inbound", seq, &reason);
                    }
                    session
                        .store(seq.to_string(), "+FLAGS (\\Seen)")
                        .map_err(|e| AppError::Imap(format!("Failed to mark as seen: {e}")))?;
                    // A rejected alarm or roster mail is kept for debugging, for
                    // IMAP_FAILED_RETENTION_DAYS. Anything else is not ours to move.
                    if self.matches_ingest_subjects(body) {
                        self.move_to_failed_sync(session, seq)?;
                    }
                    continue;
                }

                if let Some((saved, subject, sender)) = self.process_roster_export_email(body) {
                    is_roster = true;
                    tracing::info!(
                        "Saved {} JSON attachment(s) from duty export email (seq {})",
                        saved,
                        seq
                    );
                    // Audit log for roster export email processing
                    if let Some(ref tx) = self.on_audit_log {
                        let _ = tx.try_send(
                            CreateAuditLog::new("email.processed")
                                .with_resource_type("email")
                                .with_details(json!({
                                    "type": "roster_export",
                                    "seq": seq,
                                    "subject": subject,
                                    "sender": sender,
                                    "files_saved": saved,
                                })),
                        );
                    }
                }

                if let Some(payload) = AlarmService::parse_alarm_mail(
                    body,
                    &self.alarm_mail.subject,
                    self.alarm_mail.sender.as_deref(),
                    self.alarm_mail.max_raw_bytes,
                ) {
                    is_alarm = true;
                    if let Some(ref tx) = self.on_alarm_parsed {
                        alarm_stored = Self::ingest_alarm_and_wait(tx, payload.clone(), seq);
                    }
                    if let Some(ref tx) = self.on_audit_log {
                        let _ = tx.try_send(
                            CreateAuditLog::new("email.processed")
                                .with_resource_type("email")
                                .with_details(json!({
                                    "type": "alarm_mail",
                                    "seq": seq,
                                    "alarm_message_id": payload.alarm_message_id,
                                    "incident_number": payload.incident_number,
                                    "alarm_datetime": payload.alarm_datetime,
                                })),
                        );
                    }
                }
            }

            if is_alarm && !alarm_stored {
                // Keep the mail in INBOX and unseen so the next pass retries it. Ingest is
                // idempotent per alarm Message-Id, so a retry after a late success is harmless.
                session
                    .store(seq.to_string(), "-FLAGS (\\Seen)")
                    .map_err(|e| AppError::Imap(format!("Failed to mark as unseen: {e}")))?;
                tracing::warn!(
                    "Alarm email {} was not stored; kept in INBOX for retry",
                    seq
                );
                continue;
            }

            // Mark as seen before moving out of INBOX.
            session
                .store(seq.to_string(), "+FLAGS (\\Seen)")
                .map_err(|e| AppError::Imap(format!("Failed to mark as seen: {e}")))?;

            if is_alarm || is_roster {
                // Processed: the alarm is in the database, the roster file on disk. The mail
                // (patient data included) is not kept.
                self.delete_processed_sync(session, seq)?;
            } else {
                tracing::debug!(
                    "Email {} was not roster/alarm; kept in INBOX (marked as seen)",
                    seq
                );
            }
        }
        Ok(())
    }

    fn fetch_and_process_archive_email_sync(
        &self,
        session: &mut ImapSession,
        seq: u32,
        mode: ArchiveReplayMode,
    ) -> Result<(), AppError> {
        let messages = session
            .fetch(seq.to_string(), "BODY[]")
            .map_err(|e| AppError::Imap(format!("Failed to fetch message: {e}")))?;

        for message in messages.iter() {
            if let Some(body) = message.body() {
                if let Err(reason) = self.inbound_mail_auth_check(body) {
                    if self.matches_ingest_subjects(body) {
                        tracing::warn!(
                            "Archive replay: rejected email {} failing mail authentication: {}",
                            seq,
                            reason
                        );
                        self.audit_rejected_email("archive_replay", seq, &reason);
                    }
                    continue;
                }

                if !matches!(mode, ArchiveReplayMode::AlarmOnly) {
                    if let Some((saved, subject, sender)) = self.process_roster_export_email(body) {
                        tracing::info!(
                            "Saved {} JSON attachment(s) from archived duty export email (seq {})",
                            saved,
                            seq
                        );
                        if let Some(ref tx) = self.on_audit_log {
                            let _ = tx.try_send(
                                CreateAuditLog::new("email.processed")
                                    .with_resource_type("email")
                                    .with_details(json!({
                                        "type": "roster_export",
                                        "seq": seq,
                                        "subject": subject,
                                        "sender": sender,
                                        "files_saved": saved,
                                        "source": "archive_replay",
                                    })),
                            );
                        }
                    }
                }

                if !matches!(mode, ArchiveReplayMode::RosterOnly) {
                    if let Some(payload) = AlarmService::parse_alarm_mail(
                        body,
                        &self.alarm_mail.subject,
                        self.alarm_mail.sender.as_deref(),
                        self.alarm_mail.max_raw_bytes,
                    ) {
                        if let Some(ref tx) = self.on_alarm_parsed {
                            let _ = tx.try_send(AlarmIngestRequest {
                                payload: payload.clone(),
                                ack: None,
                            });
                        }
                        if let Some(ref tx) = self.on_audit_log {
                            let _ = tx.try_send(
                                CreateAuditLog::new("email.processed")
                                    .with_resource_type("email")
                                    .with_details(json!({
                                        "type": "alarm_mail",
                                        "seq": seq,
                                        "alarm_message_id": payload.alarm_message_id,
                                        "incident_number": payload.incident_number,
                                        "alarm_datetime": payload.alarm_datetime,
                                        "source": "archive_replay",
                                    })),
                            );
                        }
                    }
                }
            }
        }

        Ok(())
    }

    /// Queue an alarm for ingest and block until the consumer reports whether it was stored.
    /// A full or closed queue, a failed ingest and a timeout all count as not stored.
    fn ingest_alarm_and_wait(
        tx: &AlarmPayloadSender,
        payload: crate::services::AlarmIngestPayload,
        seq: u32,
    ) -> bool {
        let (ack_tx, ack_rx) = std::sync::mpsc::sync_channel(1);
        let request = AlarmIngestRequest {
            payload,
            ack: Some(ack_tx),
        };
        if let Err(e) = tx.try_send(request) {
            tracing::error!("Failed to queue alarm email {} for ingest: {}", seq, e);
            return false;
        }
        match ack_rx.recv_timeout(ALARM_INGEST_ACK_TIMEOUT) {
            Ok(stored) => stored,
            Err(e) => {
                tracing::error!("No ingest result for alarm email {}: {}", seq, e);
                false
            }
        }
    }

    fn delete_processed_sync(&self, session: &mut ImapSession, seq: u32) -> Result<(), AppError> {
        session
            .store(seq.to_string(), "+FLAGS (\\Deleted)")
            .map_err(|e| AppError::Imap(format!("Failed to mark message {seq} as deleted: {e}")))?;
        session
            .expunge()
            .map_err(|e| AppError::Imap(format!("Failed to expunge INBOX: {e}")))?;
        tracing::info!("Deleted processed email {} from INBOX", seq);
        Ok(())
    }

    fn move_to_failed_sync(&self, session: &mut ImapSession, seq: u32) -> Result<(), AppError> {
        let folder = self.config.failed_folder.as_str();
        let seq_set = seq.to_string();
        session.copy(&seq_set, folder).map_err(|e| {
            AppError::Imap(format!(
                "Failed to copy message {seq} to folder {folder}: {e}"
            ))
        })?;
        session
            .store(&seq_set, "+FLAGS (\\Deleted)")
            .map_err(|e| AppError::Imap(format!("Failed to mark message {seq} as deleted: {e}")))?;
        session
            .expunge()
            .map_err(|e| AppError::Imap(format!("Failed to expunge INBOX after move: {e}")))?;
        tracing::info!("Moved rejected email {} to folder {}", seq, folder);
        Ok(())
    }

    fn maybe_cleanup_archive_sync(&mut self, session: &mut ImapSession) -> Result<(), AppError> {
        let now = SystemTime::now();
        let one_day = Duration::from_secs(24 * 60 * 60);
        if let Some(last) = self.last_archive_cleanup_at {
            if now.duration_since(last).unwrap_or_default() < one_day {
                return Ok(());
            }
        }

        self.cleanup_archive_sync(session)?;
        self.last_archive_cleanup_at = Some(now);
        Ok(())
    }

    /// Delete every message in the selected mailbox that matches `query`. Returns the count.
    fn delete_matching_sync(session: &mut ImapSession, query: &str) -> Result<usize, AppError> {
        let matches = session
            .search(query)
            .map_err(|e| AppError::Imap(format!("Failed to search messages: {e}")))?;
        if matches.is_empty() {
            return Ok(0);
        }
        for seq in &matches {
            session
                .store(seq.to_string(), "+FLAGS (\\Deleted)")
                .map_err(|e| {
                    AppError::Imap(format!("Failed to mark message {seq} as deleted: {e}"))
                })?;
        }
        session
            .expunge()
            .map_err(|e| AppError::Imap(format!("Failed to expunge during cleanup: {e}")))?;
        Ok(matches.len())
    }

    /// Daily mailbox cleanup:
    /// - the failed folder loses mails older than `failed_retention_days`;
    /// - alarm mails that sat in INBOX that long (ingest kept failing) are deleted too, so
    ///   patient data does not pile up there;
    /// - the archive folders of earlier versions are emptied — processed mails are no longer
    ///   kept at all.
    ///
    /// IMAP `BEFORE` compares dates, not times, so a mail goes up to a day after the limit.
    fn cleanup_archive_sync(&self, session: &mut ImapSession) -> Result<(), AppError> {
        let days = self.config.failed_retention_days;
        let threshold = Utc::now() - ChronoDuration::days(days as i64);
        let before = format!("BEFORE {}", threshold.format("%d-%b-%Y"));

        let failed = self.config.failed_folder.as_str();
        session
            .select(failed)
            .map_err(|e| AppError::Imap(format!("Failed to select folder {failed}: {e}")))?;
        let deleted = Self::delete_matching_sync(session, &before)?;
        if deleted > 0 {
            tracing::info!(
                "Mail cleanup ({}): deleted {} message(s) older than {} days",
                failed,
                deleted,
                days
            );
        }

        for folder in &self.config.legacy_archive_folders {
            if folder == failed || session.select(folder).is_err() {
                // Never existed, or already removed by hand.
                continue;
            }
            let deleted = Self::delete_matching_sync(session, "ALL")?;
            if deleted > 0 {
                tracing::info!(
                    "Mail cleanup ({}): deleted {} archived message(s); processed mails are no longer kept",
                    folder,
                    deleted
                );
            }
        }

        // Return to INBOX for normal processing.
        session
            .select("INBOX")
            .map_err(|e| AppError::Imap(format!("Failed to re-select INBOX: {e}")))?;
        if let Some(subject) = imap_quoted(self.alarm_mail.subject.trim()) {
            let deleted =
                Self::delete_matching_sync(session, &format!("{before} SUBJECT {subject}"))?;
            if deleted > 0 {
                tracing::warn!(
                    "Mail cleanup (INBOX): deleted {} alarm mail(s) that could not be stored for {} days",
                    deleted,
                    days
                );
            }
        }

        Ok(())
    }

    /// Process duty export emails: filter by subject/sender, save .json attachments to pending.
    /// Returns Some((count, subject, sender)) if processed, None if not a duty export email.
    fn process_roster_export_email(&self, raw: &[u8]) -> Option<(usize, String, String)> {
        let parsed = MessageParser::default().parse(raw)?;

        // Check subject contains ROSTER_EXPORT_SUBJECT
        let subject = parsed.subject()?;
        if !subject
            .to_lowercase()
            .contains(&self.roster_export.subject.to_lowercase())
        {
            tracing::trace!(
                "Skipping email: subject {:?} does not contain {:?}",
                subject,
                self.roster_export.subject
            );
            return None;
        }

        // Check sender matches ROSTER_EXPORT_SENDER (case-insensitive)
        let sender_email = Self::extract_sender_email(&parsed)?;
        if sender_email.to_lowercase() != self.roster_export.sender.to_lowercase() {
            tracing::debug!(
                "Skipping email: sender {:?} does not match {:?}",
                sender_email,
                self.roster_export.sender
            );
            return None;
        }

        tracing::info!(
            "Processing roster export email: subject={:?}, sender={}",
            subject,
            sender_email
        );

        // Ensure pending directory exists
        let pending_dir = self.roster_export.tmp_base_path.join("pending");
        fs::create_dir_all(&pending_dir)
            .map_err(|e| {
                tracing::error!("Failed to create pending dir: {}", e);
            })
            .ok()?;

        // Save .json attachments
        let mut saved = 0;
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis();

        for (i, attachment) in parsed.attachments().enumerate() {
            let filename = attachment
                .attachment_name()
                .unwrap_or("attachment")
                .to_string();
            if !filename.to_lowercase().ends_with(".json") {
                tracing::debug!("Skipping non-JSON attachment: {}", filename);
                continue;
            }

            let contents = attachment.contents();
            if contents.is_empty() {
                tracing::warn!("Empty JSON attachment: {}", filename);
                continue;
            }
            if contents.len() > MAX_ROSTER_JSON_BYTES {
                tracing::warn!(
                    "Skipping oversized roster JSON attachment {} ({} bytes, max {})",
                    filename,
                    contents.len(),
                    MAX_ROSTER_JSON_BYTES
                );
                continue;
            }

            // Unique filename: timestamp_seq_index_originalname
            let safe_name = Path::new(&filename)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("attachment.json");
            let unique_name = format!("{timestamp}_{i}_{safe_name}");
            let path = pending_dir.join(&unique_name);

            match fs::write(&path, contents) {
                Ok(_) => {
                    tracing::info!("Saved roster export JSON to {:?}", path);
                    saved += 1;
                    if let Some(ref tx) = self.on_roster_saved {
                        let _ = tx.try_send(path.clone());
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to save {}: {}", path.display(), e);
                }
            }
        }

        if saved > 0 {
            Some((saved, subject.to_string(), sender_email.clone()))
        } else {
            tracing::warn!("Roster export email matched but had no .json attachments");
            None
        }
    }

    /// Whether the email's subject matches the roster or alarm filters, i.e.
    /// it would have been ingested. Used to avoid noisy logs for unrelated mail.
    fn matches_ingest_subjects(&self, raw: &[u8]) -> bool {
        let Some(parsed) = MessageParser::default().parse(raw) else {
            return false;
        };
        let Some(subject) = parsed.subject() else {
            return false;
        };
        let subject = subject.to_lowercase();
        subject.contains(&self.roster_export.subject.to_lowercase())
            || subject.contains(&self.alarm_mail.subject.trim().to_lowercase())
    }

    fn extract_sender_email(parsed: &mail_parser::Message) -> Option<String> {
        // Prefer From header over Return-Path: Return-Path gets SRS-rewritten when emails
        // are forwarded (e.g. SRS0=...@relay.com), so From preserves the original sender.
        parsed
            .from()
            .and_then(|addr| {
                addr.first()
                    .and_then(|a| a.address().map(|s| s.to_string()))
            })
            .or_else(|| parsed.return_address().map(|a| a.to_string()))
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn start_imap_idle_listener(
    config: ImapConfig,
    roster_export: RosterExportConfig,
    alarm_mail: AlarmMailConfig,
    mail_auth: MailAuthConfig,
    pool: PgPool,
    on_roster_saved: Option<RosterFileSender>,
    on_alarm_parsed: Option<AlarmPayloadSender>,
    on_audit_log: Option<AuditLogSender>,
) -> Result<(), AppError> {
    let mut backoff = Duration::from_secs(1);
    let max_backoff = Duration::from_secs(60);

    loop {
        tracing::debug!(
            "IMAP IDLE: Starting connection to {}:{}. Backoff: {:?}",
            config.host,
            config.port,
            backoff
        );
        let service = ImapIdleService::new(
            config.clone(),
            roster_export.clone(),
            alarm_mail.clone(),
            mail_auth.clone(),
            pool.clone(),
            on_roster_saved.clone(),
            on_alarm_parsed.clone(),
            on_audit_log.clone(),
        );

        // Run the synchronous IDLE loop in a blocking thread
        let result = tokio::task::spawn_blocking(move || {
            let mut s = service;
            s.run_idle_loop_sync()
        })
        .await;

        match result {
            Ok(Ok(_)) => {
                // Reset backoff on successful connection
                backoff = Duration::from_secs(1);
            }
            Ok(Err(e)) => {
                tracing::error!("IMAP IDLE error: {}. Reconnecting in {:?}...", e, backoff);
            }
            Err(e) => {
                tracing::error!(
                    "IMAP task panicked: {}. Reconnecting in {:?}...",
                    e,
                    backoff
                );
            }
        }

        tokio::time::sleep(backoff).await;

        // Exponential backoff
        backoff = std::cmp::min(backoff * 2, max_backoff);
    }
}

/// `value` as an IMAP quoted string, or `None` when it is empty or cannot be quoted
/// (non-ASCII or control characters would need a literal).
fn imap_quoted(value: &str) -> Option<String> {
    if value.is_empty() || !value.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) {
        return None;
    }
    Some(format!(
        "\"{}\"",
        value.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

#[allow(clippy::too_many_arguments)]
pub async fn process_archive_folders_once(
    config: ImapConfig,
    roster_export: RosterExportConfig,
    alarm_mail: AlarmMailConfig,
    mail_auth: MailAuthConfig,
    pool: PgPool,
    on_roster_saved: Option<RosterFileSender>,
    on_alarm_parsed: Option<AlarmPayloadSender>,
    on_audit_log: Option<AuditLogSender>,
) -> Result<(usize, usize), AppError> {
    let result = tokio::task::spawn_blocking(move || {
        let mut service = ImapIdleService::new(
            config,
            roster_export,
            alarm_mail,
            mail_auth,
            pool,
            on_roster_saved,
            on_alarm_parsed,
            on_audit_log,
        );
        service.process_archive_folders_sync()
    })
    .await
    .map_err(|e| AppError::Imap(format!("Archive replay task failed: {e}")))?;

    result
}

#[allow(clippy::too_many_arguments)]
pub async fn process_roster_archive_once(
    config: ImapConfig,
    roster_export: RosterExportConfig,
    alarm_mail: AlarmMailConfig,
    mail_auth: MailAuthConfig,
    pool: PgPool,
    on_roster_saved: Option<RosterFileSender>,
    on_alarm_parsed: Option<AlarmPayloadSender>,
    on_audit_log: Option<AuditLogSender>,
) -> Result<(usize, usize), AppError> {
    let folder = config.failed_folder.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut service = ImapIdleService::new(
            config,
            roster_export,
            alarm_mail,
            mail_auth,
            pool,
            on_roster_saved,
            on_alarm_parsed,
            on_audit_log,
        );
        service.process_archive_folder_sync(&folder, ArchiveReplayMode::RosterOnly)
    })
    .await
    .map_err(|e| AppError::Imap(format!("Roster archive replay task failed: {e}")))?;

    result
}

#[allow(clippy::too_many_arguments)]
pub async fn process_alarm_archive_once(
    config: ImapConfig,
    roster_export: RosterExportConfig,
    alarm_mail: AlarmMailConfig,
    mail_auth: MailAuthConfig,
    pool: PgPool,
    on_roster_saved: Option<RosterFileSender>,
    on_alarm_parsed: Option<AlarmPayloadSender>,
    on_audit_log: Option<AuditLogSender>,
) -> Result<(usize, usize), AppError> {
    let folder = config.failed_folder.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mut service = ImapIdleService::new(
            config,
            roster_export,
            alarm_mail,
            mail_auth,
            pool,
            on_roster_saved,
            on_alarm_parsed,
            on_audit_log,
        );
        service.process_archive_folder_sync(&folder, ArchiveReplayMode::AlarmOnly)
    })
    .await
    .map_err(|e| AppError::Imap(format!("Alarm archive replay task failed: {e}")))?;

    result
}

#[cfg(test)]
mod tests {
    use super::imap_quoted;

    #[test]
    fn imap_quoted_escapes_or_refuses() {
        assert_eq!(
            imap_quoted("secur. AlarmMail").as_deref(),
            Some("\"secur. AlarmMail\"")
        );
        assert_eq!(imap_quoted(r#"a"b\c"#).as_deref(), Some(r#""a\"b\\c""#));
        assert_eq!(imap_quoted(""), None);
        assert_eq!(imap_quoted("Alarm\r\nLOGOUT"), None);
        assert_eq!(imap_quoted("Dépêche"), None);
    }
}
