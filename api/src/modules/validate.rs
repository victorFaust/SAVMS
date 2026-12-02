//! Input validation shared by modules. The frontend validates too, for usability only.

use crate::error::AppError;

pub const LOCALES: &[&str] = &["en", "fr", "pt"];
pub const MIN_PASSWORD_LEN: usize = 12;

pub fn email(v: &str) -> Result<String, AppError> {
    let v = v.trim().to_lowercase();
    let ok = v.len() <= 254
        && v.split_once('@')
            .is_some_and(|(local, domain)| !local.is_empty() && domain.contains('.'))
        && !v.contains(char::is_whitespace);
    if ok {
        Ok(v)
    } else {
        Err(AppError::unprocessable(
            "invalid_email",
            "enter a valid email address",
        ))
    }
}

pub fn password(v: &str) -> Result<(), AppError> {
    if v.chars().count() < MIN_PASSWORD_LEN || v.len() > 256 {
        return Err(AppError::unprocessable(
            "weak_password",
            format!("password must be at least {MIN_PASSWORD_LEN} characters"),
        ));
    }
    Ok(())
}

pub fn name(field: &'static str, v: &str) -> Result<String, AppError> {
    let v = v.trim();
    if v.is_empty() || v.chars().count() > 200 {
        return Err(AppError::unprocessable(
            "invalid_name",
            format!("{field} must be 1–200 characters"),
        ));
    }
    Ok(v.to_string())
}

pub fn locale(v: &str) -> Result<String, AppError> {
    if LOCALES.contains(&v) {
        Ok(v.to_string())
    } else {
        Err(AppError::unprocessable(
            "invalid_locale",
            "locale must be en, fr or pt",
        ))
    }
}

pub fn timezone(v: &str) -> Result<String, AppError> {
    v.parse::<chrono_tz::Tz>()
        .map(|_| v.to_string())
        .map_err(|_| {
            AppError::unprocessable(
                "invalid_timezone",
                "timezone must be an IANA name, e.g. Africa/Lagos",
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emails() {
        assert_eq!(email(" A@Example.com ").unwrap(), "a@example.com");
        assert!(email("nope").is_err());
        assert!(email("a@b").is_err());
    }

    #[test]
    fn timezones() {
        assert!(timezone("Africa/Lagos").is_ok());
        assert!(timezone("Mars/Base").is_err());
    }
}
