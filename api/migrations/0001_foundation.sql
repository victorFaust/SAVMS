-- Phase 0 foundation schema.
-- Tables are owned by the migration role. The application connects as `savms_app`
-- (not the owner, not a superuser) so row-level security applies to it.

create extension if not exists citext;

do $$
begin
    if not exists (select from pg_roles where rolname = 'savms_app') then
        -- Test databases only; in docker-compose the role is created with a password by the init script.
        create role savms_app nologin;
    end if;
end $$;

-- Tenant context helpers, set per transaction by the API (see src/db.rs).
create function app_tenant_id() returns uuid language sql stable as
$$ select nullif(current_setting('app.tenant_id', true), '')::uuid $$;

create function app_user_id() returns uuid language sql stable as
$$ select nullif(current_setting('app.user_id', true), '')::uuid $$;

-- ---------------------------------------------------------------- global tables

create table tenants (
    id                      uuid primary key,
    name                    text not null,
    slug                    text not null unique,
    status                  text not null default 'trial'
                            check (status in ('trial', 'active', 'grace', 'read_only', 'suspended', 'cancelled')),
    default_locale          text not null default 'en' check (default_locale in ('en', 'fr', 'pt')),
    onboarding_completed_at timestamptz,
    created_at              timestamptz not null default now()
);

create table users (
    id                  uuid primary key,
    email               citext not null unique,
    password_hash       text,
    full_name           text not null,
    locale              text not null default 'en' check (locale in ('en', 'fr', 'pt')),
    status              text not null default 'active' check (status in ('active', 'deactivated')),
    mfa_secret          text,            -- AES-GCM encrypted
    mfa_pending_secret  text,            -- AES-GCM encrypted, during enrolment
    mfa_enabled_at      timestamptz,
    failed_logins       int not null default 0,
    locked_until        timestamptz,
    created_at          timestamptz not null default now(),
    updated_at          timestamptz not null default now()
);

create table mfa_recovery_codes (
    id          uuid primary key,
    user_id     uuid not null references users (id) on delete cascade,
    code_hash   bytea not null,
    used_at     timestamptz
);

create table sessions (
    id            uuid primary key,
    token_hash    bytea not null unique,
    user_id       uuid not null references users (id) on delete cascade,
    tenant_id     uuid references tenants (id),
    mfa_verified  boolean not null,
    created_at    timestamptz not null default now(),
    last_seen_at  timestamptz not null default now(),
    expires_at    timestamptz not null,
    revoked_at    timestamptz
);
create index sessions_user_idx on sessions (user_id) where revoked_at is null;

create table password_resets (
    id          uuid primary key,
    user_id     uuid not null references users (id) on delete cascade,
    token_hash  bytea not null unique,
    expires_at  timestamptz not null,
    used_at     timestamptz,
    created_at  timestamptz not null default now()
);

-- Infrastructure queue, read by the worker across tenants. No RLS by design.
create table outbox (
    id               uuid primary key,
    tenant_id        uuid references tenants (id),
    kind             text not null,
    payload          jsonb not null,
    status           text not null default 'pending' check (status in ('pending', 'sent', 'dead')),
    attempts         int not null default 0,
    next_attempt_at  timestamptz not null default now(),
    last_error       text,
    created_at       timestamptz not null default now(),
    sent_at          timestamptz
);
create index outbox_due_idx on outbox (next_attempt_at) where status = 'pending';

-- ---------------------------------------------------------------- tenant tables

create table sites (
    id          uuid not null,
    tenant_id   uuid not null references tenants (id),
    name        text not null,
    timezone    text not null,
    address     text,
    status      text not null default 'active' check (status in ('active', 'archived')),
    created_at  timestamptz not null default now(),
    primary key (tenant_id, id),
    unique (id)
);

create table departments (
    id          uuid not null,
    tenant_id   uuid not null references tenants (id),
    name        text not null,
    site_id     uuid,
    parent_id   uuid,
    status      text not null default 'active' check (status in ('active', 'archived')),
    created_at  timestamptz not null default now(),
    primary key (tenant_id, id),
    unique (id),
    foreign key (tenant_id, site_id) references sites (tenant_id, id),
    foreign key (tenant_id, parent_id) references departments (tenant_id, id),
    check (parent_id is null or parent_id <> id)
);

create table tenant_memberships (
    tenant_id   uuid not null references tenants (id),
    user_id     uuid not null references users (id),
    status      text not null default 'active' check (status in ('active', 'deactivated')),
    created_at  timestamptz not null default now(),
    primary key (tenant_id, user_id)
);

-- Built-in roles have tenant_id null; custom roles (Phase 4) belong to a tenant.
create table roles (
    id          uuid primary key,
    tenant_id   uuid references tenants (id),
    key         text not null,
    name        text not null,
    privileged  boolean not null default false,  -- requires MFA
    is_builtin  boolean not null default false
);
create unique index roles_key_idx on roles (coalesce(tenant_id, '00000000-0000-0000-0000-000000000000'), key);

create table role_permissions (
    role_id     uuid not null references roles (id) on delete cascade,
    permission  text not null,
    primary key (role_id, permission)
);

create table role_assignments (
    id          uuid primary key,
    tenant_id   uuid not null,
    user_id     uuid not null,
    role_id     uuid not null references roles (id),
    scope_type  text not null check (scope_type in ('tenant', 'site', 'department')),
    scope_id    uuid,
    created_at  timestamptz not null default now(),
    foreign key (tenant_id, user_id) references tenant_memberships (tenant_id, user_id),
    check ((scope_type = 'tenant') = (scope_id is null))
);
create unique index role_assignments_uniq on role_assignments
    (tenant_id, user_id, role_id, scope_type, coalesce(scope_id, '00000000-0000-0000-0000-000000000000'));

create table invitations (
    id          uuid primary key,
    tenant_id   uuid not null references tenants (id),
    email       citext not null,
    role_id     uuid not null references roles (id),
    scope_type  text not null check (scope_type in ('tenant', 'site', 'department')),
    scope_id    uuid,
    token_hash  bytea not null unique,
    invited_by  uuid not null references users (id),
    expires_at  timestamptz not null,
    accepted_at timestamptz,
    created_at  timestamptz not null default now()
);

create table idempotency_keys (
    tenant_id        uuid not null references tenants (id),
    key              text not null,
    request_hash     bytea not null,
    response_status  int not null,
    response_body    jsonb not null,
    created_at       timestamptz not null default now(),
    primary key (tenant_id, key)
);

create table audit_events (
    id              uuid primary key,
    tenant_id       uuid references tenants (id),
    actor_type      text not null,
    actor_id        uuid,
    action          text not null,
    target_type     text,
    target_id       uuid,
    correlation_id  text,
    details         jsonb not null default '{}',
    created_at      timestamptz not null default now()
);
create index audit_events_tenant_idx on audit_events (tenant_id, created_at desc);

-- Audit log is append-only for everyone, including the owner.
create function reject_modification() returns trigger language plpgsql as
$$ begin raise exception '% is append-only', tg_table_name; end $$;

create trigger audit_events_append_only
    before update or delete on audit_events
    for each row execute function reject_modification();

-- Invitation lookup happens before the tenant is known; expose only the tenant id.
create function invitation_tenant(p_token_hash bytea) returns uuid
    language sql stable security definer set search_path = public as
$$ select tenant_id from invitations where token_hash = p_token_hash $$;

-- ---------------------------------------------------------------- row-level security

alter table sites               enable row level security;
alter table departments         enable row level security;
alter table tenant_memberships  enable row level security;
alter table roles               enable row level security;
alter table role_assignments    enable row level security;
alter table invitations         enable row level security;
alter table idempotency_keys    enable row level security;
alter table audit_events        enable row level security;

create policy tenant_isolation on sites            using (tenant_id = app_tenant_id());
create policy tenant_isolation on departments      using (tenant_id = app_tenant_id());
create policy tenant_isolation on invitations      using (tenant_id = app_tenant_id());
create policy tenant_isolation on idempotency_keys using (tenant_id = app_tenant_id());
create policy tenant_isolation on role_assignments using (tenant_id = app_tenant_id());
-- A user may list their own memberships across tenants (tenant switcher).
create policy tenant_isolation on tenant_memberships
    using (tenant_id = app_tenant_id() or user_id = app_user_id());
create policy tenant_isolation on roles
    using (tenant_id is null or tenant_id = app_tenant_id())
    with check (tenant_id = app_tenant_id());
create policy tenant_isolation on audit_events
    using (tenant_id = app_tenant_id())
    with check (tenant_id is null or tenant_id = app_tenant_id());

-- ---------------------------------------------------------------- grants

grant usage on schema public to savms_app;
grant select, insert, update, delete on all tables in schema public to savms_app;
revoke update, delete on audit_events from savms_app;
grant execute on all functions in schema public to savms_app;

-- ---------------------------------------------------------------- built-in roles
-- Must match src/authz.rs (a test checks this).

insert into roles (id, tenant_id, key, name, privileged, is_builtin) values
    ('01937a00-0000-7000-8000-000000000001', null, 'tenant_admin', 'Tenant admin',              true,  true),
    ('01937a00-0000-7000-8000-000000000002', null, 'hr',           'HR / payroll',              true,  true),
    ('01937a00-0000-7000-8000-000000000003', null, 'manager',      'Manager',                   false, true),
    ('01937a00-0000-7000-8000-000000000004', null, 'reception',    'Reception / security',      false, true),
    ('01937a00-0000-7000-8000-000000000005', null, 'employee',     'Employee / contractor',     false, true),
    ('01937a00-0000-7000-8000-000000000006', null, 'auditor',      'Auditor / safety marshal',  false, true);

insert into role_permissions (role_id, permission)
select '01937a00-0000-7000-8000-000000000001'::uuid, p from unnest(array[
    'tenant.settings.manage', 'sites.read', 'sites.manage', 'departments.read', 'departments.manage',
    'users.read', 'users.invite', 'users.deactivate', 'roles.read', 'audit.read']) p
union all
select '01937a00-0000-7000-8000-000000000002'::uuid, p from unnest(array[
    'sites.read', 'departments.read', 'departments.manage', 'users.read', 'users.invite', 'roles.read']) p
union all
select '01937a00-0000-7000-8000-000000000003'::uuid, p from unnest(array[
    'sites.read', 'departments.read', 'users.read']) p
union all
select '01937a00-0000-7000-8000-000000000004'::uuid, p from unnest(array[
    'sites.read']) p
union all
select '01937a00-0000-7000-8000-000000000005'::uuid, p from unnest(array[
    'sites.read']) p
union all
select '01937a00-0000-7000-8000-000000000006'::uuid, p from unnest(array[
    'sites.read', 'departments.read', 'users.read', 'audit.read']) p;
