set dotenv-load

dev:
    docker compose up -d
    cargo run -p brb-api

dev-watch:
    docker compose up -d
    cargo watch -x "run -p brb-api"

docker:
    docker compose up -d

postgres:
    docker compose up -d postgres

pgweb:
    docker compose up -d pgweb

api:
    cargo run -p brb-api

cli *args:
    cargo run -p brb-cli -- {{args}}

stop:
    docker compose down

reset-db:
    docker compose down -v
    docker compose up -d postgres pgweb

fmt:
    cargo fmt --all

check:
    cargo check --workspace

lint:
    cargo clippy --workspace --all-targets -- -D warnings

test:
    cargo test --workspace

verify: fmt check lint test
