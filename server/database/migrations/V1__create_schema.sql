CREATE SCHEMA IF NOT EXISTS password_keeper;

SET search_path TO password_keeper;

CREATE TABLE roles (
    id SMALLINT PRIMARY KEY,
    role_name TEXT NOT NULL UNIQUE
);

INSERT INTO roles (id, role_name)
VALUES
    (1, 'admin'),
    (2, 'manager'),
    (3, 'member');

CREATE TABLE users (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    -- Always lower case, so that names differing only by case can't both exist
    user_name TEXT NOT NULL UNIQUE CHECK (user_name = lower(user_name)),
    display_name TEXT NOT NULL,
    role_id SMALLINT NOT NULL REFERENCES roles (id),
    status TEXT NOT NULL DEFAULT 'invited' CHECK (status IN ('invited', 'active', 'disabled')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Allows only one admin
CREATE UNIQUE INDEX ux_users_single_admin ON users (role_id) WHERE role_id = 1;

CREATE TABLE user_credentials (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    kdf_salt BYTEA NOT NULL,
    kdf_memory_kib INTEGER NOT NULL,
    kdf_iterations INTEGER NOT NULL,
    kdf_parallelism INTEGER NOT NULL,
    auth_key_hash TEXT NOT NULL,
    -- The admin has no vault, so no user key either
    wrapped_user_key BYTEA,
    recovery_wrapped_user_key BYTEA,
    recovery_auth_key_hash TEXT,
    totp_secret_protected BYTEA,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE user_keys (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    kem_public_key BYTEA NOT NULL,
    signing_public_key BYTEA NOT NULL,
    wrapped_private_keys BYTEA NOT NULL,
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (user_id, key_version)
);

CREATE TABLE user_groups (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    group_name TEXT NOT NULL UNIQUE,
    current_key_version INTEGER NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE group_members (
    group_id UUID NOT NULL REFERENCES user_groups (id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    is_manager BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (group_id, user_id)
);

CREATE TABLE group_keys (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    group_id UUID NOT NULL REFERENCES user_groups (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    kem_public_key BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (group_id, key_version)
);

-- The private key of a group, wrapped separately for each member
CREATE TABLE group_key_shares (
    group_key_id UUID NOT NULL REFERENCES group_keys (id) ON DELETE CASCADE,
    user_key_id UUID NOT NULL REFERENCES user_keys (id) ON DELETE CASCADE,
    wrapped_private_key BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    PRIMARY KEY (group_key_id, user_key_id)
);

CREATE TABLE vault_directories (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    -- Set for a personal directory, NULL for a shared one
    owner_user_id UUID REFERENCES users (id) ON DELETE CASCADE,
    current_key_version INTEGER NOT NULL DEFAULT 1,
    encrypted_properties BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    revision BIGINT NOT NULL DEFAULT 1,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX ix_vault_directories_owner_user_id ON vault_directories (owner_user_id);

CREATE TABLE directory_permissions (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    directory_id UUID NOT NULL REFERENCES vault_directories (id) ON DELETE CASCADE,
    user_id UUID REFERENCES users (id) ON DELETE CASCADE,
    group_id UUID REFERENCES user_groups (id) ON DELETE CASCADE,
    directory_key_version INTEGER NOT NULL,
    permission TEXT NOT NULL CHECK (permission IN ('read', 'write', 'manage')),
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (num_nonnulls(user_id, group_id) = 1),
    UNIQUE NULLS NOT DISTINCT (directory_id, user_id, group_id)
);

-- The key of a directory, wrapped separately for each user or group
CREATE TABLE directory_key_shares (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    directory_id UUID NOT NULL REFERENCES vault_directories (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    user_key_id UUID REFERENCES user_keys (id) ON DELETE CASCADE,
    group_key_id UUID REFERENCES group_keys (id) ON DELETE CASCADE,
    wrapped_directory_key BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    CHECK (num_nonnulls(user_key_id, group_key_id) = 1),
    UNIQUE NULLS NOT DISTINCT (directory_id, key_version, user_key_id, group_key_id)
);

CREATE TABLE entries (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    directory_id UUID NOT NULL REFERENCES vault_directories (id) ON DELETE CASCADE,
    directory_key_version INTEGER NOT NULL,
    revision BIGINT NOT NULL DEFAULT 1,
    wrapped_entry_key BYTEA NOT NULL,
    encrypted_content BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    deleted_at TIMESTAMPTZ
);

CREATE INDEX ix_entries_directory_id ON entries (directory_id, updated_at);

CREATE TABLE entry_revisions (
    entry_id UUID NOT NULL REFERENCES entries (id) ON DELETE CASCADE,
    revision BIGINT NOT NULL,
    directory_key_version INTEGER NOT NULL,
    wrapped_entry_key BYTEA NOT NULL,
    encrypted_content BYTEA NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES user_keys (id),
    signature BYTEA NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (entry_id, revision)
);

CREATE TABLE user_settings (
    user_id UUID PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
    encrypted_settings BYTEA NOT NULL,
    revision BIGINT NOT NULL DEFAULT 1,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE invitations (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ
);

CREATE TABLE sessions (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    access_token_hash BYTEA NOT NULL UNIQUE,
    refresh_token_hash BYTEA NOT NULL UNIQUE,
    device_name TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    access_expires_at TIMESTAMPTZ NOT NULL,
    refresh_expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX ix_sessions_user_id ON sessions (user_id);

CREATE TABLE audit_log (
    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    occurred_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    actor_user_id UUID,
    event_type TEXT NOT NULL,
    target_type TEXT,
    target_id UUID,
    details JSONB NOT NULL DEFAULT '{}'
);
