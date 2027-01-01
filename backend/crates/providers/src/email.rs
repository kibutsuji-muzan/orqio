use async_trait::async_trait;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use chrono::{DateTime, Duration, Utc};
use lettre::{
    message::{Attachment, Body, MultiPart, SinglePart},
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Message as LettreMessage, Tokio1Executor,
};
use orqio_core::{AppError, AppResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
pub struct EmailAttachment {
    pub filename: String,
    pub content_type: String,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailMessageRequest {
    pub to: String,
    pub from_name: Option<String>,
    pub from_email: String,
    pub reply_to: Option<String>,
    pub subject: String,
    pub html_body: Option<String>,
    pub text_body: Option<String>,
    pub signature: Option<String>,
    #[serde(default)]
    pub attachments: Vec<EmailAttachment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailSendResult {
    pub provider: String,
    pub provider_message_id: String,
    pub status: String,
    pub refreshed_access_token: Option<String>,
    pub refreshed_expires_at: Option<DateTime<Utc>>,
}

#[async_trait]
pub trait EmailProvider: Send + Sync {
    fn provider_name(&self) -> &'static str;
    async fn send_email(&self, req: &EmailMessageRequest) -> AppResult<EmailSendResult>;
    async fn test_connection(&self) -> AppResult<String>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmailCredentials {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Option<DateTime<Utc>>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub account_email: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoogleTokenResponse {
    pub access_token: String,
    pub expires_in: Option<i64>,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
    pub token_type: Option<String>,
}

pub fn build_google_auth_url(
    client_id: &str,
    redirect_uri: &str,
    state: &str,
) -> AppResult<String> {
    let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
        .map_err(|e| AppError::Internal(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair(
            "scope",
            "https://www.googleapis.com/auth/gmail.send https://www.googleapis.com/auth/userinfo.email",
        )
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("state", state);
    Ok(url.to_string())
}

pub async fn exchange_google_code(
    client_id: &str,
    client_secret: &str,
    redirect_uri: &str,
    code: &str,
) -> AppResult<GoogleTokenResponse> {
    let http = Client::new();
    let resp = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .await
        .map_err(|e| AppError::Provider {
            code: "oauth_network".into(),
            message: format!("Google OAuth token exchange failed: {e}"),
            permanent: false,
        })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(AppError::Provider {
            code: format!("oauth_{}", status.as_u16()),
            message: format!("Google OAuth rejected code exchange: {txt}"),
            permanent: status.is_client_error(),
        });
    }

    resp.json::<GoogleTokenResponse>()
        .await
        .map_err(|e| AppError::Provider {
            code: "oauth_parse".into(),
            message: format!("Invalid Google OAuth token response: {e}"),
            permanent: true,
        })
}

pub async fn refresh_google_token(
    client_id: &str,
    client_secret: &str,
    refresh_token: &str,
) -> AppResult<GoogleTokenResponse> {
    let http = Client::new();
    let resp = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("refresh_token", refresh_token),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|e| AppError::Provider {
            code: "oauth_refresh_network".into(),
            message: format!("Google OAuth token refresh failed: {e}"),
            permanent: false,
        })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let txt = resp.text().await.unwrap_or_default();
        return Err(AppError::Provider {
            code: format!("oauth_refresh_{}", status.as_u16()),
            message: format!("Google OAuth refresh rejected: {txt}"),
            permanent: status.is_client_error(),
        });
    }

    resp.json::<GoogleTokenResponse>()
        .await
        .map_err(|e| AppError::Provider {
            code: "oauth_parse".into(),
            message: format!("Invalid Google refresh response: {e}"),
            permanent: true,
        })
}

pub async fn fetch_google_user_email(access_token: &str) -> AppResult<String> {
    let http = Client::new();
    let resp = http
        .get("https://www.googleapis.com/oauth2/v3/userinfo")
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::Provider {
            code: "userinfo_network".into(),
            message: e.to_string(),
            permanent: false,
        })?;
    if !resp.status().is_success() {
        return Err(AppError::Provider {
            code: format!("userinfo_{}", resp.status().as_u16()),
            message: "Failed to verify Google userinfo".into(),
            permanent: resp.status().is_client_error(),
        });
    }
    let val: serde_json::Value = resp.json().await.map_err(|e| AppError::Provider {
        code: "userinfo_parse".into(),
        message: e.to_string(),
        permanent: true,
    })?;
    val.get("email")
        .and_then(|v| v.as_str())
        .map(ToString::to_string)
        .ok_or_else(|| AppError::Provider {
            code: "userinfo_missing_email".into(),
            message: "Google userinfo did not return email".into(),
            permanent: true,
        })
}

fn build_mime_message(req: &EmailMessageRequest) -> AppResult<LettreMessage> {
    let from_header = match &req.from_name {
        Some(name) if !name.trim().is_empty() => format!("{} <{}>", name.trim(), req.from_email),
        _ => req.from_email.clone(),
    };
    let mut builder = LettreMessage::builder()
        .from(
            from_header
                .parse()
                .map_err(|e| AppError::Validation(format!("Invalid From address: {e}")))?,
        )
        .to(req
            .to
            .parse()
            .map_err(|e| AppError::Validation(format!("Invalid To address: {e}")))?)
        .subject(&req.subject);

    if let Some(reply_to) = req.reply_to.as_deref().filter(|s| !s.trim().is_empty()) {
        builder = builder.reply_to(
            reply_to
                .parse()
                .map_err(|e| AppError::Validation(format!("Invalid Reply-To address: {e}")))?,
        );
    }

    let sig = req.signature.as_deref().unwrap_or("");
    let text_body = match (&req.text_body, sig.is_empty()) {
        (Some(t), true) => t.clone(),
        (Some(t), false) => format!("{t}\n\n--\n{sig}"),
        (None, true) => String::new(),
        (None, false) => format!("\n--\n{sig}"),
    };
    let clean_html = req.html_body.as_deref().filter(|h| !h.trim().is_empty());
    let html_body = match (clean_html, sig.is_empty()) {
        (Some(h), true) => Some(h.to_string()),
        (Some(h), false) => Some(format!("{h}<br><br><div class=\"signature\">{sig}</div>")),
        (None, _) => None,
    };

    let body_part = if let Some(html) = html_body {
        MultiPart::alternative_plain_html(text_body, html)
    } else {
        MultiPart::alternative().singlepart(SinglePart::plain(text_body))
    };

    if req.attachments.is_empty() {
        builder
            .multipart(body_part)
            .map_err(|e| AppError::Validation(format!("Failed to build email MIME: {e}")))
    } else {
        let mut mixed = MultiPart::mixed().multipart(body_part);
        for att in &req.attachments {
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(&att.data_base64)
                .map_err(|e| AppError::Validation(format!("Invalid attachment base64: {e}")))?;
            let ct = att
                .content_type
                .parse()
                .map_err(|e| AppError::Validation(format!("Invalid attachment MIME type: {e}")))?;
            mixed = mixed.singlepart(Attachment::new(att.filename.clone()).body(Body::new(bytes), ct));
        }
        builder
            .multipart(mixed)
            .map_err(|e| AppError::Validation(format!("Failed to build email MIME: {e}")))
    }
}

pub struct GmailProvider {
    pub creds: GmailCredentials,
    pub simulation_mode: bool,
    pub http: Client,
}

impl GmailProvider {
    pub fn new(creds: GmailCredentials, simulation_mode: bool) -> Self {
        Self {
            creds,
            simulation_mode,
            http: Client::new(),
        }
    }

    async fn ensure_fresh_token(&self) -> AppResult<(String, Option<String>, Option<DateTime<Utc>>)> {
        let needs_refresh = self
            .creds
            .expires_at
            .map(|exp| exp <= Utc::now() + Duration::seconds(60))
            .unwrap_or(false);

        if !needs_refresh {
            return Ok((self.creds.access_token.clone(), None, None));
        }

        let (Some(refresh), Some(cid), Some(csec)) = (
            self.creds.refresh_token.as_deref(),
            self.creds.client_id.as_deref(),
            self.creds.client_secret.as_deref(),
        ) else {
            return Err(AppError::Provider {
                code: "gmail_token_expired".into(),
                message: "Gmail OAuth access token expired and no refresh credentials available".into(),
                permanent: true,
            });
        };

        let refreshed = refresh_google_token(cid, csec, refresh).await?;
        let expires_at = refreshed
            .expires_in
            .map(|s| Utc::now() + Duration::seconds(s));
        Ok((
            refreshed.access_token.clone(),
            Some(refreshed.access_token),
            expires_at,
        ))
    }
}

#[async_trait]
impl EmailProvider for GmailProvider {
    fn provider_name(&self) -> &'static str {
        "gmail"
    }

    async fn send_email(&self, req: &EmailMessageRequest) -> AppResult<EmailSendResult> {
        let mime = build_mime_message(req)?;
        if self.simulation_mode {
            return Ok(EmailSendResult {
                provider: "gmail".into(),
                provider_message_id: format!("sim_gmail_{}", uuid::Uuid::new_v4()),
                status: "sent".into(),
                refreshed_access_token: None,
                refreshed_expires_at: None,
            });
        }

        let (access_token, refreshed_tok, refreshed_exp) = self.ensure_fresh_token().await?;
        let raw_encoded = URL_SAFE_NO_PAD.encode(mime.formatted());
        let resp = self
            .http
            .post("https://gmail.googleapis.com/gmail/v1/users/me/messages/send")
            .bearer_auth(&access_token)
            .json(&serde_json::json!({ "raw": raw_encoded }))
            .send()
            .await
            .map_err(|e| AppError::Provider {
                code: "gmail_network".into(),
                message: e.to_string(),
                permanent: false,
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            let permanent = status.as_u16() == 400
                || status.as_u16() == 401
                || status.as_u16() == 403
                || status.as_u16() == 404;
            return Err(AppError::Provider {
                code: format!("gmail_{}", status.as_u16()),
                message: format!("Gmail API error: {txt}"),
                permanent,
            });
        }

        let body: serde_json::Value = resp.json().await.map_err(|e| AppError::Provider {
            code: "gmail_parse".into(),
            message: e.to_string(),
            permanent: false,
        })?;
        let msg_id = body
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();

        Ok(EmailSendResult {
            provider: "gmail".into(),
            provider_message_id: msg_id,
            status: "sent".into(),
            refreshed_access_token: refreshed_tok,
            refreshed_expires_at: refreshed_exp,
        })
    }

    async fn test_connection(&self) -> AppResult<String> {
        if self.simulation_mode {
            return Ok(format!(
                "Simulated Gmail connection verified for {}",
                self.creds.account_email.as_deref().unwrap_or("connected-account")
            ));
        }
        let (access_token, _, _) = self.ensure_fresh_token().await?;
        let email = fetch_google_user_email(&access_token).await?;
        Ok(format!("Connected and verified Gmail account: {email}"))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub use_tls: bool,
}

pub struct SmtpProvider {
    pub config: SmtpConfig,
    pub simulation_mode: bool,
}

impl SmtpProvider {
    pub fn new(config: SmtpConfig, simulation_mode: bool) -> Self {
        Self {
            config,
            simulation_mode,
        }
    }

    fn build_transport(&self) -> AppResult<AsyncSmtpTransport<Tokio1Executor>> {
        let creds = Credentials::new(self.config.username.clone(), self.config.password.clone());
        let builder = if self.config.use_tls && self.config.port == 465 {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&self.config.host)
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&self.config.host)
        }
        .map_err(|e| AppError::Provider {
            code: "smtp_config".into(),
            message: format!("Invalid SMTP host {}: {e}", self.config.host),
            permanent: true,
        })?;

        Ok(builder.port(self.config.port).credentials(creds).build())
    }
}

#[async_trait]
impl EmailProvider for SmtpProvider {
    fn provider_name(&self) -> &'static str {
        "smtp"
    }

    async fn send_email(&self, req: &EmailMessageRequest) -> AppResult<EmailSendResult> {
        let mime = build_mime_message(req)?;
        if self.simulation_mode {
            return Ok(EmailSendResult {
                provider: "smtp".into(),
                provider_message_id: format!("sim_smtp_{}", uuid::Uuid::new_v4()),
                status: "sent".into(),
                refreshed_access_token: None,
                refreshed_expires_at: None,
            });
        }

        let transport = self.build_transport()?;
        transport.send(mime).await.map_err(|e| AppError::Provider {
            code: "smtp_send".into(),
            message: format!("SMTP send failed: {e}"),
            permanent: e.is_permanent(),
        })?;

        Ok(EmailSendResult {
            provider: "smtp".into(),
            provider_message_id: format!("smtp_{}", uuid::Uuid::new_v4()),
            status: "sent".into(),
            refreshed_access_token: None,
            refreshed_expires_at: None,
        })
    }

    async fn test_connection(&self) -> AppResult<String> {
        if self.simulation_mode {
            return Ok(format!(
                "Simulated SMTP connection verified for {}:{}",
                self.config.host, self.config.port
            ));
        }
        let transport = self.build_transport()?;
        let ok = transport
            .test_connection()
            .await
            .map_err(|e| AppError::Provider {
                code: "smtp_test".into(),
                message: format!("SMTP connection test failed: {e}"),
                permanent: true,
            })?;
        if !ok {
            return Err(AppError::Provider {
                code: "smtp_noop_failed".into(),
                message: "SMTP NOOP check returned false".into(),
                permanent: true,
            });
        }
        Ok(format!(
            "SMTP connection verified for {}:{}",
            self.config.host, self.config.port
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_html_body_sends_plain_text_only() {
        let msg = build_mime_message(&EmailMessageRequest {
            to: "recipient@example.com".into(),
            from_name: Some("Kaifi Ansari".into()),
            from_email: "sender@example.com".into(),
            reply_to: None,
            subject: "Quick note".into(),
            html_body: Some("   ".into()),
            text_body: Some("Hello world".into()),
            signature: None,
            attachments: vec![],
        })
        .unwrap();
        let raw = String::from_utf8_lossy(&msg.formatted()).to_string();
        assert!(raw.contains("text/plain"));
        assert!(!raw.contains("text/html"));
    }
}
