#!/bin/sh
# tesla-logger installer: asks a few questions, writes .env with generated secrets,
# then pulls and starts the stack. Safe to run again: an existing .env is kept.
#
#   curl -fsSLO https://raw.githubusercontent.com/jcollonville/tesla-rs/main/deploy/install.sh
#   sh install.sh
set -eu

REPO_RAW="${TESLA_LOGGER_RAW:-https://raw.githubusercontent.com/jcollonville/tesla-rs/main/deploy}"
DIR="${TESLA_LOGGER_DIR:-$(pwd)}"

say() { printf '%s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

# Read from the terminal even when the script itself comes from a pipe.
ask() {
    prompt=$1 default=${2:-}
    if [ -n "$default" ]; then printf '%s [%s]: ' "$prompt" "$default" >/dev/tty
    else printf '%s: ' "$prompt" >/dev/tty; fi
    IFS= read -r answer </dev/tty || answer=
    [ -n "$answer" ] || answer=$default
    printf '%s' "$answer"
}

ask_secret() {
    printf '%s: ' "$1" >/dev/tty
    stty -echo </dev/tty 2>/dev/null || true
    IFS= read -r answer </dev/tty || answer=
    stty echo </dev/tty 2>/dev/null || true
    printf '\n' >/dev/tty
    printf '%s' "$answer"
}

random_hex() {
    if command -v openssl >/dev/null 2>&1; then openssl rand -hex "$1"
    else od -An -N"$1" -tx1 /dev/urandom | tr -d ' \n'; fi
}

command -v docker >/dev/null 2>&1 || die "Docker is not installed: https://docs.docker.com/engine/install/"
docker compose version >/dev/null 2>&1 || die "the Docker Compose plugin is missing (docker compose)"

mkdir -p "$DIR"
cd "$DIR"

for f in docker-compose.yml Caddyfile; do
    if [ ! -f "$f" ]; then
        say "downloading $f"
        curl -fsSL "$REPO_RAW/$f" -o "$f" || die "could not download $f"
    fi
done

if [ -f .env ]; then
    say ".env already exists: keeping it."
else
    say ""
    say "tesla-logger setup. You need a Tesla developer application"
    say "(https://developer.tesla.com) with this redirect URI registered:"
    say "    https://<your domain>/auth/callback"
    say ""
    domain=$(ask "Public domain name pointing at this server (e.g. tesla.example.com)")
    case $domain in
        ""|*/*|*:*|*" "*) die "enter a bare host name, without https:// or a path" ;;
    esac
    region=$(ask "Tesla account region: eu, na or cn" "eu")
    case $region in
        eu) audience=https://fleet-api.prd.eu.vn.cloud.tesla.com ;;
        na) audience=https://fleet-api.prd.na.vn.cloud.tesla.com ;;
        cn) audience=https://fleet-api.prd.cn.vn.cloud.tesla.cn ;;
        *) die "region must be eu, na or cn" ;;
    esac
    client_id=$(ask "Tesla application client ID")
    [ -n "$client_id" ] || die "the client ID is required"
    client_secret=$(ask_secret "Tesla application client secret (hidden)")
    [ -n "$client_secret" ] || die "the client secret is required"
    case $client_secret in *"'"*) die "the client secret contains a quote; edit .env by hand" ;; esac
    timezone=$(ask "Time zone for statistics" "${TZ:-Europe/Paris}")

    admin_password=$(random_hex 12)
    umask 077
    cat > .env <<ENV
# Written by install.sh. Keep this file private; it holds secrets.
TESLA_DOMAIN=$domain
TESLA_PUBLIC_BASE_URL=https://$domain
TESLA_FLEET_AUDIENCE=$audience
TESLA_CLIENT_ID=$client_id
TESLA_CLIENT_SECRET='$client_secret'
TESLA_TIMEZONE=$timezone
# First sign-in password for the "admin" account; you must change it at first sign-in.
TESLA_LOGGER_UI_PASSWORD=$admin_password
POSTGRES_PASSWORD=$(random_hex 24)
# Pin a release (e.g. 1.0.0) instead of following latest.
TESLA_LOGGER_VERSION=latest
BACKUP_KEEP_DAYS=14
ENV
    say ""
    say "First sign-in: user 'admin', password '$admin_password' (you will be asked to change it)."
fi

mkdir -p backups
chmod 700 backups

say "starting tesla-logger…"
docker compose pull
docker compose up -d

domain=$(sed -n 's/^TESLA_DOMAIN=//p' .env)
say ""
say "Done. Open https://$domain once the certificate is issued (usually under a minute)."
say "Next steps in the web interface: Connexion Tesla → register the application,"
say "sign in with Tesla, then add the virtual key to each car."
say "Backups are written daily to $DIR/backups."
