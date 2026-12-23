//! Server-to-server calls to id0: sign in, mint a token, read the profile +
//! entitlements. The gateway holds the result in the user's gateway session; the
//! browser never talks to id0 directly.

use serde::{Deserialize, Serialize};

/// What the gateway keeps for a signed-in user.
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    /// The id0 token the gateway hands to each app (via `/enter?token=…`).
    pub token: String,
    pub name: String,
    pub email: String,
    pub org: String,
    /// Product keys the org is entitled to.
    pub products: Vec<String>,
}

#[derive(Deserialize)]
struct TokenResp {
    token: String,
}

#[derive(Deserialize)]
struct MeResp {
    org_id: String,
    email: String,
    display_name: String,
    #[serde(default)]
    entitlements: Vec<String>,
}

/// Sign in to id0 and collect the token + profile + entitlements. `Ok(None)` means
/// the credentials were rejected; `Err` means id0 was unreachable or misbehaving.
pub async fn login(id0_url: &str, email: &str, password: &str) -> anyhow::Result<Option<Session>> {
    // A per-login client with a cookie jar, so the id0 session cookie from /login
    // carries to /session/token and /me.
    let client = reqwest::Client::builder().cookie_store(true).build()?;

    let r = client
        .post(format!("{id0_url}/v1/auth/login"))
        .json(&serde_json::json!({ "email": email, "password": password }))
        .send()
        .await?;
    if !r.status().is_success() {
        return Ok(None);
    }

    let token = client
        .post(format!("{id0_url}/v1/session/token"))
        .send()
        .await?
        .error_for_status()?
        .json::<TokenResp>()
        .await?
        .token;

    let me = client
        .get(format!("{id0_url}/v1/auth/me"))
        .send()
        .await?
        .error_for_status()?
        .json::<MeResp>()
        .await?;

    Ok(Some(Session {
        token,
        name: me.display_name,
        email: me.email,
        org: me.org_id,
        products: me.entitlements,
    }))
}
