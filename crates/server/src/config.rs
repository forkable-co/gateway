//! Process configuration, entirely from the environment (12-factor; Docker-friendly).

use serde::Deserialize;

/// One product reachable from this deployment, as it appears in the app switcher.
#[derive(Clone, Deserialize)]
pub struct App {
    /// Product key, matching the org's entitlements, e.g. "grid0".
    pub key: String,
    /// Display name in the switcher.
    pub name: String,
    /// Where the browser reaches this app, e.g. "https://grid.acme.app". The gateway
    /// loads it in an iframe via `{url}/enter?token=…`, so the app must validate the
    /// Keycloak token against the realm's JWKS.
    pub url: String,
}

/// OIDC client settings for the gateway's sign-in against Keycloak.
pub struct Oidc {
    /// The realm issuer, e.g. "https://id.acme.app/realms/forkable". Browser-reachable:
    /// the gateway both redirects the browser here and exchanges the code here, and it
    /// must equal the token `iss`. `/.well-known/openid-configuration` is read from it.
    pub issuer: String,
    /// The public OIDC client id (the realm's `suite` client; PKCE, no secret).
    pub client_id: String,
    /// This gateway's callback URL, e.g. "https://suite.acme.app/auth/callback".
    pub redirect_url: String,
}

/// Server configuration.
pub struct Config {
    pub bind_addr: String,
    pub oidc: Oidc,
    /// The products this deployment offers. The switcher shows the intersection of
    /// these and the signed-in org's entitlements.
    pub apps: Vec<App>,
    /// Mark the session cookie `Secure` (set in production behind HTTPS).
    pub secure_cookies: bool,
    /// id0's in-cluster base URL (server-to-server), e.g. `http://id0:8099`. When set,
    /// the gateway serves the admin UI (`/admin`) and proxies its calls to id0.
    pub id0_url: Option<String>,
    /// The realm role a caller must hold to use the admin UI.
    pub admin_role: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let req = |k: &str| -> anyhow::Result<String> {
            std::env::var(k).map_err(|_| anyhow::anyhow!("{k} must be set"))
        };
        let apps_json = std::env::var("GATEWAY_APPS")
            .map_err(|_| anyhow::anyhow!("GATEWAY_APPS must be set (JSON array of {{key,name,url}})"))?;
        let apps: Vec<App> = serde_json::from_str(&apps_json)
            .map_err(|e| anyhow::anyhow!("GATEWAY_APPS is not a valid JSON array of apps: {e}"))?;
        anyhow::ensure!(!apps.is_empty(), "GATEWAY_APPS must list at least one app");

        Ok(Self {
            bind_addr: std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8099".to_string()),
            oidc: Oidc {
                issuer: req("OIDC_ISSUER")?.trim_end_matches('/').to_string(),
                client_id: std::env::var("OIDC_CLIENT_ID").unwrap_or_else(|_| "suite".to_string()),
                redirect_url: req("OIDC_REDIRECT_URL")?,
            },
            apps,
            secure_cookies: std::env::var("SECURE_COOKIES")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            id0_url: std::env::var("ID0_URL")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|s| s.trim_end_matches('/').to_string()),
            admin_role: std::env::var("ID0_ADMIN_ROLE").unwrap_or_else(|_| "suite-admin".to_string()),
        })
    }
}
