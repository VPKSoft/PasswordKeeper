#!/usr/bin/env bash
# Generates the EF Core entities from the database. Run after setup.sh when a migration has been added.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

dotnet tool restore
# dotnet-ef can't read projects whose packages haven't been restored
dotnet restore PasswordKeeper.slnx

started="$(mktemp)"
trap 'rm -f "$started"' EXIT

# The connection string is in the user secrets, which are only read in development
ASPNETCORE_ENVIRONMENT=Development dotnet ef dbcontext scaffold \
    'Name=ConnectionStrings:PasswordKeeper' Npgsql.EntityFrameworkCore.PostgreSQL \
    --project src/PasswordKeeper.Data --startup-project src/PasswordKeeper.Server \
    --schema password_keeper --context PasswordKeeperContext --context-dir Context --output-dir Entities \
    --no-onconfiguring --force

# Files that were not written again belong to tables that no longer exist
find src/PasswordKeeper.Data/Entities -name '*.cs' ! -newer "$started" -delete

# EF Core adds a byte order mark, and on Windows CRLF line endings, but the repository uses neither
perl -pi -e 's/^\xEF\xBB\xBF// if $. == 1; s/\r$//; close ARGV if eof' \
    src/PasswordKeeper.Data/Context/*.cs src/PasswordKeeper.Data/Entities/*.cs
