//! The OIDC authorization-code flow (PKCE) against Keycloak.
//!
//! The browser only ever talks to the gateway and Keycloak. The gateway redirects
//! the browser to Keycloak to sign in, exchanges the returned code for an access
//! token server-side, and keeps that token in the gateway session — it is what the
//! gateway hands each app via `/enter?token=…` (the app verifies it against the
//! realm JWKS). The `suite` client is public, so the exchange uses PKCE, no secret.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What the gateway keeps for a signed-in user: the token it hands each app, plus
/// profile + entitlements for the shell.
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    /// The raw OIDC id_token, kept so sign-out can pass it as `id_token_hint` — this
    /// lets Keycloak skip its unbranded logout-confirmation page.
    #[serde(default)]
    pub id_token: String,
    pub name: String,
    pub email: String,
    pub org: String,
    /// The user's suite-wide language preference (the `locale` token claim), or empty.
    pub locale: String,
    /// Product keys the org is entitled to.
    pub products: Vec<String>,
    /// Realm roles the caller holds (e.g. `suite-admin`), for gating the admin UI.
    pub roles: Vec<String>,
}

/// OIDC endpoints discovered from the issuer at startup.
#[derive(Clone)]
pub struct Endpoints {
    pub authorization: String,
    pub token: String,
    pub end_session: Option<String>,
}

#[derive(Deserialize)]
struct Discovery {
    authorization_endpoint: String,
    token_endpoint: String,
    #[serde(default)]
    end_session_endpoint: Option<String>,
}

impl Endpoints {
    pub async fn discover(issuer: &str) -> anyhow::Result<Self> {
        let url = format!("{issuer}/.well-known/openid-configuration");
        let d: Discovery = reqwest::Client::new()
            .get(&url)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        Ok(Self {
            authorization: d.authorization_endpoint,
            token: d.token_endpoint,
            end_session: d.end_session_endpoint,
        })
    }
}

/// The start of a sign-in: where to send the browser, and the PKCE verifier + state
/// to stash in the session until the callback.
pub struct AuthStart {
    pub url: String,
    pub verifier: String,
    pub state: String,
}

fn rand_b64(n: usize) -> String {
    let mut b = vec![0u8; n];
    rand::thread_rng().fill_bytes(&mut b);
    B64.encode(b)
}

pub fn begin(ep: &Endpoints, client_id: &str, redirect_url: &str) -> AuthStart {
    let verifier = rand_b64(32);
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let state = rand_b64(16);
    let url = format!(
        "{auth}?response_type=code&client_id={cid}&redirect_uri={redir}&scope=openid&state={state}&code_challenge={chal}&code_challenge_method=S256",
        auth = ep.authorization,
        cid = urlenc(client_id),
        redir = urlenc(redirect_url),
        state = urlenc(&state),
        chal = urlenc(&challenge),
    );
    AuthStart { url, verifier, state }
}

/// Keycloak's RP-initiated logout URL, if the realm advertises one — so signing out
/// of the gateway also ends the Keycloak session (otherwise the next sign-in is
/// silent). `post_logout` must be a redirect URI the client allows.
pub fn logout_url(
    ep: &Endpoints,
    client_id: &str,
    post_logout: &str,
    id_token: Option<&str>,
) -> Option<String> {
    ep.end_session.as_ref().map(|end| {
        let mut url = format!(
            "{end}?client_id={}&post_logout_redirect_uri={}",
            urlenc(client_id),
            urlenc(post_logout),
        );
        // With a valid id_token_hint, Keycloak skips its "Do you want to log out?"
        // confirmation page and redirects straight to post_logout — so the user never
        // sees Keycloak's unbranded interstitial, only the branded shell/sign-in page.
        if let Some(t) = id_token.filter(|t| !t.is_empty()) {
            url.push_str("&id_token_hint=");
            url.push_str(&urlenc(t));
        }
        url
    })
}

#[derive(Deserialize)]
struct TokenResp {
    access_token: String,
    #[serde(default)]
    id_token: Option<String>,
}

/// Exchange the authorization code for an access token and project its claims into
/// a gateway Session.
pub async fn exchange(
    ep: &Endpoints,
    client_id: &str,
    redirect_url: &str,
    code: &str,
    verifier: &str,
) -> anyhow::Result<Session> {
    let resp: TokenResp = reqwest::Client::new()
        .post(&ep.token)
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", redirect_url),
            ("code_verifier", verifier),
        ])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let claims = decode_claims(&resp.access_token)?;
    // The caller's org + its entitlements come from the Keycloak Organization claim
    // (one org per user in the suite model; if several, take the first).
    let org = claims.organization.into_values().next();
    Ok(Session {
        token: resp.access_token,
        id_token: resp.id_token.unwrap_or_default(),
        name: claims.name.unwrap_or_default(),
        email: claims.email.unwrap_or_default(),
        org: org.as_ref().map(|o| o.id.clone()).unwrap_or_default(),
        products: org.map(|o| o.entitlements).unwrap_or_default(),
        roles: claims.realm_access.map(|r| r.roles).unwrap_or_default(),
        locale: claims.locale.unwrap_or_default(),
    })
}

#[derive(Deserialize)]
struct Claims {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    locale: Option<String>,
    /// Keycloak Organization membership: `{ "<alias>": { id, entitlements } }`.
    #[serde(default)]
    organization: std::collections::HashMap<String, OrgClaim>,
    #[serde(default)]
    realm_access: Option<RealmAccess>,
}

#[derive(Deserialize)]
struct RealmAccess {
    #[serde(default)]
    roles: Vec<String>,
}

#[derive(Deserialize)]
struct OrgClaim {
    id: String,
    #[serde(default)]
    entitlements: Vec<String>,
}

/// Decode (not verify) the JWT payload. The token came straight from Keycloak over
/// the server-to-server exchange, and each app verifies the signature itself; the
/// gateway only needs the claims for the shell.
fn decode_claims(token: &str) -> anyhow::Result<Claims> {
    let payload = token
        .split('.')
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("malformed token"))?;
    let bytes = B64.decode(payload)?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Minimal percent-encoding for query values (RFC 3986 unreserved kept).
pub(crate) fn urlenc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
