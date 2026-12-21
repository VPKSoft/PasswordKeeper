-- Grows with every change to the entries of the directory. Changing it first also locks the directory, so the numbers
-- become visible in the right order and the app can ask for everything after the latest one it has.
ALTER TABLE password_keeper.vault_directories
ADD COLUMN change_number BIGINT NOT NULL DEFAULT 0;

-- The number the directory got from the latest change to the entry
ALTER TABLE password_keeper.entries
ADD COLUMN change_number BIGINT NOT NULL;

DROP INDEX password_keeper.ix_entries_directory_id;

CREATE UNIQUE INDEX ux_entries_directory_id_change_number
ON password_keeper.entries (directory_id, change_number);
