use lettre::{
    message::MultiPart, transport::smtp::authentication::Credentials,
    transport::smtp::extension::ClientId, AsyncSmtpTransport, AsyncTransport, Message,
    Tokio1Executor,
};
use std::env;
use std::path::Path;
use std::time::Duration;
use tera::Tera;

use crate::{
    config::SmtpConfig,
    error::{AppError, AppResult},
};

pub struct MailService {
    smtp_config: SmtpConfig,
    from: String,
    frontend_url: String,
    is_production: bool,
    allow_insecure_smtp: bool,
    templates: Tera,
}

impl MailService {
    async fn deliver(&self, email: Message, template: &str) -> AppResult<()> {
        tracing::debug!(template, "sending mail");
        let transport = self.build_transport()?;
        transport
            .send(email)
            .await
            .map_err(|e| AppError::MailSend(format!("Failed to send email: {e}")))?;
        Ok(())
    }

    fn build_transport(&self) -> AppResult<AsyncSmtpTransport<Tokio1Executor>> {
        let cfg = &self.smtp_config;
        // Production-safe defaults:
        // - 587: explicit STARTTLS submission (common for authenticated clients)
        // - 465: implicit TLS (SMTPS)
        // - other ports: plain SMTP builder (e.g. local relay/dev)
        let mut builder = if cfg.port == 587 {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&cfg.host).map_err(|e| {
                AppError::MailSend(format!(
                    "Invalid SMTP STARTTLS relay host '{}': {}",
                    cfg.host, e
                ))
            })?
        } else if cfg.port == 465 {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&cfg.host).map_err(|e| {
                AppError::MailSend(format!(
                    "Invalid SMTP SMTPS relay host '{}': {}",
                    cfg.host, e
                ))
            })?
        } else if self.is_production && !self.allow_insecure_smtp {
            return Err(AppError::MailSend(format!(
                "SMTP port {} does not use TLS (B24). Use port 587 (STARTTLS) or 465 (SMTPS), or set SMTP_ALLOW_INSECURE=true for non-standard dev relays",
                cfg.port
            )));
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.host)
        };

        builder = builder
            .port(cfg.port)
            .hello_name(ClientId::Domain("localhost".to_string()))
            .timeout(Some(Duration::from_secs(30)));

        if let (Some(u), Some(p)) = (&cfg.username, &cfg.password) {
            builder = builder.credentials(Credentials::new(u.clone(), p.clone()));
        }

        Ok(builder.build())
    }

    pub fn new(
        smtp_config: &SmtpConfig,
        frontend_url: &str,
        is_production: bool,
        allow_insecure_smtp: bool,
    ) -> AppResult<Self> {
        let template_base = env::var("TEMPLATE_DIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(std::path::PathBuf::from)
            // Default for container/runtime deployments.
            .unwrap_or_else(|| std::path::PathBuf::from("/app/templates"));
        let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut templates = Tera::default();
        for (name, path) in [
            ("auth_email.html", "templates/auth_email.html"),
            ("auth_email.txt", "templates/auth_email.txt"),
            ("welcome_email.html", "templates/welcome_email.html"),
            ("welcome_email.txt", "templates/welcome_email.txt"),
            ("activation_email.html", "templates/activation_email.html"),
            ("activation_email.txt", "templates/activation_email.txt"),
            (
                "account_locked_email.html",
                "templates/account_locked_email.html",
            ),
            (
                "account_locked_email.txt",
                "templates/account_locked_email.txt",
            ),
            (
                "internship_request_created_email.html",
                "templates/internship_request_created_email.html",
            ),
            (
                "internship_request_created_email.txt",
                "templates/internship_request_created_email.txt",
            ),
            (
                "internship_request_completed_email.html",
                "templates/internship_request_completed_email.html",
            ),
            (
                "internship_request_completed_email.txt",
                "templates/internship_request_completed_email.txt",
            ),
            (
                "internship_request_rejected_email.html",
                "templates/internship_request_rejected_email.html",
            ),
            (
                "internship_request_rejected_email.txt",
                "templates/internship_request_rejected_email.txt",
            ),
            (
                "member_internship_assigned_email.html",
                "templates/member_internship_assigned_email.html",
            ),
            (
                "member_internship_assigned_email.txt",
                "templates/member_internship_assigned_email.txt",
            ),
            (
                "activity_survey_email.html",
                "templates/activity_survey_email.html",
            ),
            (
                "activity_survey_email.txt",
                "templates/activity_survey_email.txt",
            ),
        ] {
            let full_path = template_base.join(name);
            let full_path = if full_path.exists() {
                full_path
            } else {
                // Fallback for local `cargo run` from source checkout.
                manifest_dir.join(path)
            };
            let content = std::fs::read_to_string(&full_path)
                .map_err(|e| AppError::MailSend(format!("Failed to read {path}: {e}")))?;
            templates
                .add_raw_template(name, &content)
                .map_err(|e| AppError::MailSend(format!("Template {name}: {e}")))?;
        }

        Ok(Self {
            smtp_config: smtp_config.clone(),
            from: smtp_config.from.clone(),
            frontend_url: frontend_url.to_string(),
            is_production,
            allow_insecure_smtp,
            templates,
        })
    }

    pub async fn send_auth_email(
        &self,
        to_email: &str,
        to_name: &str,
        magic_link_token: &str,
        code: &str,
    ) -> AppResult<()> {
        let magic_link = format!(
            "{}/auth/verify#token={}",
            self.frontend_url, magic_link_token
        );

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("magic_link", &magic_link);
        ctx.insert("code", code);

        let html_body = self
            .templates
            .render("auth_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("auth_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Your Oscar Login Code")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "auth_email").await?;

        Ok(())
    }

    async fn send_plain(
        &self,
        to_email: &str,
        to_name: &str,
        subject: &str,
        body: String,
        template: &str,
    ) -> AppResult<()> {
        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject(subject)
            .header(lettre::message::header::ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;
        self.deliver(email, template).await
    }

    /// Sent to the NEW address: the link applies the change.
    pub async fn send_email_change_confirmation(
        &self,
        new_email: &str,
        to_name: &str,
        token: &str,
    ) -> AppResult<()> {
        let link = format!("{}/auth/confirm-email#token={}", self.frontend_url, token);
        let body = format!(
            "Hallo {to_name},\n\nfuer dein Oscar-Konto wurde diese E-Mail-Adresse als neue Adresse angegeben. \
Oeffne zum Bestaetigen diesen Link (gueltig 24 Stunden):\n{link}\n\n\
Danach musst du dich auf allen Geraeten neu anmelden.\n\n\
Wenn du das nicht warst, ignoriere diese Nachricht: Es aendert sich nichts.\n\n- Das Oscar-Team\n"
        );
        self.send_plain(
            new_email,
            to_name,
            "Neue E-Mail-Adresse bestaetigen",
            body,
            "email_change_confirmation",
        )
        .await
    }

    /// Sent to the OLD address when a change is requested or applied.
    pub async fn send_email_change_notice(
        &self,
        old_email: &str,
        to_name: &str,
        new_email: &str,
        applied: bool,
    ) -> AppResult<()> {
        let (subject, what) = if applied {
            (
                "Deine Oscar-E-Mail-Adresse wurde geaendert",
                format!("Die E-Mail-Adresse deines Oscar-Kontos wurde auf {new_email} geaendert."),
            )
        } else {
            (
                "Aenderung deiner Oscar-E-Mail-Adresse angefragt",
                format!(
                    "Fuer dein Oscar-Konto wurde angefragt, die E-Mail-Adresse auf {new_email} zu aendern. \
Die Aenderung gilt erst, wenn sie ueber die neue Adresse bestaetigt wird."
                ),
            )
        };
        let body = format!(
            "Hallo {to_name},\n\n{what}\n\nWarst du das nicht, melde dich bei deiner Einheit, damit dein Konto geprueft wird.\n\n- Das Oscar-Team\n"
        );
        self.send_plain(old_email, to_name, subject, body, "email_change_notice")
            .await
    }

    pub async fn send_welcome_email(
        &self,
        to_email: &str,
        to_name: &str,
        handle: &str,
    ) -> AppResult<()> {
        let login_link = format!("{}/auth/login", self.frontend_url);

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("handle", handle);
        ctx.insert("login_link", &login_link);

        let html_body = self
            .templates
            .render("welcome_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("welcome_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Welcome to Oscar")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "welcome_email").await?;

        Ok(())
    }

    pub async fn send_activation_email(&self, to_email: &str, to_name: &str) -> AppResult<()> {
        let login_link = format!("{}/auth/login", self.frontend_url);

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("login_link", &login_link);

        let html_body = self
            .templates
            .render("activation_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("activation_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Dein Oscar Konto ist jetzt aktiv")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "activation_email").await?;

        Ok(())
    }

    pub async fn send_account_locked_email(
        &self,
        to_email: &str,
        to_name: &str,
        reason_preset: Option<&str>,
        reason_custom: Option<&str>,
    ) -> AppResult<()> {
        let support_link = format!("{}/auth/login", self.frontend_url);
        let reason_preset = reason_preset.map(str::trim).filter(|s| !s.is_empty());
        let reason_custom = reason_custom.map(str::trim).filter(|s| !s.is_empty());
        let reason = match (reason_preset, reason_custom) {
            (Some(preset), Some(custom)) => format!("{preset} - {custom}"),
            (Some(preset), None) => preset.to_string(),
            (None, Some(custom)) => custom.to_string(),
            (None, None) => "Kein Grund angegeben".to_string(),
        };

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("reason", &reason);
        ctx.insert("support_link", &support_link);

        let html_body = self
            .templates
            .render("account_locked_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("account_locked_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Dein Oscar Konto wurde gesperrt")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "account_locked_email").await?;

        Ok(())
    }

    pub async fn send_internship_request_created_email(
        &self,
        to_email: &str,
        to_name: &str,
        trainee_name: &str,
        internship_name: &str,
        request_id: uuid::Uuid,
    ) -> AppResult<()> {
        let request_link = format!("{}/internship/requests/{}", self.frontend_url, request_id);

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("trainee_name", trainee_name);
        ctx.insert("internship_name", internship_name);
        ctx.insert("request_link", &request_link);

        let html_body = self
            .templates
            .render("internship_request_created_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("internship_request_created_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Oscar: Neue Bewertungsanfrage")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "internship_request_created_email")
            .await?;

        Ok(())
    }

    pub async fn send_internship_request_completed_email(
        &self,
        to_email: &str,
        to_name: &str,
        preceptor_name: &str,
        internship_name: &str,
        request_id: uuid::Uuid,
    ) -> AppResult<()> {
        let request_link = format!("{}/internship/requests/{}", self.frontend_url, request_id);

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("preceptor_name", preceptor_name);
        ctx.insert("internship_name", internship_name);
        ctx.insert("request_link", &request_link);

        let html_body = self
            .templates
            .render("internship_request_completed_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("internship_request_completed_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Oscar: Bewertungsanfrage genehmigt")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "internship_request_completed_email")
            .await?;

        Ok(())
    }

    pub async fn send_internship_request_rejected_email(
        &self,
        to_email: &str,
        to_name: &str,
        preceptor_name: &str,
        internship_name: &str,
        rejection_reason: Option<&str>,
        request_id: uuid::Uuid,
    ) -> AppResult<()> {
        let request_link = format!("{}/internship/requests/{}", self.frontend_url, request_id);
        let rejection_reason = rejection_reason
            .map(str::trim)
            .filter(|value| !value.is_empty());

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("preceptor_name", preceptor_name);
        ctx.insert("internship_name", internship_name);
        ctx.insert("request_link", &request_link);
        ctx.insert("has_rejection_reason", &rejection_reason.is_some());
        ctx.insert("rejection_reason", &rejection_reason.unwrap_or(""));

        let html_body = self
            .templates
            .render("internship_request_rejected_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("internship_request_rejected_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Oscar: Bewertungsanfrage abgelehnt")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "internship_request_rejected_email")
            .await?;

        Ok(())
    }

    pub async fn send_member_internship_assigned_email(
        &self,
        to_email: &str,
        to_name: &str,
        internship_name: &str,
        preceptor_name: &str,
        preceptor_email: Option<&str>,
        member_internship_id: uuid::Uuid,
    ) -> AppResult<()> {
        let internship_link = format!(
            "{}/internship/my-internships/{}",
            self.frontend_url, member_internship_id
        );
        let preceptor_email_display = preceptor_email.unwrap_or("nicht hinterlegt");

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("internship_name", internship_name);
        ctx.insert("preceptor_name", preceptor_name);
        ctx.insert("preceptor_email", preceptor_email_display);
        ctx.insert("has_preceptor_email", &preceptor_email.is_some());
        ctx.insert("internship_link", &internship_link);

        let html_body = self
            .templates
            .render("member_internship_assigned_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("member_internship_assigned_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject("Oscar: Praktikum zugewiesen")
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "member_internship_assigned_email")
            .await?;

        Ok(())
    }

    /// Attendance survey with one-click Anmelden / Abmelden links. The tokens go into the
    /// links only; never log them.
    #[allow(clippy::too_many_arguments)]
    pub async fn send_activity_survey_email(
        &self,
        to_email: &str,
        to_name: &str,
        label: &str,
        group_name: &str,
        start_label: &str,
        end_label: &str,
        description: Option<&str>,
        closes_label: &str,
        activity_id: uuid::Uuid,
        present_token: &str,
        excused_token: &str,
    ) -> AppResult<()> {
        let present_link = format!(
            "{}/activities/respond#token={}",
            self.frontend_url, present_token
        );
        let excused_link = format!(
            "{}/activities/respond#token={}",
            self.frontend_url, excused_token
        );
        let activity_link = format!("{}/activities/{}", self.frontend_url, activity_id);
        let description = description.map(str::trim).filter(|d| !d.is_empty());

        let mut ctx = tera::Context::new();
        ctx.insert("to_name", to_name);
        ctx.insert("label", label);
        ctx.insert("group_name", group_name);
        ctx.insert("start_label", start_label);
        ctx.insert("end_label", end_label);
        ctx.insert("has_description", &description.is_some());
        ctx.insert("description", description.unwrap_or(""));
        ctx.insert("closes_label", closes_label);
        ctx.insert("present_link", &present_link);
        ctx.insert("excused_link", &excused_link);
        ctx.insert("activity_link", &activity_link);

        let html_body = self
            .templates
            .render("activity_survey_email.html", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;
        let text_body = self
            .templates
            .render("activity_survey_email.txt", &ctx)
            .map_err(|e| AppError::MailSend(format!("Template render error: {e}")))?;

        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| AppError::MailSend(format!("Invalid from address: {e}")))?,
            )
            .to(format!("{to_name} <{to_email}>")
                .parse()
                .map_err(|e| AppError::MailSend(format!("Invalid to address: {e}")))?)
            .subject(format!("Oscar: Umfrage – {label}"))
            .multipart(MultiPart::alternative_plain_html(text_body, html_body))
            .map_err(|e| AppError::MailSend(format!("Failed to build email: {e}")))?;

        self.deliver(email, "activity_survey_email").await?;

        Ok(())
    }
}
