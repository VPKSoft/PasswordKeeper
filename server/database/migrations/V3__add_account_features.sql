-- The sign-in keys are random 256-bit values, so a plain SHA-256 hash of them can't be guessed
ALTER TABLE password_keeper.user_credentials
ALTER COLUMN auth_key_hash TYPE BYTEA USING decode(auth_key_hash, 'hex'),
ALTER COLUMN recovery_auth_key_hash TYPE BYTEA USING decode(recovery_auth_key_hash, 'hex');

-- Tells if a refresh token that has already been used is used again, which means it was stolen
ALTER TABLE password_keeper.sessions
ADD COLUMN previous_refresh_token_hash BYTEA UNIQUE;

-- The one who accepts such an invitation replaces the current admin
ALTER TABLE password_keeper.invitations
ADD COLUMN grants_admin BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX ix_invitations_user_id ON password_keeper.invitations (user_id);

-- Random values the server creates for itself on the first start
CREATE TABLE password_keeper.server_secrets (
    secret_name TEXT PRIMARY KEY,
    secret_value BYTEA NOT NULL
);

GRANT SELECT, INSERT ON password_keeper.server_secrets TO password_keeper_app;
