# gateway

The **forkable suite gateway** — one sign-in and the cross-product shell, fronting a
deployment's apps. A customer running a chosen subset of the suite (say care0 +
word0) puts the gateway in front: users sign in once, land in the shell, and move
between the deployed apps via the app switcher — all as the same identity.

Part of [forkable-co](https://github.com/forkable-co). Suite design:
[0-contrib `docs/platform-identity-and-shell.md`](https://github.com/forkable-co/0-contrib/blob/main/docs/platform-identity-and-shell.md).

## How it works

The browser only talks to the gateway. The gateway:

1. signs the user in to **id0** server-side (holding the id0 token in the user's
   gateway session);
2. renders the `@0/ui` **shell** (app switcher + user menu);
3. loads the selected app in an iframe via that app's **`/enter?token=…`** endpoint,
   so the app establishes its own session from the id0 token.

The switcher shows the intersection of the deployment's apps (`GATEWAY_APPS`) and the
signed-in org's **id0 entitlements** — so an org only sees what it bought.

## Stack

Rust backend only (`crates/server`: Axum). No database, no tenant data of its own —
a thin front door. `reqwest` calls id0; sessions are in-memory (`tower-sessions`).
The shell styles are vendored from `@0/ui` into `assets/`.

## Run it locally

Needs id0 + at least one id0-client app (grid0/word0) already running.

```sh
cp .env.example .env   # points ID0_URL at id0 and GATEWAY_APPS at your apps
cargo run -p gateway-server
# open http://localhost:8099
```

## Config (environment)

| Var | Meaning |
|-----|---------|
| `ID0_URL` | base URL of the id0 service (server-to-server) |
| `GATEWAY_APPS` | JSON array of `{key,name,url}` — the deployment's apps |
| `BIND_ADDR` | default `127.0.0.1:8099` |
| `ASSETS_DIR` | the vendored `@0/ui` styles (default `assets`) |
| `SECURE_COOKIES` | `1` behind HTTPS |

## Deploy

Via the suite umbrella chart, or on its own — see [`RELEASING.md`](RELEASING.md).

MPL-2.0.
