use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    pub organization: String,
    pub client_token: String,
    pub site: String,
    pub service: String,
    pub env: String,
    pub session_sample_rate: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            organization: String::new(),
            client_token: String::new(),
            site: String::new(),
            service: "bochi-ai".into(),
            env: "production".into(),
            session_sample_rate: 100,
        }
    }
}

#[derive(Debug, Error)]
#[error("invalid browser RUM configuration")]
pub struct SettingsError;

fn is_identifier(value: &str, limit: usize) -> bool {
    (1..=limit).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
fn is_name(v: &str) -> bool {
    (1..=64).contains(&v.len())
        && v.bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && v.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'.' | b'_')
        })
}
fn is_site(site: &str) -> bool {
    if site.is_empty() {
        return true;
    }
    if !site.is_ascii() || site.len() > 255 {
        return false;
    }
    let host = match site.split_once(':') {
        Some((host, port))
            if (1..=5).contains(&port.len())
                && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok() =>
        {
            host
        }
        Some(_) => return false,
        None => site,
    };
    host.split('.').all(|s| {
        !s.is_empty()
            && s.len() <= 63
            && s.as_bytes()[0].is_ascii_alphanumeric()
            && s.as_bytes()[s.len() - 1].is_ascii_alphanumeric()
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

impl Settings {
    pub fn validate(&self) -> Result<(), SettingsError> {
        if self.session_sample_rate > 100
            || !is_site(&self.site)
            || !is_name(&self.service)
            || !is_name(&self.env)
            || ((self.enabled || !self.organization.is_empty())
                && !is_identifier(&self.organization, 64))
            || ((self.enabled || !self.client_token.is_empty())
                && !is_identifier(&self.client_token, 128))
        {
            return Err(SettingsError);
        }
        Ok(())
    }
}
