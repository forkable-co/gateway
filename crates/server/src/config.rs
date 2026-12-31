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
    /// Optional brand accent (any CSS colour) for this app's tile in the switcher, so
    /// the apps don't all look alike. Omitted → a built-in colour for known suite
    /// apps, else the neutral surface. Set per deployment in `GATEWAY_APPS`.
    #[serde(default)]
    pub accent: Option<String>,
}

impl App {
    /// The tile accent: the explicit `accent`, else a built-in brand colour for the
    /// known suite apps, else a neutral default.
    pub fn accent(&self) -> &str {
        if let Some(a) = &self.accent {
            return a;
        }
        match self.key.as_str() {
            "word0" => "#2563eb", // blue
            "grid0" => "#16a34a", // green
            "pdf0" => "#dc2626",  // red
            "file0" => "#7c3aed", // violet
            "plan0" => "#ea580c", // orange
            "type0" => "#0891b2", // cyan
            _ => "#64748b",       // slate (neutral fallback)
        }
    }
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
    /// updater's in-cluster base URL, e.g. `http://updater:8097`. When set (and the
    /// admin UI is on), the admin shell gains an **Updates** area (`/admin/updates`)
    /// whose calls proxy to updater. See 0-contrib `docs/app-upgrade-workflow.md`.
    pub updater_url: Option<String>,
    /// The languages this install offers (SUITE_LOCALES, set by the chart from
    /// `global.i18n.locales`). The shell's account-menu language picker lists these;
    /// empty ⇒ no picker (English only). English is always available regardless.
    pub suite_locales: Vec<String>,
    /// The realm role a caller must hold to use the admin UI.
    pub admin_role: String,
    /// The product/brand name shown in the shell header and pages — the small headline
    /// above each app name (e.g. "FORKABLE"). Set per deployment (`GATEWAY_BRAND`) so
    /// operators can white-label the suite for their tenant. Defaults to "Forkable".
    pub brand: String,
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
            updater_url: std::env::var("UPDATER_URL")
                .ok()
                .filter(|s| !s.is_empty())
                .map(|s| s.trim_end_matches('/').to_string()),
            suite_locales: std::env::var("SUITE_LOCALES")
                .unwrap_or_default()
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty() && *s != "en")
                .map(str::to_string)
                .collect(),
            admin_role: std::env::var("ID0_ADMIN_ROLE").unwrap_or_else(|_| "suite-admin".to_string()),
            brand: std::env::var("GATEWAY_BRAND")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "Forkable".to_string()),
        })
    }
}
