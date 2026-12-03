# Changelog

Versions follow [Semantic Versioning](https://semver.org). Docker images are tagged
`X.Y.Z`, `X.Y` and `X`; `latest` follows the newest release, `main` the default branch.

## Unreleased

### Security
- `X-Forwarded-For` / `X-Forwarded-Proto` are believed only from `TRUSTED_PROXIES`.
- Failed logins slow an account down (at most 60 s) but never lock it.
- Fleet tokens and authenticator secrets are always encrypted; the key is generated on
  first start when `TESLA_TOKEN_ENCRYPTION_KEY` is unset.
- Authenticator secrets no longer depend on `TESLA_CLIENT_SECRET`.
- Compose refuses to start without `POSTGRES_PASSWORD`.
- Images are signed with cosign and carry SBOM and provenance attestations; workflow
  actions are pinned by commit.

### Deployment
- `deploy/`: Compose with Caddy (automatic HTTPS), daily backups, hardened containers,
  and `install.sh`.
- Images for `linux/arm64` in addition to `linux/amd64`.
- The Tesla private key is generated when missing; `TESLA_PRIVATE_KEY_PATH` and
  `TESLA_TOKEN_STORE_PATH` are optional.
