//! forkable suite gateway — one sign-in (id0) + the cross-product shell.
//!
//! The browser only ever talks to the gateway. The gateway signs in to id0
//! server-side, holds the resulting token in the user's gateway session, renders
//! the `@0/ui` shell, and loads each deployed app in an iframe via its
//! `/enter?token=…` endpoint (so the app establishes its own session from the id0
//! token). The app switcher shows the intersection of the deployment's apps and the
//! signed-in org's entitlements. See 0-contrib docs/platform-identity-and-shell.md.
#![forbid(unsafe_code)]

mod config;
mod id0_client;
mod portal;

use std::sync::Arc;

use anyhow::Context;
use axum::Form;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use tower_http::services::ServeDir;
use tower_sessions::{MemoryStore, Session, SessionManagerLayer};

use crate::config::Config;
use crate::id0_client::Session as UserSession;

const S_USER: &str = "user";

#[derive(Clone)]
struct AppState {
    cfg: Arc<Config>,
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
    tracing::info!(
        "gateway fronting {} app(s) via id0 at {}",
        cfg.apps.len(),
        cfg.id0_url
    );
    let assets_dir = std::env::var("ASSETS_DIR").unwrap_or_else(|_| "assets".to_string());
    let secure = cfg.secure_cookies;
    let bind = cfg.bind_addr.clone();

    let sessions = SessionManagerLayer::new(MemoryStore::default()).with_secure(secure);
    let state = AppState { cfg };

    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/login", get(login_form).post(login_submit))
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

async fn login_form() -> Html<String> {
    Html(portal::login_page(""))
}

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

async fn login_submit(
    State(state): State<AppState>,
    session: Session,
    Form(form): Form<LoginForm>,
) -> Response {
    match id0_client::login(&state.cfg.id0_url, form.email.trim(), &form.password).await {
        Ok(Some(user)) => {
            if session.insert(S_USER, &user).await.is_err() {
                return (StatusCode::INTERNAL_SERVER_ERROR, "session error").into_response();
            }
            Redirect::to("/").into_response()
        }
        Ok(None) => (
            StatusCode::UNAUTHORIZED,
            Html(portal::login_page("Wrong email or password.")),
        )
            .into_response(),
        Err(e) => {
            tracing::warn!("id0 sign-in failed: {e:#}");
            (
                StatusCode::BAD_GATEWAY,
                Html(portal::login_page("Could not reach the identity service.")),
            )
                .into_response()
        }
    }
}

async fn logout(session: Session) -> Redirect {
    let _ = session.flush().await;
    Redirect::to("/login")
}

async fn portal(State(state): State<AppState>, session: Session) -> Response {
    let Some(user): Option<UserSession> = session.get(S_USER).await.unwrap_or(None) else {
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
            Html(portal::login_page(
                "Your organisation isn't entitled to any app in this deployment.",
            )),
        )
            .into_response();
    }
    Html(portal::portal_page(&user, &apps)).into_response()
}
