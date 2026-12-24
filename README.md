# gateway

The **forkable suite gateway** — one sign-in and the cross-product shell, fronting a
deployment's apps. A customer running a chosen subset of the suite (say care0 +
word0) puts the gateway in front: users sign in once, land in the shell, and move
between the deployed apps via the app switcher — all as the same identity.

Part of [forkable-co](https://github.com/forkable-co). Suite design:
[0-contrib `docs/identity-architecture.md`](https://github.com/forkable-co/0-contrib/blob/main/docs/identity-architecture.md).

## How it works

The browser only talks to the gateway and Keycloak. The gateway:

1. runs the **OIDC authorization-code flow (PKCE)** against **Keycloak** — it
   redirects the browser to Keycloak to sign in, then exchanges the returned code
   for an access token server-side and holds it in the user's gateway session;
2. renders the `@0/ui` **shell** (app switcher + user menu);
3. loads the selected app in an iframe via that app's **`/enter?token=…`** endpoint,
   so the app establishes its own session from the Keycloak token it validates.

The switcher shows the intersection of the deployment's apps (`GATEWAY_APPS`) and the
signed-in org's **entitlements** (from the token) — so an org only sees what it
bought. Sign-out also ends the Keycloak session (RP-initiated logout).

## Stack

Rust backend only (`crates/server`: Axum). No database, no tenant data of its own —
a thin front door. `reqwest` runs the OIDC code exchange; sessions are in-memory
(`tower-sessions`). The shell styles are vendored from `@0/ui` into `assets/`.

## Run it locally

Needs a Keycloak with the `forkable` realm, and (for the iframes) the apps running.

```sh
cp .env.example .env   # OIDC_ISSUER at your Keycloak realm, GATEWAY_APPS at your apps
cargo run -p gateway-server
# open http://localhost:8099
```

## Config (environment)

| Var | Meaning |
|-----|---------|
| `OIDC_ISSUER` | the realm issuer, e.g. `https://id.example.org/realms/forkable` (browser-reachable; equals the token `iss`) |
| `OIDC_CLIENT_ID` | the public OIDC client (default `suite`) |
| `OIDC_REDIRECT_URL` | this gateway's callback, e.g. `https://suite.example.org/auth/callback` |
| `GATEWAY_APPS` | JSON array of `{key,name,url}` — the deployment's apps |
| `ID0_URL` | id0's in-cluster URL; when set, the gateway serves the admin UI at `/admin` (proxying to id0 with the caller's token) |
| `ID0_ADMIN_ROLE` | realm role required for `/admin` (default `suite-admin`) |
| `BIND_ADDR` | default `127.0.0.1:8099` |
| `ASSETS_DIR` | the vendored `@0/ui` styles (default `assets`) |
| `SECURE_COOKIES` | `1` behind HTTPS |

## Deploy

Via the suite umbrella chart, or on its own — see [`RELEASING.md`](RELEASING.md).

MPL-2.0.
