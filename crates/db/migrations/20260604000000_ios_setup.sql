create table if not exists projects (
    id uuid primary key,
    customer_id uuid not null references customers(id),
    key text not null,
    name text not null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    unique (customer_id, key)
);

create table if not exists apps (
    id uuid primary key,
    project_id uuid not null references projects(id),
    platform text not null,
    bundle_id text not null,
    name text not null,
    billing_mode text not null default 'mock',
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    unique (project_id, platform, bundle_id)
);

alter table entitlements
add column if not exists app_id uuid references apps(id);

alter table entitlements
add column if not exists updated_at timestamptz not null default now();

alter table entitlements
drop constraint if exists entitlements_key_key;

create unique index if not exists entitlements_app_id_key_idx
on entitlements (app_id, key);

alter table products
add column if not exists app_id uuid references apps(id);

alter table products
add column if not exists key text;

alter table products
add column if not exists billing_provider text not null default 'mock';

alter table products
add column if not exists apple_product_id text;

alter table products
add column if not exists period text;

alter table products
add column if not exists updated_at timestamptz not null default now();

create unique index if not exists products_app_id_key_idx
on products (app_id, key);

create table if not exists offerings (
    id uuid primary key,
    app_id uuid not null references apps(id),
    key text not null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    unique (app_id, key)
);

create table if not exists offering_products (
    offering_id uuid not null references offerings(id),
    product_id uuid not null references products(id),
    created_at timestamptz not null default now(),
    primary key (offering_id, product_id)
);
