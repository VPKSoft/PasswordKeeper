#!/bin/sh
# Run by the PostgreSQL image when the database is created for the first time.
set -eu
{
    printf "\\\\set database_name password_keeper\n"
    printf "\\\\set owner_password '%s'\n" "$(cat /run/secrets/owner_password)"
    printf "\\\\set app_password '%s'\n" "$(cat /run/secrets/app_password)"
    cat /setup/create_database.psql
} | psql -v ON_ERROR_STOP=1 -q --username "$POSTGRES_USER" --dbname postgres
