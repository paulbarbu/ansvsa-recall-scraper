//! Push notifications via ntfy (https://ntfy.sh, or a self-hosted server).
//!
//! Configuration (environment variables, `.env` is loaded by main):
//! - `NTFY_TOPIC`  (required) topic to publish to; use a long random name on ntfy.sh
//! - `NTFY_URL`    (optional) server base URL, defaults to `https://ntfy.sh`
//! - `NTFY_TOKEN`  (optional) access token, for protected topics / self-hosted servers

use anyhow::{Context, Result};
use reqwest::Client;
use serde::Serialize;
use std::env;

/// Config for publishing; `None` from [`Ntfy::from_env`] means notifications are disabled.
pub struct Ntfy {
    base_url: String,
    topic: String,
    token: Option<String>,
}

/// A single notification. Published as JSON so non-ASCII titles (ă, ș, ț, –) survive intact.
#[derive(Serialize)]
pub struct Message<'a> {
    pub title: &'a str,
    pub message: &'a str,
    /// URL opened when the notification is tapped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click: Option<&'a str>,
    pub tags: &'a [&'a str],
}

#[derive(Serialize)]
struct Payload<'a> {
    topic: &'a str,
    #[serde(flatten)]
    msg: &'a Message<'a>,
}

impl Ntfy {
    pub fn from_env() -> Option<Self> {
        let topic = env::var("NTFY_TOPIC").ok().filter(|t| !t.trim().is_empty())?;
        let base_url = env::var("NTFY_URL")
            .ok()
            .filter(|u| !u.trim().is_empty())
            .unwrap_or_else(|| "https://ntfy.sh".to_string());
        let token = env::var("NTFY_TOKEN").ok().filter(|t| !t.trim().is_empty());

        Some(Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            topic,
            token,
        })
    }

    pub async fn send(&self, client: &Client, msg: &Message<'_>) -> Result<()> {
        let mut req = client.post(&self.base_url).json(&Payload {
            topic: &self.topic,
            msg,
        });
        if let Some(token) = &self.token {
            req = req.bearer_auth(token);
        }

        let resp = req.send().await.context("sending ntfy request")?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            anyhow::bail!("ntfy returned {}: {}", status, body.trim());
        }
        Ok(())
    }
}
