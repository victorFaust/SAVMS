use anyhow::{anyhow, bail, Context, Result};
use base64::Engine;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind_addr: String,
    /// Connection string for the `savms_app` role (RLS applies).
    pub database_url: String,
    /// Connection string for the schema owner, used only to run migrations.
    pub migration_database_url: Option<String>,
    /// Public URL of the web app, used in email links.
    pub app_url: String,
    pub cookie_secure: bool,
    /// 32-byte key for encrypting MFA secrets (base64).
    pub encryption_key: [u8; 32],
    pub email: EmailConfig,
}

#[derive(Clone, Debug)]
pub struct EmailConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    /// `starttls` (Gmail) or `none` (local mail catcher).
    pub tls: SmtpTls,
    pub from: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmtpTls {
    StartTls,
    None,
}

fn var(name: &str) -> Result<String> {
    std::env::var(name).with_context(|| format!("missing environment variable {name}"))
}

fn var_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let key_b64 = var("ENCRYPTION_KEY")?;
        let key = base64::engine::general_purpose::STANDARD
            .decode(key_b64.trim())
            .context("ENCRYPTION_KEY must be base64")?;
        let encryption_key: [u8; 32] = key
            .try_into()
            .map_err(|_| anyhow!("ENCRYPTION_KEY must decode to exactly 32 bytes"))?;

        let tls = match var_or("SMTP_TLS", "none").as_str() {
            "starttls" => SmtpTls::StartTls,
            "none" => SmtpTls::None,
            other => bail!("SMTP_TLS must be 'starttls' or 'none', got '{other}'"),
        };

        Ok(Self {
            bind_addr: var_or("BIND_ADDR", "0.0.0.0:8080"),
            database_url: var("DATABASE_URL")?,
            migration_database_url: std::env::var("MIGRATION_DATABASE_URL").ok(),
            app_url: var_or("APP_URL", "http://localhost:3000"),
            cookie_secure: var_or("COOKIE_SECURE", "false") == "true",
            encryption_key,
            email: EmailConfig {
                host: var_or("SMTP_HOST", "localhost"),
                port: var_or("SMTP_PORT", "1025").parse().context("SMTP_PORT")?,
                username: std::env::var("SMTP_USERNAME")
                    .ok()
                    .filter(|s| !s.is_empty()),
                password: std::env::var("SMTP_PASSWORD")
                    .ok()
                    .filter(|s| !s.is_empty()),
                tls,
                from: var_or("EMAIL_FROM", "SAVMS <no-reply@savms.local>"),
            },
        })
    }

    /// Configuration for tests.
    pub fn for_tests() -> Self {
        Self {
            bind_addr: "127.0.0.1:0".into(),
            database_url: String::new(),
            migration_database_url: None,
            app_url: "http://localhost:3000".into(),
            cookie_secure: false,
            encryption_key: [7u8; 32],
            email: EmailConfig {
                host: "localhost".into(),
                port: 1025,
                username: None,
                password: None,
                tls: SmtpTls::None,
                from: "SAVMS <no-reply@savms.local>".into(),
            },
        }
    }
}
