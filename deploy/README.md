# Deploying tesla-logger

This folder is the production setup: tesla-logger, Postgres 17, Caddy for automatic
HTTPS, and daily backups. Images are published for `linux/amd64` and `linux/arm64`
(Raspberry Pi 4/5, ARM NAS), signed with cosign.

## Before you start

1. **A domain name** pointing at the server (an `A`/`AAAA` record), with ports **80**
   and **443** open from the internet. Tesla's servers fetch your public key from
   `https://<domain>/.well-known/...` and Let's Encrypt validates the certificate on
   port 80.
   No public IP? Use a Cloudflare Tunnel or Tailscale Funnel to `http://tesla-logger:4000`
   instead of Caddy, and set `TRUSTED_PROXIES` to the tunnel container's network.
2. **A Tesla developer application** (<https://developer.tesla.com>), for the region of
   your Tesla account. Do not put the word "tesla" in its name. Register
   `https://<domain>/auth/callback` as redirect URI and keep the client ID and secret.
3. **Docker** with the Compose plugin.

## Install

```sh
mkdir tesla-logger && cd tesla-logger
curl -fsSLO https://raw.githubusercontent.com/jcollonville/tesla-rs/main/deploy/install.sh
sh install.sh
```

The script asks for the domain, region, client ID and secret, generates every other
secret in `.env` (mode 0600), and starts the stack. It prints the first `admin`
password; you choose a new one at first sign-in.

Then, in the web interface, **Connexion Tesla**: register the application with Tesla,
sign in with your Tesla account, and add the virtual key to each car (QR code).

The Tesla private key (`private-key.pem`) and the encryption key for stored tokens
(`secret.key`) are generated in the `logger-data` volume on first start.

## Update

```sh
docker compose pull && docker compose up -d
```

To stay on a release, set `TESLA_LOGGER_VERSION=1.2.3` in `.env`. To verify an image:

```sh
cosign verify ghcr.io/jcollonville/tesla-logger:latest \
  --certificate-identity-regexp 'https://github.com/jcollonville/tesla-rs/' \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com
```

## Backups and restore

The `backup` service writes `backups/tesla_logger-<UTC time>.dump` every day
(`BACKUP_INTERVAL_SECS`), keeps `BACKUP_KEEP_DAYS` days (default 14), and copies
`secret.key` and `private-key.pem` next to the dumps. Copy `backups/` off the machine.
**Without `secret.key` the stored Tesla tokens cannot be read** (you would sign in with
Tesla again); without `private-key.pem` every car must pair a new virtual key.

Restore on a fresh install:

```sh
docker compose up -d postgres
docker compose run --rm -T backup \
  'pg_restore --clean --if-exists --no-owner -d tesla_logger /backups/tesla_logger-XXXX.dump'
docker compose run --rm --user 0 -v "$PWD/backups:/restore:ro" --entrypoint sh tesla-logger \
  -c 'cp /restore/secret.key /restore/private-key.pem /data/ && chown 10001:10001 /data/secret.key /data/private-key.pem && chmod 600 /data/secret.key /data/private-key.pem'
docker compose up -d
```

## Fleet Telemetry (optional)

Telemetry is mutual TLS: the car connects straight to port 4443, not through Caddy.
Put the receiver certificate chain and key in `certs/`, mount it on `tesla-logger`
(`./certs:/certs:ro`), set `TELEMETRY_ENABLED=true`, `TELEMETRY_CERT_PATH=/certs/telemetry.pem`,
`TELEMETRY_KEY_PATH=/certs/telemetry.key` and `TELEMETRY_HOSTNAME=<domain>` in `.env`,
then `docker compose --profile telemetry up -d`.

## Security notes

* Only Caddy is published. Postgres and the logger's port 4000 stay on the Compose network.
* The logger runs as uid 10001 with a read-only root file system, no capabilities and
  `no-new-privileges`.
* `X-Forwarded-*` headers are believed only from `TRUSTED_PROXIES` (`private` here, i.e.
  the Compose network).
