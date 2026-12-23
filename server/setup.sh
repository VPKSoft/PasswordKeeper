#!/usr/bin/env bash
# Sets up the PasswordKeeper server and its database.
#
#   ./setup.sh           Creates the database in the PostgreSQL of this computer, updates its tables
#                        with Flyway and stores the connection string in the .NET user secrets,
#                        outside the repository. Run it again to update the tables after getting new
#                        migrations. Each run changes the passwords of the two database users, so
#                        restart the server afterwards.
#   ./setup.sh --test    Also creates the database for the automatic tests.
#   ./setup.sh --docker  Creates the passwords and starts everything with Docker Compose instead.
#   ./setup.sh --docker --network
#                        Also accepts connections from other computers of the local network. This is
#                        remembered for the next time.
#   ./setup.sh --docker --domain passwords.example.com
#                        Also accepts connections from the internet to that address, and gets a
#                        certificate for it. The address is remembered for the next time.
#
# All connections are encrypted (HTTPS).
#
# PGHOST, PGPORT, PGUSER and PGPASSWORD can be used to choose the PostgreSQL server and superuser.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
database="$root/database"
host="${PGHOST:-localhost}"
port="${PGPORT:-5432}"
use_docker=false
use_test=false
use_network=false
domain=

while [ $# -gt 0 ]; do
    case "$1" in
        --docker) use_docker=true ;;
        --test) use_test=true ;;
        --network) use_network=true ;;
        --domain) domain="${2:-}"; shift ;;
        *) echo "Unknown option: $1" >&2; exit 2 ;;
    esac
    shift || { echo "--domain needs an address." >&2; exit 2; }
done

if [ -n "$domain" ] && { ! $use_docker || ! [[ "$domain" =~ ^[A-Za-z0-9.-]+$ ]]; }; then
    echo "Use --domain together with --docker, and give only the name, such as passwords.example.com." >&2
    exit 2
fi

if $use_network && { ! $use_docker || [ -n "$domain" ]; }; then
    echo "Use --network together with --docker, and without --domain." >&2
    exit 2
fi
# These can't have a certificate that other computers trust
if [ -n "$domain" ] && ! [[ "$domain" =~ \.[A-Za-z][A-Za-z0-9-]*$ ]] ||
    [[ "$domain" =~ \.(local|internal|localhost|home\.arpa)$ ]]; then
    echo "$domain isn't an address on the internet. For a local network, use --network instead." >&2
    exit 2
fi

# Only letters and numbers, so the password needs no quoting anywhere
new_password() { od -An -N32 -tx1 /dev/urandom | tr -d ' \n'; }

# Uses the installed Flyway, or downloads it to .tools
get_flyway() {
    if command -v flyway; then return; fi
    local platform line checksum file version flyway
    case "$(uname -s)-$(uname -m)" in
        Linux-x86_64) platform=linux-x64 ;;
        Darwin-arm64) platform=macosx-arm64 ;;
        Darwin-x86_64) platform=macosx-x64 ;;
        *) echo "Install Flyway first: there is no ready package for this computer." >&2; return 1 ;;
    esac
    line="$(grep -- "-$platform\.tar\.gz" "$database/flyway-downloads.txt")"
    checksum="${line%% *}"
    file="${line##* }"
    version="${file#flyway-commandline-}"
    version="${version%-"$platform".tar.gz}"
    flyway="$root/.tools/flyway-$version/flyway"
    if [ ! -x "$flyway" ]; then
        echo "Downloading Flyway $version (about 375 MB)..." >&2
        mkdir -p "$root/.tools"
        curl -fsSL -o "$root/.tools/$file" "https://github.com/flyway/flyway/releases/download/flyway-$version/$file"
        if ! (cd "$root/.tools" && echo "$checksum  $file" | { sha256sum -c - 2>/dev/null || shasum -a 256 -c -; }) >&2; then
            rm "$root/.tools/$file"
            echo "The checksum of the Flyway download is wrong." >&2
            return 1
        fi
        tar -xzf "$root/.tools/$file" -C "$root/.tools"
        rm "$root/.tools/$file"
    fi
    echo "$flyway"
}

# Runs psql as the superuser. On Linux, a new PostgreSQL only lets in the postgres user of the system.
run_psql() {
    if [ -z "${PGHOST:-}${PGUSER:-}${PGPASSWORD:-}" ] && [ "$(uname -s)" = Linux ] && id postgres >/dev/null 2>&1; then
        (cd / && sudo -u postgres psql -X -q -v ON_ERROR_STOP=1 -p "$port" -d postgres)
    elif [ -z "${PGHOST:-}${PGUSER:-}${PGPASSWORD:-}" ] && [ "$(uname -s)" = Darwin ]; then
        # Homebrew makes the current user the superuser
        psql -X -q -v ON_ERROR_STOP=1 -h "$host" -p "$port" -d postgres
    else
        psql -X -q -v ON_ERROR_STOP=1 -h "$host" -p "$port" -U "${PGUSER:-postgres}" -d postgres
    fi
}

connection_string() {
    printf 'Host=%s;Port=%s;Database=%s;Username=password_keeper_app;Password=%s' "$host" "$port" "$1" "$app_password"
}

if $use_docker; then
    if ! command -v docker >/dev/null; then
        echo "Docker was not found. Install it first: https://docs.docker.com/get-started/get-docker/" >&2
        exit 1
    fi
    # Without the plugin, Docker only complains about an unknown flag
    if ! docker compose version >/dev/null 2>&1; then
        echo "The Compose plugin of Docker is missing. Install it with one of these, depending on where Docker is from:" >&2
        echo "  Packages of Ubuntu:  sudo apt install docker-compose-v2 docker-buildx" >&2
        echo "  Packages of Docker:  sudo apt install docker-compose-plugin docker-buildx-plugin" >&2
        echo "  Other systems:       https://docs.docker.com/compose/install/" >&2
        exit 1
    fi
    secrets="$root/secrets"
    # The database keeps the passwords it was created with, so existing ones are not replaced
    if [ ! -f "$secrets/app_connection_string" ]; then
        # The containers read the files as other users, so only the folder is closed from others
        mkdir -p -m 700 "$secrets"
        app_password="$(new_password)"
        (
            umask 022
            printf '%s' "$(new_password)" > "$secrets/postgres_password"
            printf '%s' "$(new_password)" > "$secrets/owner_password"
            printf '%s' "$app_password" > "$secrets/app_password"
            printf 'Host=db;Database=password_keeper;Username=password_keeper_app;Password=%s' "$app_password" \
                > "$secrets/app_connection_string"
        )
    fi
    if [ -n "$domain" ]; then
        # Docker Compose reads this file by itself
        printf 'COMPOSE_PROFILES=https\nPASSWORD_KEEPER_DOMAIN=%s\n' "$domain" > "$root/.env"
    elif $use_network; then
        printf 'PASSWORD_KEEPER_BIND=0.0.0.0\n' > "$root/.env"
    fi
    docker compose --project-directory "$root" up --detach --build
    echo "The server is running at https://localhost:${PASSWORD_KEEPER_PORT:-8443}"
    if $use_network; then
        echo "Other computers can use the name or the IP address of this computer instead of localhost"
    fi
    if [ -n "$domain" ]; then echo "Other computers can use https://$domain"; fi
    echo "The server code and the code for creating the admin account are in the log: docker compose logs server"
    exit 0
fi

command -v psql >/dev/null || { echo "PostgreSQL was not found. Install version 18 first." >&2; exit 1; }
flyway="$(get_flyway)"
owner_password="$(new_password)"
app_password="$(new_password)"

names=(password_keeper)
if $use_test; then names+=(password_keeper_test); fi

for name in "${names[@]}"; do
    echo "Setting up the database $name..."
    # Sent through standard input, so that the passwords don't show in the process list
    {
        printf '\\set database_name %s\n' "$name"
        printf "\\\\set owner_password '%s'\n" "$owner_password"
        printf "\\\\set app_password '%s'\n" "$app_password"
        cat "$database/create_database.psql"
    } | run_psql

    FLYWAY_URL="jdbc:postgresql://$host:$port/$name" FLYWAY_USER=password_keeper_owner FLYWAY_PASSWORD="$owner_password" \
        "$flyway" "-workingDirectory=$database" migrate
done

printf '{"ConnectionStrings:PasswordKeeper": "%s"}' "$(connection_string password_keeper)" |
    dotnet user-secrets set --id password-keeper-server >/dev/null
if $use_test; then
    printf '{"ConnectionStrings:PasswordKeeperTest": "%s"}' "$(connection_string password_keeper_test)" |
        dotnet user-secrets set --id password-keeper-server-tests >/dev/null
fi

echo "Done. Start the server with: dotnet run --project server/src/PasswordKeeper.Server"
