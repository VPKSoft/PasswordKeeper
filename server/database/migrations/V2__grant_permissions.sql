-- The server signs in as password_keeper_app, which can't change the tables themselves.
-- A migration that adds a table must also grant the permissions to it.
GRANT USAGE ON SCHEMA password_keeper TO password_keeper_app;

GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA password_keeper TO password_keeper_app;

-- The roles are fixed
REVOKE INSERT, UPDATE, DELETE ON password_keeper.roles FROM password_keeper_app;

-- Audit events can be added, but not changed or removed
REVOKE UPDATE, DELETE ON password_keeper.audit_log FROM password_keeper_app;
