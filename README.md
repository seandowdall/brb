# BRB

Open-source subscription infrastructure with portable entitlement data, self-hosting, and first-class SDKs.

## License

This core repository is MIT licensed. Future enterprise features, hosted services, or closed-source components may be distributed under separate terms.

## Structure

```text
crates/core      Domain logic: customers, products, entitlements, purchases, transactions, webhooks
crates/api       HTTP API wrapping the core domain and database layer
crates/db        Postgres connection, migrations, and query helpers
crates/cli       Local command-line client for the BRB API
crates/mcp       MCP server placeholder
crates/worker    Async job worker placeholder
apps/web         Dashboard placeholder
apps/docs        Docs placeholder
packages/openapi API contract placeholder
sdks/ios         iOS SDK package
examples/ios     iOS example placeholder
```

## Local Postgres

```sh
docker compose up -d postgres
```

The default API database URL is:

```text
postgres://brb:brb@127.0.0.1:5432/brb
```

## Local Development

The repo includes a root `justfile` as the local development command center.

Install `just` with Homebrew:

```sh
brew install just
```

Or with Cargo:

```sh
cargo install just
```

Start Postgres, pgweb, and the API:

```sh
just dev
```

Useful commands:

```sh
just docker      # start Docker services
just pgweb       # start pgweb
just api         # run the Axum API
just cli --help  # run the BRB CLI
just verify      # fmt, check, clippy, test
just stop        # stop Docker services
```

For automatic API restarts, install `cargo-watch` and run:

```sh
cargo install cargo-watch
just dev-watch
```

## API

```sh
GITHUB_CLIENT_ID=... \
GITHUB_CLIENT_SECRET=... \
cargo run -p brb-api
```

Set your GitHub OAuth app callback URL to:

```text
http://127.0.0.1:3000/auth/github/callback
```

Override it with `GITHUB_REDIRECT_URI` if you bind the API somewhere else.
See [.env.example](.env.example) for the local environment shape. Do not commit real GitHub client secrets.

Health check:

```sh
curl http://127.0.0.1:3000/health
```

## CLI

```sh
cargo run -p brb-cli -- help
```

Login through GitHub:

```sh
cargo run -p brb-cli -- login
```

The CLI prints a GitHub authorization URL, waits for the browser callback to complete, then stores the BRB session token in the OS config directory under `brb/config.json`.

Current user:

```sh
cargo run -p brb-cli -- whoami
```
