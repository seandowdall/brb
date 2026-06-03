create table if not exists customers (
    id uuid primary key,
    external_id text not null unique,
    email text,
    created_at timestamptz not null default now()
);

create table if not exists entitlements (
    id uuid primary key,
    key text not null unique,
    description text,
    created_at timestamptz not null default now()
);

create table if not exists products (
    id uuid primary key,
    store text not null,
    store_product_id text not null,
    entitlement_id uuid not null references entitlements(id),
    created_at timestamptz not null default now(),
    unique (store, store_product_id)
);
