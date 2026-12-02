//! Email templates (en/fr/pt) and SMTP delivery (Gmail in development, or a local mail catcher).

use anyhow::{Context, Result};
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message as Mail, Tokio1Executor};
use serde::{Deserialize, Serialize};

use crate::config::{EmailConfig, SmtpTls};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailMessage {
    pub to: String,
    pub locale: String,
    pub template: Template,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
pub enum Template {
    Invitation {
        tenant_name: String,
        inviter_name: String,
        link: String,
    },
    PasswordReset {
        link: String,
    },
}

pub struct Rendered {
    pub subject: String,
    pub html: String,
    pub text: String,
}

/// Standalone HTML templates in `templates/email/{name}.{locale}.html`, embedded at compile
/// time. Each file is a complete document; `{{var}}` placeholders are filled with HTML-escaped
/// values and the subject is taken from the `<title>` element.
fn template_source(name: &str, locale: &str) -> &'static str {
    match (name, locale) {
        ("invitation", "fr") => include_str!("../templates/email/invitation.fr.html"),
        ("invitation", "pt") => include_str!("../templates/email/invitation.pt.html"),
        ("invitation", _) => include_str!("../templates/email/invitation.en.html"),
        ("password_reset", "fr") => include_str!("../templates/email/password_reset.fr.html"),
        ("password_reset", "pt") => include_str!("../templates/email/password_reset.pt.html"),
        ("password_reset", _) => include_str!("../templates/email/password_reset.en.html"),
        _ => unreachable!("unknown email template {name}"),
    }
}

fn escape_html(v: &str) -> String {
    v.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn fill(src: &str, vars: &[(&str, &str)]) -> String {
    let mut out = src.to_string();
    for (k, v) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), &escape_html(v));
    }
    out
}

fn unescape_html(v: &str) -> String {
    v.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Plain-text alternative: drop the <head>, turn links and block ends into text, strip tags.
fn to_text(html: &str) -> String {
    let body = html.split_once("<body").map(|(_, b)| b).unwrap_or(html);
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    for c in body.chars() {
        match c {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag.to_lowercase();
                if t.starts_with("/p")
                    || t.starts_with("/h1")
                    || t.starts_with("br")
                    || t.starts_with("/tr")
                {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(c),
            _ => out.push(c),
        }
    }
    let lines: Vec<String> = unescape_html(&out)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    lines.join("\n\n")
}

pub fn render(msg: &EmailMessage) -> Rendered {
    let (name, vars): (&str, Vec<(&str, &str)>) = match &msg.template {
        Template::Invitation {
            tenant_name,
            inviter_name,
            link,
        } => (
            "invitation",
            vec![
                ("tenant_name", tenant_name),
                ("inviter_name", inviter_name),
                ("link", link),
            ],
        ),
        Template::PasswordReset { link } => ("password_reset", vec![("link", link)]),
    };
    let html = fill(template_source(name, &msg.locale), &vars);
    let subject = html
        .split_once("<title>")
        .and_then(|(_, rest)| rest.split_once("</title>"))
        .map(|(t, _)| unescape_html(t.trim()))
        .unwrap_or_else(|| "SAVMS".into());
    let text = to_text(&html);
    Rendered {
        subject,
        html,
        text,
    }
}

pub struct EmailSender {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl EmailSender {
    pub fn new(cfg: &EmailConfig) -> Result<Self> {
        let mut builder = match cfg.tls {
            SmtpTls::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&cfg.host)?,
            SmtpTls::None => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.host),
        }
        .port(cfg.port);
        if let (Some(u), Some(p)) = (&cfg.username, &cfg.password) {
            builder = builder.credentials(Credentials::new(u.clone(), p.clone()));
        }
        Ok(Self {
            transport: builder.build(),
            from: cfg
                .from
                .parse()
                .context("EMAIL_FROM is not a valid mailbox")?,
        })
    }

    pub async fn send(&self, msg: &EmailMessage) -> Result<()> {
        let r = render(msg);
        let mail = Mail::builder()
            .from(self.from.clone())
            .to(msg.to.parse().context("invalid recipient")?)
            .subject(r.subject)
            .multipart(MultiPart::alternative_plain_html(r.text, r.html))?;
        self.transport.send(mail).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_locales_with_escaping() {
        for locale in ["en", "fr", "pt"] {
            let r = render(&EmailMessage {
                to: "a@b.c".into(),
                locale: locale.into(),
                template: Template::Invitation {
                    tenant_name: "Acme <Bank>".into(),
                    inviter_name: "Ada".into(),
                    link: "https://x/invite?token=abc".into(),
                },
            });
            assert!(
                r.html.contains("Acme &lt;Bank&gt;"),
                "{locale}: value not escaped"
            );
            assert!(!r.html.contains("{{"), "{locale}: unfilled placeholder");
            assert!(
                r.subject.contains("Acme <Bank>"),
                "{locale}: subject {}",
                r.subject
            );
            assert!(r.text.contains("https://x/invite?token=abc"), "{locale}");
            assert!(
                !r.text.contains("<a ") && !r.text.contains("</"),
                "{locale}: tags left in text"
            );
        }
    }

    #[test]
    fn password_reset_renders() {
        let r = render(&EmailMessage {
            to: "a@b.c".into(),
            locale: "en".into(),
            template: Template::PasswordReset {
                link: "https://x/reset".into(),
            },
        });
        assert_eq!(r.subject, "Reset your SAVMS password");
        assert!(r.html.starts_with("<!doctype html>"));
    }
}
