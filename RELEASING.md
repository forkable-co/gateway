# Releasing the gateway

Ships a Docker image and Helm chart, versioned on its own semver line
(`vMAJOR.MINOR.PATCH`).

## Cutting a release (maintainers)

Tagging is irreversible — do it from green `main`.

```bash
git tag v0.1.0
git push origin v0.1.0
```

The `release` workflow then builds and pushes `ghcr.io/forkable-co/gateway:0.1.0`
(+`:latest`), pushes the Helm chart to `oci://ghcr.io/forkable-co/charts/gateway`,
and cuts the GitHub release. A PR touching `Dockerfile`/`charts/`/`assets/` builds
the image (without pushing) and lints/packages the chart.

## Deploying

```bash
helm install suite-gateway oci://ghcr.io/forkable-co/charts/gateway --version 0.1.0 \
  --set gateway.id0Url=http://id0:8099 \
  --set-json 'gateway.apps=[
    {"key":"grid0","name":"grid0","url":"https://grid.acme.app"},
    {"key":"word0","name":"word0","url":"https://word.acme.app"}
  ]'
```

Usually you deploy the gateway as part of the **suite umbrella chart** rather than
on its own — see that chart. Each app in `gateway.apps` must be an id0 client
(`ID0_JWKS_JSON` set) and reachable by the browser at its `url`.

## Not yet

- Sessions are in-memory (per-pod): keep `replicaCount: 1` or add sticky sessions.
- The shell styles are vendored from `@0/ui` into `assets/`; a later slice consumes
  `@0/ui` directly.
- Full OIDC authorization-code (today the gateway relays credentials and hands apps
  a token via `/enter`).
