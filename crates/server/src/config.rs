//! Process configuration, entirely from the environment (12-factor; Docker-friendly).

use serde::Deserialize;

/// One product reachable from this deployment, as it appears in the app switcher.
#[derive(Clone, Deserialize)]
pub struct App {
    /// Product key, matching id0 entitlements, e.g. "grid0".
    pub key: String,
    /// Display name in the switcher.
    pub name: String,
    /// Where the browser reaches this app, e.g. "https://grid.acme.app". The gateway
    /// loads it in an iframe via `{url}/enter?token=…`, so the app must be an id0
    /// client (ID0_JWKS_JSON set).
    pub url: String,
}

/// Server configuration.
pub struct Config {
    pub bind_addr: String,
    /// Base URL of the id0 identity service (server-to-server), e.g. "http://id0:8099".
    pub id0_url: String,
    /// The products this deployment offers. The switcher shows the intersection of
    /// these and the signed-in org's entitlements.
    pub apps: Vec<App>,
    /// Mark the session cookie `Secure` (set in production behind HTTPS).
    pub secure_cookies: bool,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let apps_json = std::env::var("GATEWAY_APPS")
            .map_err(|_| anyhow::anyhow!("GATEWAY_APPS must be set (JSON array of {{key,name,url}})"))?;
        let apps: Vec<App> = serde_json::from_str(&apps_json)
            .map_err(|e| anyhow::anyhow!("GATEWAY_APPS is not a valid JSON array of apps: {e}"))?;
        anyhow::ensure!(!apps.is_empty(), "GATEWAY_APPS must list at least one app");

        Ok(Self {
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8099".to_string()),
            id0_url: std::env::var("ID0_URL")
                .map_err(|_| anyhow::anyhow!("ID0_URL must be set (the id0 service base URL)"))?
                .trim_end_matches('/')
                .to_string(),
            apps,
            secure_cookies: std::env::var("SECURE_COOKIES")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
        })
    }
}
