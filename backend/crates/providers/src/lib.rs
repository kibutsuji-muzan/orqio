pub mod email;
pub mod whatsapp;

pub use email::{
    build_google_auth_url, exchange_google_code, refresh_google_token, EmailAttachment,
    EmailMessageRequest, EmailProvider, EmailSendResult, GmailCredentials, GmailProvider,
    GoogleTokenResponse, SmtpConfig, SmtpProvider,
};
pub use whatsapp::{
    MetaTemplateSummary, MetaWhatsAppConfig, MetaWhatsAppProvider, WhatsAppMessageRequest,
    WhatsAppMessageType, WhatsAppProvider, WhatsAppSendResult,
};
