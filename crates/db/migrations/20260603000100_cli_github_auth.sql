create table if not exists cli_oauth_logins (
    state text primary key,
    customer_id uuid references customers(id),
    session_token uuid,
    completed_at timestamptz,
    created_at timestamptz not null default now()
);

create table if not exists sessions (
    token uuid primary key,
    customer_id uuid not null references customers(id),
    created_at timestamptz not null default now()
);
