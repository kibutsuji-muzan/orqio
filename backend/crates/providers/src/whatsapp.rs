use async_trait::async_trait;
use orqio_core::{AppError, AppResult};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaWhatsAppConfig {
    pub app_id: String,
    pub app_secret: String,
    pub waba_id: String,
    pub phone_number_id: String,
    pub access_token: String,
    pub graph_api_version: String,
    pub webhook_verify_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, utoipa::ToSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum WhatsAppMessageType {
    Template {
        template_name: String,
        language_code: String,
        #[serde(default)]
        body_parameters: Vec<String>,
    },
    Text {
        body: String,
        #[serde(default)]
        preview_url: bool,
    },
    Media {
        media_kind: String, // image, document, video, audio
        media_url: String,
        caption: Option<String>,
        filename: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatsAppMessageRequest {
    pub to_phone: String,
    pub message: WhatsAppMessageType,
    #[serde(default)]
    pub customer_service_window_open: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatsAppSendResult {
    pub provider_message_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaTemplateSummary {
    pub id: String,
    pub name: String,
    pub language: String,
    pub category: String,
    pub status: String,
    pub components: Value,
}

#[async_trait]
pub trait WhatsAppProvider: Send + Sync {
    async fn send_message(&self, req: &WhatsAppMessageRequest) -> AppResult<WhatsAppSendResult>;
    async fn test_connection(&self) -> AppResult<String>;
    async fn sync_templates(&self) -> AppResult<Vec<MetaTemplateSummary>>;
}

pub struct MetaWhatsAppProvider {
    pub config: MetaWhatsAppConfig,
    pub simulation_mode: bool,
    pub http: Client,
}

impl MetaWhatsAppProvider {
    pub fn new(config: MetaWhatsAppConfig, simulation_mode: bool) -> Self {
        Self {
            config,
            simulation_mode,
            http: Client::new(),
        }
    }

    fn base_url(&self) -> String {
        let ver = if self.config.graph_api_version.starts_with('v') {
            self.config.graph_api_version.clone()
        } else {
            format!("v{}", self.config.graph_api_version)
        };
        format!("https://graph.facebook.com/{ver}")
    }
}

#[async_trait]
impl WhatsAppProvider for MetaWhatsAppProvider {
    async fn send_message(&self, req: &WhatsAppMessageRequest) -> AppResult<WhatsAppSendResult> {
        // Enforce Meta policy: free-form text/media messages outside an open 24h customer service window
        // must use an approved template message.
        match &req.message {
            WhatsAppMessageType::Text { .. } | WhatsAppMessageType::Media { .. } => {
                if !req.customer_service_window_open {
                    return Err(AppError::Provider {
                        code: "whatsapp_policy_window_closed".into(),
                        message: "Free-form WhatsApp messages require an active 24-hour customer service window; send an approved template message instead".into(),
                        permanent: true,
                    });
                }
            }
            WhatsAppMessageType::Template { .. } => {}
        }

        if self.simulation_mode {
            return Ok(WhatsAppSendResult {
                provider_message_id: format!("sim_wamid.{}", uuid::Uuid::new_v4()),
                status: "accepted".into(),
            });
        }

        let to_digits: String = req
            .to_phone
            .chars()
            .filter(|c| c.is_ascii_digit())
            .collect();

        let payload = match &req.message {
            WhatsAppMessageType::Template {
                template_name,
                language_code,
                body_parameters,
            } => {
                let mut components = vec![];
                if !body_parameters.is_empty() {
                    let params: Vec<Value> = body_parameters
                        .iter()
                        .map(|p| json!({ "type": "text", "text": p }))
                        .collect();
                    components.push(json!({
                        "type": "body",
                        "parameters": params
                    }));
                }
                json!({
                    "messaging_product": "whatsapp",
                    "recipient_type": "individual",
                    "to": to_digits,
                    "type": "template",
                    "template": {
                        "name": template_name,
                        "language": { "code": language_code },
                        "components": components
                    }
                })
            }
            WhatsAppMessageType::Text { body, preview_url } => {
                json!({
                    "messaging_product": "whatsapp",
                    "recipient_type": "individual",
                    "to": to_digits,
                    "type": "text",
                    "text": {
                        "preview_url": preview_url,
                        "body": body
                    }
                })
            }
            WhatsAppMessageType::Media {
                media_kind,
                media_url,
                caption,
                filename,
            } => {
                let mut media_obj = json!({ "link": media_url });
                if let Some(cap) = caption {
                    media_obj["caption"] = json!(cap);
                }
                if let Some(fname) = filename {
                    if media_kind == "document" {
                        media_obj["filename"] = json!(fname);
                    }
                }
                json!({
                    "messaging_product": "whatsapp",
                    "recipient_type": "individual",
                    "to": to_digits,
                    "type": media_kind,
                    media_kind: media_obj
                })
            }
        };

        let url = format!("{}/{}/messages", self.base_url(), self.config.phone_number_id);
        let resp = self
            .http
            .post(url)
            .bearer_auth(&self.config.access_token)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Provider {
                code: "whatsapp_network".into(),
                message: e.to_string(),
                permanent: false,
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            let permanent = status.is_client_error() && status.as_u16() != 429;
            return Err(AppError::Provider {
                code: format!("meta_{}", status.as_u16()),
                message: format!("Meta Graph API error: {txt}"),
                permanent,
            });
        }

        let body: Value = resp.json().await.map_err(|e| AppError::Provider {
            code: "meta_parse".into(),
            message: e.to_string(),
            permanent: false,
        })?;
        let msg_id = body
            .get("messages")
            .and_then(|m| m.get(0))
            .and_then(|m| m.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();

        Ok(WhatsAppSendResult {
            provider_message_id: msg_id,
            status: "accepted".into(),
        })
    }

    async fn test_connection(&self) -> AppResult<String> {
        if self.config.phone_number_id.trim().is_empty()
            || self.config.access_token.trim().is_empty()
        {
            return Err(AppError::Validation(
                "Phone Number ID and Access Token are required".into(),
            ));
        }

        if self.simulation_mode {
            return Ok(format!(
                "Simulated Meta WhatsApp Cloud API verified for phone_number_id {}",
                self.config.phone_number_id
            ));
        }

        let url = format!(
            "{}/{}?fields=display_phone_number,verified_name,quality_rating",
            self.base_url(),
            self.config.phone_number_id
        );
        let resp = self
            .http
            .get(url)
            .bearer_auth(&self.config.access_token)
            .send()
            .await
            .map_err(|e| AppError::Provider {
                code: "whatsapp_test_network".into(),
                message: e.to_string(),
                permanent: false,
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let txt = resp.text().await.unwrap_or_default();
            return Err(AppError::Provider {
                code: format!("meta_test_{}", status.as_u16()),
                message: format!("Meta API rejected credentials: {txt}"),
                permanent: status.is_client_error(),
            });
        }

        let val: Value = resp.json().await.map_err(|e| AppError::Provider {
            code: "meta_parse".into(),
            message: e.to_string(),
            permanent: false,
        })?;
        let display = val
            .get("display_phone_number")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let name = val
            .get("verified_name")
            .and_then(|v| v.as_str())
            .unwrap_or("Verified Business");
        Ok(format!("Connected to {name} ({display})"))
    }

    async fn sync_templates(&self) -> AppResult<Vec<MetaTemplateSummary>> {
        if self.simulation_mode {
            return Ok(vec![MetaTemplateSummary {
                id: "sim_tpl_welcome_01".into(),
                name: "welcome_onboarding".into(),
                language: "en_US".into(),
                category: "UTILITY".into(),
                status: "APPROVED".into(),
                components: json!([
                    {
                        "type": "BODY",
                        "text": "Hi {{1}}, welcome to Orqio! Your profile is now active."
                    }
                ]),
            }]);
        }

        let url = format!(
            "{}/{}/message_templates?limit=100",
            self.base_url(),
            self.config.waba_id
        );
        let resp = self
            .http
            .get(url)
            .bearer_auth(&self.config.access_token)
            .send()
            .await
            .map_err(|e| AppError::Provider {
                code: "meta_sync_network".into(),
                message: e.to_string(),
                permanent: false,
            })?;

        if !resp.status().is_success() {
            let txt = resp.text().await.unwrap_or_default();
            return Err(AppError::Provider {
                code: "meta_sync_error".into(),
                message: format!("Failed to sync Meta templates: {txt}"),
                permanent: false,
            });
        }

        let val: Value = resp.json().await.map_err(|e| AppError::Provider {
            code: "meta_parse".into(),
            message: e.to_string(),
            permanent: false,
        })?;
        let data = val
            .get("data")
            .and_then(|d| d.as_array())
            .cloned()
            .unwrap_or_default();

        let mut out = Vec::with_capacity(data.len());
        for item in data {
            out.push(MetaTemplateSummary {
                id: item
                    .get("id")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                name: item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                language: item
                    .get("language")
                    .and_then(|v| v.as_str())
                    .unwrap_or("en_US")
                    .to_string(),
                category: item
                    .get("category")
                    .and_then(|v| v.as_str())
                    .unwrap_or("UTILITY")
                    .to_string(),
                status: item
                    .get("status")
                    .and_then(|v| v.as_str())
                    .unwrap_or("PENDING")
                    .to_string(),
                components: item.get("components").cloned().unwrap_or_else(|| json!([])),
            });
        }
        Ok(out)
    }
}
