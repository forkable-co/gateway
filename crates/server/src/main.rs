//! forkable suite gateway — one sign-in (OIDC to Keycloak) + the cross-product shell.
//!
//! The browser only ever talks to the gateway and Keycloak. The gateway runs the
//! OIDC authorization-code flow (PKCE) against Keycloak, holds the resulting access
//! token in the user's gateway session, renders the `@0/ui` shell, and loads each
//! deployed app in an iframe via its `/enter?token=…` endpoint (so the app
//! establishes its own session from the Keycloak token it validates). The app
//! switcher shows the intersection of the deployment's apps and the signed-in org's
//! entitlements. See 0-contrib docs/identity-architecture.md.
#![forbid(unsafe_code)]

mod config;
mod oidc;
mod portal;

use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{Method, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{any, get, post};
use serde::Deserialize;
use tower_http::services::ServeDir;
use tower_sessions::{MemoryStore, Session, SessionManagerLayer};

use crate::config::Config;
use crate::oidc::{urlenc, Endpoints, Session as UserSession};

const S_USER: &str = "user";
const S_VERIFIER: &str = "pkce_verifier";
const S_STATE: &str = "oidc_state";
const S_RETURN: &str = "oidc_return";

/// Sanitise a post-login redirect target: only a same-site relative path is allowed,
/// never an absolute or protocol-relative URL, so a crafted `?rd=` cannot turn sign-in
/// into an open redirect. Returns the path only when it is safe.
fn safe_return(rd: &str) -> Option<String> {
    if rd.starts_with('/') && !rd.starts_with("//") && !rd.starts_with("/\\") {
        Some(rd.to_string())
    } else {
        None
    }
}

#[derive(Clone)]
struct AppState {
    cfg: Arc<Config>,
    endpoints: Arc<Endpoints>,
    http: reqwest::Client,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cfg = Arc::new(Config::from_env()?);
    let endpoints = Arc::new(
        Endpoints::discover(&cfg.oidc.issuer)
            .await
            .with_context(|| format!("discovering OIDC endpoints at {}", cfg.oidc.issuer))?,
    );
    tracing::info!(
        "gateway fronting {} app(s); OIDC issuer {} (client {})",
        cfg.apps.len(),
        cfg.oidc.issuer,
        cfg.oidc.client_id,
    );
    let assets_dir = std::env::var("ASSETS_DIR").unwrap_or_else(|_| "assets".to_string());
    let secure = cfg.secure_cookies;
    let bind = cfg.bind_addr.clone();

    let sessions = SessionManagerLayer::new(MemoryStore::default()).with_secure(secure);
    let admin_on = cfg.id0_url.is_some();
    let updates_on = cfg.updater_url.is_some();
    let state = AppState { cfg, endpoints, http: reqwest::Client::new() };

    let mut app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/login", get(login))
        .route("/auth/callback", get(callback))
        .route("/logout", post(logout))
        .route("/account/locale", post(set_locale))
        .route("/", get(portal));
    if admin_on {
        tracing::info!("admin UI enabled at /admin (proxying to id0)");
        app = app
            .route("/admin", get(admin_page))
            .route("/admin/api/{*path}", any(admin_api));
        if updates_on {
            tracing::info!("updates UI enabled at /admin/updates (proxying to updater)");
            app = app
                .route("/admin/updates", get(updates_page))
                .route("/admin/updates/api/{*path}", any(updates_api));
        }
    }
    let app = app
        .nest_service("/assets", ServeDir::new(assets_dir))
        .layer(sessions)
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .with_context(|| format!("binding {bind}"))?;
    tracing::info!("gateway-server listening on http://{bind}");
    axum::serve(listener, app).await.context("server error")?;
    Ok(())
}

#[derive(Deserialize)]
struct LoginQuery {
    /// Where to send the browser after a successful sign-in (a same-site relative path).
    rd: Option<String>,
}

/// Start sign-in: stash a fresh PKCE verifier + state (and any return target), then
/// send the browser to Keycloak's authorization endpoint.
async fn login(
    State(state): State<AppState>,
    session: Session,
    Query(q): Query<LoginQuery>,
) -> Response {
    let start = oidc::begin(
        &state.endpoints,
        &state.cfg.oidc.client_id,
        &state.cfg.oidc.redirect_url,
    );
    if session.insert(S_VERIFIER, &start.verifier).await.is_err()
        || session.insert(S_STATE, &start.state).await.is_err()
    {
        return (StatusCode::INTERNAL_SERVER_ERROR, "session error").into_response();
    }
    match q.rd.as_deref().and_then(safe_return) {
        Some(rd) => {
            let _ = session.insert(S_RETURN, rd).await;
        }
        None => {
            let _ = session.remove::<String>(S_RETURN).await;
        }
    }
    Redirect::to(&start.url).into_response()
}

#[derive(Deserialize)]
struct Callback {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

/// The OIDC redirect back: verify state, exchange the code, store the session.
async fn callback(
    State(state): State<AppState>,
    session: Session,
    Query(q): Query<Callback>,
) -> Response {
    if let Some(err) = q.error {
        tracing::warn!("OIDC error from Keycloak: {err}");
        return (StatusCode::UNAUTHORIZED, Html(portal::message_page(&state.cfg.brand, "Sign-in was cancelled or failed."))).into_response();
    }
    let (Some(code), Some(cb_state)) = (q.code, q.state) else {
        return (StatusCode::BAD_REQUEST, Html(portal::message_page(&state.cfg.brand, "Malformed sign-in response."))).into_response();
    };
    let want_state: Option<String> = session.get(S_STATE).await.unwrap_or(None);
    let verifier: Option<String> = session.get(S_VERIFIER).await.unwrap_or(None);
    let _ = session.remove::<String>(S_STATE).await;
    let _ = session.remove::<String>(S_VERIFIER).await;
    if want_state.as_deref() != Some(cb_state.as_str()) {
        return (StatusCode::BAD_REQUEST, Html(portal::message_page(&state.cfg.brand, "Sign-in state mismatch — please try again."))).into_response();
    }
    let Some(verifier) = verifier else {
        return (StatusCode::BAD_REQUEST, Html(portal::message_page(&state.cfg.brand, "Sign-in expired — please try again."))).into_response();
    };

    match oidc::exchange(
        &state.endpoints,
        &state.cfg.oidc.client_id,
        &state.cfg.oidc.redirect_url,
        &code,
        &verifier,
    )
    .await
    {
        Ok(user) => {
            if session.insert(S_USER, &user).await.is_err() {
                return (StatusCode::INTERNAL_SERVER_ERROR, "session error").into_response();
            }
            // Return to the page the sign-in started from, re-validated on the way out.
            let rd: Option<String> = session.get(S_RETURN).await.unwrap_or(None);
            let _ = session.remove::<String>(S_RETURN).await;
            let dest = rd
                .as_deref()
                .and_then(safe_return)
                .unwrap_or_else(|| "/".to_string());
            Redirect::to(&dest).into_response()
        }
        Err(e) => {
            tracing::warn!("OIDC token exchange failed: {e:#}");
            (StatusCode::BAD_GATEWAY, Html(portal::message_page(&state.cfg.brand, "Could not complete sign-in."))).into_response()
        }
    }
}

async fn logout(State(state): State<AppState>, session: Session) -> Redirect {
    // Read the id_token before clearing the session, so logout can hand it to Keycloak
    // as id_token_hint (which skips Keycloak's unbranded logout-confirmation page).
    let id_token = session
        .get::<UserSession>(S_USER)
        .await
        .ok()
        .flatten()
        .map(|u| u.id_token)
        .unwrap_or_default();
    let _ = session.flush().await;
    // End the Keycloak session too, then come back to the gateway root.
    let post_logout = state
        .cfg
        .oidc
        .redirect_url
        .strip_suffix("/auth/callback")
        .unwrap_or("/");
    match oidc::logout_url(
        &state.endpoints,
        &state.cfg.oidc.client_id,
        post_logout,
        Some(id_token.as_str()).filter(|t| !t.is_empty()),
    ) {
        Some(url) => Redirect::to(&url),
        None => Redirect::to("/"),
    }
}

async fn portal(State(state): State<AppState>, session: Session) -> Response {
    let Some(user): Option<UserSession> = session.get(S_USER).await.unwrap_or(None) else {
        // Not signed in: kick off the OIDC flow.
        return Redirect::to("/login").into_response();
    };
    // Show only the deployment's apps the org is entitled to.
    let apps: Vec<&config::App> = state
        .cfg
        .apps
        .iter()
        .filter(|a| user.products.iter().any(|p| p == &a.key))
        .collect();
    if apps.is_empty() {
        return (
            StatusCode::FORBIDDEN,
            Html(portal::message_page(&state.cfg.brand, 
                "Your organisation isn't entitled to any app in this deployment.",
            )),
        )
            .into_response();
    }
    // The admin console is reachable only when id0 is wired in and the caller holds
    // the suite-admin role — surface the entry in the shell only then.
    let is_admin =
        state.cfg.id0_url.is_some() && user.roles.iter().any(|r| r == &state.cfg.admin_role);
    // The account-menu language picker lists the install's locales, but only when id0
    // is wired in (that's what persists the choice via /account/locale).
    let locales: &[String] = if state.cfg.id0_url.is_some() { &state.cfg.suite_locales } else { &[] };
    Html(portal::portal_page(&state.cfg.brand, &user, &apps, is_admin, locales)).into_response()
}

#[derive(serde::Deserialize)]
struct SetLocale {
    locale: String,
}

/// `POST /account/locale` — set the signed-in user's suite-wide language via id0
/// (which writes their Keycloak `suiteLocale` attribute → the `locale` token claim).
/// The browser then re-auths so the fresh token carries it and every app follows.
async fn set_locale(
    State(state): State<AppState>,
    session: Session,
    axum::Json(body): axum::Json<SetLocale>,
) -> Response {
    let Some(user): Option<UserSession> = session.get(S_USER).await.unwrap_or(None) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(id0) = state.cfg.id0_url.as_deref() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let resp = state
        .http
        .put(format!("{id0}/v1/me/locale"))
        .bearer_auth(&user.token)
        .json(&serde_json::json!({ "locale": body.locale }))
        .send()
        .await;
    match resp {
        Ok(r) if r.status().is_success() => StatusCode::NO_CONTENT.into_response(),
        Ok(r) => {
            tracing::warn!("set locale: id0 returned {}", r.status());
            StatusCode::BAD_GATEWAY.into_response()
        }
        Err(e) => {
            tracing::warn!("set locale: id0 request failed: {e}");
            StatusCode::BAD_GATEWAY.into_response()
        }
    }
}

/// The admin UI (suite-admins only). It drives id0 through the `/admin/api/*` proxy.
async fn admin_page(State(state): State<AppState>, session: Session) -> Response {
    match admin_caller(&session, &state.cfg.admin_role, "/admin").await {
        Ok(user) => {
            Html(portal::admin_page(&state.cfg.brand, &user, state.cfg.updater_url.is_some(), &state.cfg.apps))
                .into_response()
        }
        Err(r) => r,
    }
}

/// The updates UI (suite-admins only). Read-only in phase 1: it shows what could move,
/// driving updater through the `/admin/updates/api/*` proxy.
async fn updates_page(State(state): State<AppState>, session: Session) -> Response {
    match admin_caller(&session, &state.cfg.admin_role, "/admin/updates").await {
        Ok(user) => Html(portal::updates_page(&state.cfg.brand, &user)).into_response(),
        Err(r) => r,
    }
}

/// Reverse-proxy `/admin/api/<path>` to `{id0_url}/<path>`, attaching the caller's
/// Keycloak token. id0 enforces the suite-admin role itself; the gateway also gates
/// here so the admin page's calls fail cleanly for non-admins.
async fn admin_api(
    State(state): State<AppState>,
    session: Session,
    method: Method,
    uri: Uri,
    body: Bytes,
) -> Response {
    let user = match admin_caller(&session, &state.cfg.admin_role, "/admin").await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Some(base) = state.cfg.id0_url.as_deref() else {
        return (StatusCode::NOT_FOUND, "admin not configured").into_response();
    };
    proxy_to(&state, &user.token, base, "/admin/api", &uri, method, body, "identity service").await
}

/// Reverse-proxy `/admin/updates/api/<path>` to `{updater_url}/<path>`. Same pattern +
/// same suite-admin gate as `admin_api`; updater enforces the role itself too.
async fn updates_api(
    State(state): State<AppState>,
    session: Session,
    method: Method,
    uri: Uri,
    body: Bytes,
) -> Response {
    let user = match admin_caller(&session, &state.cfg.admin_role, "/admin/updates").await {
        Ok(u) => u,
        Err(r) => return r,
    };
    let Some(base) = state.cfg.updater_url.as_deref() else {
        return (StatusCode::NOT_FOUND, "updates not configured").into_response();
    };
    proxy_to(&state, &user.token, base, "/admin/updates/api", &uri, method, body, "update service").await
}

/// Shared reverse proxy for the admin-plane services: forward everything after
/// `strip_prefix` to `base`, carrying the caller's token, and relay the response.
#[allow(clippy::too_many_arguments)]
async fn proxy_to(
    state: &AppState,
    token: &str,
    base: &str,
    strip_prefix: &str,
    uri: &Uri,
    method: Method,
    body: Bytes,
    service: &str,
) -> Response {
    let path = uri.path().strip_prefix(strip_prefix).unwrap_or("");
    let query = uri.query().map(|q| format!("?{q}")).unwrap_or_default();
    let target = format!("{base}{path}{query}");

    let mut rb = state.http.request(method, &target).bearer_auth(token);
    if !body.is_empty() {
        rb = rb.header(header::CONTENT_TYPE, "application/json").body(body);
    }
    match rb.send().await {
        Ok(resp) => {
            let status = StatusCode::from_u16(resp.status().as_u16())
                .unwrap_or(StatusCode::BAD_GATEWAY);
            let ct = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("application/json")
                .to_string();
            let bytes = resp.bytes().await.unwrap_or_default();
            ([(header::CONTENT_TYPE, ct)], (status, bytes)).into_response()
        }
        Err(e) => {
            tracing::warn!("admin proxy to {service} failed: {e}");
            (StatusCode::BAD_GATEWAY, format!("{service} unreachable")).into_response()
        }
    }
}

/// Require a signed-in caller holding the admin role; otherwise an error response
/// (redirect to sign-in when not signed in, 403 when signed in without the role).
/// id0 also enforces the role on every call — this is defence in depth + clean UX.
async fn admin_caller(
    session: &Session,
    admin_role: &str,
    return_to: &str,
) -> Result<UserSession, Response> {
    let Some(user): Option<UserSession> = session.get(S_USER).await.unwrap_or(None) else {
        let login = match safe_return(return_to) {
            Some(rd) => format!("/login?rd={}", urlenc(&rd)),
            None => "/login".to_string(),
        };
        return Err(Redirect::to(&login).into_response());
    };
    if !user.roles.iter().any(|r| r == admin_role) {
        return Err((StatusCode::FORBIDDEN, "admin access required").into_response());
    }
    Ok(user)
}

#[cfg(test)]
mod tests {
    use super::safe_return;

    #[test]
    fn accepts_same_site_relative_paths() {
        assert_eq!(safe_return("/admin").as_deref(), Some("/admin"));
        assert_eq!(safe_return("/").as_deref(), Some("/"));
        assert_eq!(
            safe_return("/admin?tab=orgs").as_deref(),
            Some("/admin?tab=orgs")
        );
    }

    #[test]
    fn rejects_open_redirect_targets() {
        // Absolute URLs, protocol-relative, backslash tricks, and non-rooted paths
        // must never be honoured as a post-login destination.
        for bad in [
            "https://evil.test/",
            "//evil.test/",
            "/\\evil.test",
            "http://evil.test",
            "evil.test",
            "admin",
            "",
        ] {
            assert_eq!(safe_return(bad), None, "{bad:?} should be rejected");
        }
    }
}
