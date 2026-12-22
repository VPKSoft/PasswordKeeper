-- Grows with every change to who has access, so that two people changing it at the same time is noticed. needs_new_key
-- tells the app of a manager that someone who knows the current key has lost their access.
ALTER TABLE password_keeper.vault_directories
ADD COLUMN access_revision BIGINT NOT NULL DEFAULT 0,
ADD COLUMN needs_new_key BOOLEAN NOT NULL DEFAULT FALSE;

-- A group created by the admin has no key before the app of one of its managers creates it. The version is then 0. What
-- a group has allowed must stay known, so that the changes of its members can be checked, and a deleted group is kept
ALTER TABLE password_keeper.user_groups
ALTER COLUMN current_key_version SET DEFAULT 0,
ADD COLUMN access_revision BIGINT NOT NULL DEFAULT 0,
ADD COLUMN needs_new_key BOOLEAN NOT NULL DEFAULT FALSE,
ADD COLUMN deleted_at TIMESTAMPTZ,
DROP CONSTRAINT user_groups_group_name_key;

CREATE UNIQUE INDEX ux_user_groups_group_name ON password_keeper.user_groups (group_name) WHERE deleted_at IS NULL;

CREATE INDEX ix_group_members_user_id ON password_keeper.group_members (user_id);

-- The members of each version of a group's key, signed by its managers. The app trusts only these. group_members has
-- those the server lets in, and someone who is only there is waiting for a manager's approval
CREATE TABLE password_keeper.group_memberships (
    group_id UUID NOT NULL REFERENCES password_keeper.user_groups (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    user_id UUID NOT NULL REFERENCES password_keeper.users (id) ON DELETE CASCADE,
    is_manager BOOLEAN NOT NULL,
    signed_by_key_id UUID NOT NULL REFERENCES password_keeper.user_keys (id),
    signature BYTEA NOT NULL,
    PRIMARY KEY (group_id, key_version, user_id)
);

CREATE INDEX ix_group_memberships_user_id ON password_keeper.group_memberships (user_id);

-- Who created each version of the key of a shared directory. The permissions of the version start from them
CREATE TABLE password_keeper.directory_key_versions (
    directory_id UUID NOT NULL REFERENCES password_keeper.vault_directories (id) ON DELETE CASCADE,
    key_version INTEGER NOT NULL,
    created_by_key_id UUID NOT NULL REFERENCES password_keeper.user_keys (id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (directory_id, key_version)
);

-- The permissions of the earlier versions are kept too, as they tell who was allowed to save the older entries
ALTER TABLE password_keeper.directory_permissions
ADD COLUMN group_key_version INTEGER,
ADD CHECK (num_nonnulls(group_id, group_key_version) IN (0, 2)),
DROP CONSTRAINT directory_permissions_directory_id_user_id_group_id_key,
ADD CONSTRAINT directory_permissions_recipient_key
UNIQUE NULLS NOT DISTINCT (directory_id, directory_key_version, user_id, group_id);

CREATE INDEX ix_directory_permissions_user_id ON password_keeper.directory_permissions (user_id);

CREATE INDEX ix_directory_permissions_group_id ON password_keeper.directory_permissions (group_id);

GRANT SELECT, INSERT, UPDATE, DELETE
ON password_keeper.group_memberships, password_keeper.directory_key_versions
TO password_keeper_app;
