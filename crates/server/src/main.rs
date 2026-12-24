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
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use tower_http::services::ServeDir;
use tower_sessions::{MemoryStore, Session, SessionManagerLayer};

use crate::config::Config;
use crate::oidc::{Endpoints, Session as UserSession};

const S_USER: &str = "user";
const S_VERIFIER: &str = "pkce_verifier";
const S_STATE: &str = "oidc_state";

#[derive(Clone)]
struct AppState {
    cfg: Arc<Config>,
    endpoints: Arc<Endpoints>,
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
    let state = AppState { cfg, endpoints };

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/login", get(login))
        .route("/auth/callback", get(callback))
        .route("/logout", post(logout))
        .route("/", get(portal))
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

/// Start sign-in: stash a fresh PKCE verifier + state, then send the browser to
/// Keycloak's authorization endpoint.
async fn login(State(state): State<AppState>, session: Session) -> Response {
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
        return (StatusCode::UNAUTHORIZED, Html(portal::message_page("Sign-in was cancelled or failed."))).into_response();
    }
    let (Some(code), Some(cb_state)) = (q.code, q.state) else {
        return (StatusCode::BAD_REQUEST, Html(portal::message_page("Malformed sign-in response."))).into_response();
    };
    let want_state: Option<String> = session.get(S_STATE).await.unwrap_or(None);
    let verifier: Option<String> = session.get(S_VERIFIER).await.unwrap_or(None);
    let _ = session.remove::<String>(S_STATE).await;
    let _ = session.remove::<String>(S_VERIFIER).await;
    if want_state.as_deref() != Some(cb_state.as_str()) {
        return (StatusCode::BAD_REQUEST, Html(portal::message_page("Sign-in state mismatch — please try again."))).into_response();
    }
    let Some(verifier) = verifier else {
        return (StatusCode::BAD_REQUEST, Html(portal::message_page("Sign-in expired — please try again."))).into_response();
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
            Redirect::to("/").into_response()
        }
        Err(e) => {
            tracing::warn!("OIDC token exchange failed: {e:#}");
            (StatusCode::BAD_GATEWAY, Html(portal::message_page("Could not complete sign-in."))).into_response()
        }
    }
}

async fn logout(State(state): State<AppState>, session: Session) -> Redirect {
    let _ = session.flush().await;
    // End the Keycloak session too, then come back to the gateway root.
    let post_logout = state
        .cfg
        .oidc
        .redirect_url
        .strip_suffix("/auth/callback")
        .unwrap_or("/");
    match oidc::logout_url(&state.endpoints, &state.cfg.oidc.client_id, post_logout) {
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
            Html(portal::message_page(
                "Your organisation isn't entitled to any app in this deployment.",
            )),
        )
            .into_response();
    }
    Html(portal::portal_page(&user, &apps)).into_response()
}
