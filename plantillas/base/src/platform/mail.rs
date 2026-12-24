use anyhow::{Context, Result};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
};

use super::config::MailConfig;

#[derive(Clone)]
pub struct Mailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
    app_url: String,
}

impl Mailer {
    /// No conecta todavía: un SMTP caído no impide arrancar.
    pub fn new(config: &MailConfig) -> Result<Self> {
        Ok(Self {
            transport: AsyncSmtpTransport::<Tokio1Executor>::from_url(&config.smtp_url)
                .context("SMTP_URL")?
                .build(),
            from: config.from.parse().context("MAIL_FROM")?,
            app_url: config.app_url.trim_end_matches('/').to_owned(),
        })
    }

    /// Enlace absoluto. Sale de la configuración y nunca de la cabecera `Host`, que el
    /// atacante controla y le entregaría el token.
    pub fn link(&self, path: &str) -> String {
        format!("{}{path}", self.app_url)
    }

    pub async fn send(&self, to: &str, subject: &str, text: String) -> Result<()> {
        let message = Message::builder()
            .from(self.from.clone())
            .to(to.parse().context("destinatario")?)
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(text)?;
        self.transport.send(message).await?;
        Ok(())
    }
}
