<p align="center">
  <img src=".github/banner.svg" alt="gateway — shell" width="100%">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/shell-64748b?style=flat-square&labelColor=64748b" alt="shell">&nbsp;
  <img src="https://img.shields.io/badge/license-MPL--2.0-2563eb?style=flat-square" alt="MPL-2.0">&nbsp;
  <img src="https://img.shields.io/badge/deploy-self--hosted-16a34a?style=flat-square" alt="self-hosted">&nbsp;
  <img src="https://img.shields.io/badge/stack-Rust%20·%20React-475569?style=flat-square" alt="Rust · React">&nbsp;
  <a href="https://github.com/forkable-co/suite"><img src="https://img.shields.io/badge/%E2%AC%A2%20forkable%20suite-64748b?style=flat-square&labelColor=0b1020" alt="part of the forkable suite"></a>
</p>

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
| `UPDATER_URL` | updater's in-cluster URL; when set (with the admin UI on), adds the **Updates** area at `/admin/updates` (proxying to updater) |
| `ID0_ADMIN_ROLE` | realm role required for `/admin` (default `suite-admin`) |
| `BIND_ADDR` | default `127.0.0.1:8099` |
| `ASSETS_DIR` | the vendored `@0/ui` styles (default `assets`) |
| `SECURE_COOKIES` | `1` behind HTTPS |

## Deploy

Via the suite umbrella chart, or on its own — see [`RELEASING.md`](RELEASING.md).

MPL-2.0.

## Part of the forkable suite

`gateway` is one piece of the **[forkable suite](https://github.com/forkable-co/suite)** — a self-hostable alternative to Microsoft&nbsp;365 / Google&nbsp;Workspace, built for NGOs and the social sector. One sign-in (Keycloak), one content plane (file0), your server.

[suite](https://github.com/forkable-co/suite) · [id0](https://github.com/forkable-co/id0) · [file0](https://github.com/forkable-co/file0) · [word0](https://github.com/forkable-co/word0) · [grid0](https://github.com/forkable-co/grid0) · [pdf0](https://github.com/forkable-co/pdf0) · [plan0](https://github.com/forkable-co/plan0) · [type0](https://github.com/forkable-co/type0)
