// Copyright (C) 2026 Jean Collonvillé
// SPDX-License-Identifier: AGPL-3.0-only

use std::collections::{BTreeMap, BTreeSet};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use chrono::Datelike;

use secrecy::SecretString;
use tesla_auth::Region;
use url::Url;

use crate::error::{AppError, redact_secrets};

/// Process configuration. Secrets are redacted in [`Debug`].
#[derive(Clone)]
pub(crate) struct Config {
    pub database_url: String,
    pub listen_addr: SocketAddr,
    pub domain: String,
    pub public_base_url: String,
    pub redirect_uri: String,
    pub region: Region,
    pub client_id: String,
    pub client_secret: SecretString,
    pub private_key_path: PathBuf,
    pub token_store_path: PathBuf,
    pub token_encryption_key: Option<String>,
    pub ui_password: SecretString,
    /// `vehicle_data` interval while driving without fresh telemetry.
    pub drive_fallback_poll: Duration,
    pub charge_poll: Duration,
    pub parked_poll: Duration,
    pub asleep_poll: Duration,
    pub backoff_poll: Duration,
    pub parked_live_limit: u32,
    pub gps_fallback_poll: Duration,
    pub fleet_daily_cap: u64,
    pub fleet_monthly_cap: u64,
    pub fleet_blocked_probe: Duration,
    pub nominatim_enabled: bool,
    pub nominatim_url: String,
    pub nominatim_contact: Option<String>,
    pub nominatim_min_interval: Duration,
    pub mqtt_enabled: bool,
    pub mqtt_host: String,
    pub mqtt_port: u16,
    pub mqtt_username: Option<String>,
    pub mqtt_password: Option<SecretString>,
    pub mqtt_prefix: String,
    pub telemetry_enabled: bool,
    pub telemetry_bind: SocketAddr,
    pub telemetry_cert_path: Option<PathBuf>,
    pub telemetry_key_path: Option<PathBuf>,
    /// Hostname the car dials. Defaults to `TESLA_DOMAIN`.
    pub telemetry_hostname: String,
    pub telemetry_port: u16,
    pub telemetry_fallback: Duration,
    /// How recent a telemetry message must be before `data_source` is `telemetry`.
    pub telemetry_fresh: Duration,
    /// How often a pushed config is read back, and re-sent if Tesla dropped it.
    pub telemetry_config_check: Duration,
    /// `tesla-http-proxy` URL. Unset means the logger signs a JWS itself.
    pub telemetry_proxy_url: Option<String>,
    pub telemetry_proxy_ca_path: Option<PathBuf>,
    pub fleet_dynamic_budget: bool,
    pub fleet_month_seed: u64,
    /// Set when the seed should count. Empty in the environment means the UTC month at startup.
    pub fleet_month_seed_month: Option<chrono::NaiveDate>,
    /// IANA zone for stats buckets. `TESLA_TIMEZONE`, default `Europe/Paris`.
    pub timezone: String,
    /// Optional currency per kWh used when a charge has no stored cost.
    pub energy_price_per_kwh: Option<f64>,
    /// How long a drive stays open after the last driving evidence when the link drops.
    /// Closure detection only. It does not move `end_at`.
    pub drive_end_grace: Duration,
    /// How long exact 0 km/h with an unknown gear waits before a drive closes.
    pub drive_park_grace: Duration,
    /// How long shift `P` at standstill waits before a drive closes.
    pub drive_p_confirm: Duration,
    /// How long a stop in `D`, `R`, or `N` waits before a drive closes.
    pub drive_stop_in_gear: Duration,
    /// `local` (default), `oidc`, or `proxy`. Proxy requires an IP allowlist.
    pub auth_mode: String,
    /// Fetch and serve official Tesla renders of the cars. Off keeps the drawings.
    pub car_renders_enabled: bool,
    /// Tailsa web build served under `/app` (`TAILSA_WEB_DIR`).
    pub tailsa_web_dir: PathBuf,
    /// Directory of local HGT tiles (`TESLA_DEM_DIR`, default `data/dem`).
    pub dem_dir: PathBuf,
    /// Base URL of the public skadi bucket (`TESLA_DEM_BASE_URL`).
    pub dem_base_url: String,
    /// HTTPS origin of the basemap, or `None` when `TILE_UPSTREAM=off`.
    pub tile_upstream: Option<String>,
    pub proxy_allowlist: Vec<String>,
    /// Peers whose `X-Forwarded-For` and `X-Forwarded-Proto` are believed (`TRUSTED_PROXIES`).
    pub trusted_proxies: Vec<crate::http::forwarded::ProxyRule>,
    pub oidc_issuer: Option<String>,
    /// Keys present in the environment or dotenv file. Values are not stored here.
    explicit_env: BTreeSet<String>,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Config")
            .field("database_url", &redact_secrets(&self.database_url))
            .field("listen_addr", &self.listen_addr)
            .field("domain", &self.domain)
            .field("public_base_url", &self.public_base_url)
            .field("redirect_uri", &self.redirect_uri)
            .field("region", &self.region)
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("private_key_path", &self.private_key_path)
            .field("token_store_path", &self.token_store_path)
            .field(
                "token_encryption_key",
                &self.token_encryption_key.as_ref().map(|_| "<redacted>"),
            )
            .field("ui_password", &"<redacted>")
            .field("mqtt_enabled", &self.mqtt_enabled)
            .field("mqtt_host", &self.mqtt_host)
            .field(
                "mqtt_password",
                &self.mqtt_password.as_ref().map(|_| "<redacted>"),
            )
            .field("telemetry_fresh_secs", &self.telemetry_fresh.as_secs())
            .field(
                "telemetry_config_check_secs",
                &self.telemetry_config_check.as_secs(),
            )
            .field("telemetry_proxy_url", &self.telemetry_proxy_url)
            .field(
                "telemetry_proxy_ca_path",
                &self
                    .telemetry_proxy_ca_path
                    .as_ref()
                    .map(|path| path.display().to_string()),
            )
            .field("timezone", &self.timezone)
            .field("dem_dir", &self.dem_dir)
            .field("dem_base_url", &self.dem_base_url)
            .field("energy_price_per_kwh", &self.energy_price_per_kwh)
            .field("drive_end_grace", &self.drive_end_grace)
            .field("drive_park_grace", &self.drive_park_grace)
            .finish_non_exhaustive()
    }
}

impl Config {
    pub(crate) fn load() -> Result<Self, AppError> {
        Self::from_map(&environment())
    }

    /// Receiver cert and key are both set, and telemetry is turned on.
    pub(crate) fn telemetry_configured(&self) -> bool {
        self.telemetry_enabled
            && self.telemetry_cert_path.is_some()
            && self.telemetry_key_path.is_some()
    }

    /// `telemetry` when the receiver is configured, otherwise `polling`.
    pub(crate) fn data_source(&self) -> &'static str {
        if self.telemetry_configured() {
            "telemetry"
        } else {
            "polling"
        }
    }

    pub(crate) fn database_url() -> Result<String, AppError> {
        required(&environment(), "DATABASE_URL")
    }

    /// `TESLA_DEM_DIR`, or `data/dem`. Does not load the rest of the configuration.
    pub(crate) fn dem_dir() -> PathBuf {
        dem_dir_from(&environment())
    }

    /// `TESLA_DEM_BASE_URL`, or the public AWS Terrain Tiles prefix.
    pub(crate) fn dem_base_url() -> String {
        dem_base_url_from(&environment())
    }

    pub(crate) fn from_map(map: &BTreeMap<String, String>) -> Result<Self, AppError> {
        let domain = required(map, "TESLA_DOMAIN")?;
        if domain.contains("://") || domain.contains('/') || domain.contains(' ') {
            return Err(AppError::message(
                "TESLA_DOMAIN must be a bare hostname, for example tesla.example.com",
            ));
        }
        let audience = required(map, "TESLA_FLEET_AUDIENCE")?;
        let region = Region::from_fleet_api_base(&audience).ok_or_else(|| {
            AppError::message(
                "TESLA_FLEET_AUDIENCE must be a Fleet API base URL such as https://fleet-api.prd.eu.vn.cloud.tesla.com",
            )
        })?;
        let public_base_url = match optional(map, "TESLA_PUBLIC_BASE_URL") {
            Some(value) => value,
            None => format!("https://{domain}"),
        };
        validate_public_base(&public_base_url)?;
        // Relative defaults land in the working directory: `/data` in the Docker image.
        let token_store_path = PathBuf::from(
            optional(map, "TESLA_TOKEN_STORE_PATH").unwrap_or_else(|| "tokens.json".to_owned()),
        );
        for key in retired_keys(map) {
            tracing::warn!(key, "ignored: the Owner API stream was removed");
        }
        let listen_addr = optional(map, "TESLA_LISTEN_ADDR")
            .unwrap_or_else(|| "0.0.0.0:4000".to_owned())
            .parse::<SocketAddr>()
            .map_err(|_| AppError::message("TESLA_LISTEN_ADDR is not a socket address"))?;
        let nominatim_enabled = optional_bool(map, "NOMINATIM_ENABLED")?.unwrap_or(true);
        let mqtt_enabled = optional_bool(map, "MQTT_ENABLED")?.unwrap_or(false);
        let telemetry_enabled = optional_bool(map, "TELEMETRY_ENABLED")?.unwrap_or(false);
        let (telemetry_proxy_url, telemetry_proxy_ca_path) = telemetry_proxy(map)?;
        let telemetry_bind = optional(map, "TELEMETRY_BIND")
            .unwrap_or_else(|| "0.0.0.0:4443".to_owned())
            .parse::<SocketAddr>()
            .map_err(|_| AppError::message("TELEMETRY_BIND is not a socket address"))?;
        let drive_end_grace = drive_grace_secs(
            map,
            "DRIVE_END_GRACE_SECS",
            crate::state::DRIVE_END_GRACE_DEFAULT_SECS,
            crate::state::DRIVE_END_GRACE_MIN_SECS,
            crate::state::DRIVE_END_GRACE_MAX_SECS,
        )?;
        let drive_park_grace = drive_grace_secs(
            map,
            "DRIVE_PARK_GRACE_SECS",
            crate::state::DRIVE_PARK_GRACE_DEFAULT_SECS,
            crate::state::DRIVE_PARK_GRACE_MIN_SECS,
            crate::state::DRIVE_PARK_GRACE_MAX_SECS,
        )?;
        if drive_park_grace > drive_end_grace {
            return Err(AppError::message(
                "DRIVE_PARK_GRACE_SECS must not exceed DRIVE_END_GRACE_SECS",
            ));
        }
        let drive_p_confirm = drive_grace_secs(
            map,
            "DRIVE_P_CONFIRM_SECS",
            crate::state::DRIVE_P_CONFIRM_DEFAULT_SECS,
            crate::state::DRIVE_P_CONFIRM_MIN_SECS,
            crate::state::DRIVE_P_CONFIRM_MAX_SECS,
        )?;
        let drive_stop_in_gear = drive_grace_secs(
            map,
            "DRIVE_STOP_IN_GEAR_SECS",
            crate::state::DRIVE_STOP_IN_GEAR_DEFAULT_SECS,
            crate::state::DRIVE_STOP_IN_GEAR_MIN_SECS,
            crate::state::DRIVE_STOP_IN_GEAR_MAX_SECS,
        )?;
        let fleet_daily_cap = bounded_count(
            map,
            "FLEET_DATA_DAILY_CAP",
            crate::budget::DAILY_CAP_DEFAULT,
            crate::budget::DAILY_CAP_MIN,
            crate::budget::DAILY_CAP_MAX,
        )?;
        let fleet_monthly_cap = bounded_count(
            map,
            "FLEET_DATA_MONTHLY_CAP",
            crate::budget::MONTHLY_CAP_DEFAULT,
            crate::budget::MONTHLY_CAP_MIN,
            crate::budget::MONTHLY_CAP_MAX,
        )?;
        let fleet_dynamic_budget = optional_bool(map, "FLEET_DATA_DYNAMIC_BUDGET")?.unwrap_or(true);
        let fleet_month_seed = bounded_count(
            map,
            "FLEET_DATA_MONTH_SEED",
            0,
            0,
            crate::budget::MONTH_SEED_MAX,
        )?;
        let fleet_month_seed_month = if let Some(text) =
            optional(map, "FLEET_DATA_MONTH_SEED_MONTH")
        {
            Some(
                crate::budget::parse_seed_month(&text).ok_or_else(|| {
                    AppError::message("FLEET_DATA_MONTH_SEED_MONTH must be YYYY-MM")
                })?,
            )
        } else if fleet_month_seed > 0 {
            let today = chrono::Utc::now().date_naive();
            tracing::warn!(
                month = today.format("%Y-%m").to_string(),
                "FLEET_DATA_MONTH_SEED applies only to this UTC month; set FLEET_DATA_MONTH_SEED_MONTH so a restart does not move it"
            );
            Some(chrono::NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today))
        } else {
            None
        };
        if fleet_monthly_cap < fleet_daily_cap {
            return Err(AppError::message(
                "FLEET_DATA_MONTHLY_CAP must be at least FLEET_DATA_DAILY_CAP",
            ));
        }
        let fleet_blocked_probe = Duration::from_secs(bounded_secs(
            map,
            "FLEET_BLOCKED_PROBE_SECS",
            crate::budget::BLOCKED_PROBE_DEFAULT_SECS,
            crate::budget::BLOCKED_PROBE_MIN_SECS,
            crate::budget::BLOCKED_PROBE_MAX_SECS,
        )?);
        Ok(Self {
            database_url: required(map, "DATABASE_URL")?,
            listen_addr,
            domain: domain.clone(),
            public_base_url,
            redirect_uri: format!("https://{domain}/auth/callback"),
            region,
            client_id: required(map, "TESLA_CLIENT_ID")?,
            client_secret: SecretString::from(required(map, "TESLA_CLIENT_SECRET")?),
            private_key_path: PathBuf::from(
                optional(map, "TESLA_PRIVATE_KEY_PATH")
                    .unwrap_or_else(|| "private-key.pem".to_owned()),
            ),
            token_store_path,
            token_encryption_key: optional(map, "TESLA_TOKEN_ENCRYPTION_KEY"),
            ui_password: SecretString::from(required(map, "TESLA_LOGGER_UI_PASSWORD")?),
            drive_fallback_poll: Duration::from_secs(bounded_secs(
                map,
                "POLL_DRIVE_FALLBACK_SECS",
                crate::budget::DRIVE_FALLBACK_DEFAULT_SECS,
                crate::budget::DRIVE_FALLBACK_MIN_SECS,
                crate::budget::DRIVE_FALLBACK_MAX_SECS,
            )?),
            charge_poll: Duration::from_secs(bounded_secs(
                map,
                "POLL_CHARGE_SECS",
                crate::budget::CHARGE_POLL_DEFAULT_SECS,
                crate::budget::CHARGE_POLL_MIN_SECS,
                crate::budget::CHARGE_POLL_MAX_SECS,
            )?),
            parked_poll: Duration::from_secs(optional_u64(map, "POLL_PARKED_SECS", 1_800)?),
            asleep_poll: Duration::from_secs(bounded_secs(
                map,
                "POLL_ASLEEP_SECS",
                crate::budget::IDLE_DEFAULT_SECS,
                crate::budget::IDLE_MIN_SECS,
                86_400,
            )?),
            backoff_poll: Duration::from_secs(bounded_secs(
                map,
                "POLL_BACKOFF_SECS",
                crate::budget::IDLE_DEFAULT_SECS,
                crate::budget::IDLE_MIN_SECS,
                86_400,
            )?),
            parked_live_limit: u32::try_from(optional_u64(map, "POLL_PARKED_LIVE_LIMIT", 1)?)
                .map_err(|_| AppError::message("POLL_PARKED_LIVE_LIMIT is too large"))?,
            gps_fallback_poll: Duration::from_secs(optional_u64(
                map,
                "POLL_GPS_FALLBACK_SECS",
                300,
            )?),
            fleet_daily_cap,
            fleet_monthly_cap,
            fleet_blocked_probe,
            fleet_dynamic_budget,
            fleet_month_seed,
            fleet_month_seed_month,
            nominatim_enabled,
            nominatim_url: optional(map, "NOMINATIM_URL")
                .unwrap_or_else(|| "https://nominatim.openstreetmap.org".to_owned()),
            nominatim_contact: optional(map, "NOMINATIM_CONTACT"),
            nominatim_min_interval: Duration::from_millis(optional_u64(
                map,
                "NOMINATIM_MIN_INTERVAL_MS",
                1100,
            )?),
            mqtt_enabled,
            mqtt_host: optional(map, "MQTT_HOST").unwrap_or_else(|| "127.0.0.1".to_owned()),
            mqtt_port: u16::try_from(optional_u64(map, "MQTT_PORT", 1883)?)
                .map_err(|_| AppError::message("MQTT_PORT is not a port"))?,
            mqtt_username: optional(map, "MQTT_USERNAME"),
            mqtt_password: optional(map, "MQTT_PASSWORD").map(SecretString::from),
            mqtt_prefix: optional(map, "MQTT_TOPIC_PREFIX")
                .unwrap_or_else(|| "tesla_logger".to_owned()),
            telemetry_enabled,
            telemetry_bind,
            telemetry_cert_path: optional(map, "TELEMETRY_CERT_PATH").map(PathBuf::from),
            telemetry_key_path: optional(map, "TELEMETRY_KEY_PATH").map(PathBuf::from),
            telemetry_hostname: optional(map, "TELEMETRY_HOSTNAME")
                .unwrap_or_else(|| domain.clone()),
            telemetry_port: u16::try_from(optional_u64(
                map,
                "TELEMETRY_PORT",
                u64::from(telemetry_bind.port()),
            )?)
            .map_err(|_| AppError::message("TELEMETRY_PORT is not a port"))?,
            telemetry_fallback: Duration::from_secs(bounded_secs(
                map,
                "POLL_TELEMETRY_FALLBACK_SECS",
                crate::budget::TELEMETRY_FALLBACK_DEFAULT_SECS,
                crate::budget::TELEMETRY_FALLBACK_MIN_SECS,
                crate::budget::TELEMETRY_FALLBACK_MAX_SECS,
            )?),
            telemetry_fresh: Duration::from_secs(bounded_secs(
                map,
                "TELEMETRY_FRESH_SECS",
                900,
                30,
                86_400,
            )?),
            telemetry_config_check: Duration::from_secs(bounded_secs(
                map,
                "TELEMETRY_CONFIG_CHECK_SECS",
                3600,
                300,
                86_400,
            )?),
            telemetry_proxy_url,
            telemetry_proxy_ca_path,
            timezone: timezone_name(map)?,
            energy_price_per_kwh: optional_f64(map, "ENERGY_PRICE_PER_KWH")?,
            drive_end_grace: Duration::from_secs(drive_end_grace),
            drive_park_grace: Duration::from_secs(drive_park_grace),
            drive_p_confirm: Duration::from_secs(drive_p_confirm),
            drive_stop_in_gear: Duration::from_secs(drive_stop_in_gear),
            auth_mode: auth_mode(map)?,
            car_renders_enabled: optional_bool(map, "CAR_RENDERS_ENABLED")?.unwrap_or(true),
            tailsa_web_dir: map
                .get("TAILSA_WEB_DIR")
                .filter(|value| !value.trim().is_empty())
                .map_or_else(|| PathBuf::from("/usr/share/tailsa/web"), PathBuf::from),
            dem_dir: dem_dir_from(map),
            dem_base_url: dem_base_url_from(map),
            tile_upstream: tile_upstream(map)?,
            proxy_allowlist: proxy_allowlist(map),
            trusted_proxies: crate::http::forwarded::parse_rules(
                optional(map, "TRUSTED_PROXIES").as_deref(),
            )
            .map_err(AppError::message)?,
            oidc_issuer: optional(map, "AUTH_OIDC_ISSUER"),
            explicit_env: map.keys().cloned().collect(),
        })
    }

    /// File that holds the generated encryption key when `TESLA_TOKEN_ENCRYPTION_KEY` is unset:
    /// `secret.key` next to `TESLA_TOKEN_STORE_PATH` (the `/data` volume in Docker).
    pub(crate) fn generated_key_path(&self) -> PathBuf {
        self.token_store_path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .map_or_else(|| PathBuf::from("secret.key"), |dir| dir.join("secret.key"))
    }

    /// Makes sure secrets at rest are always encrypted. Without `TESLA_TOKEN_ENCRYPTION_KEY`,
    /// a random key is read from [`Config::generated_key_path`], or created there (mode 0600).
    /// Returns where the key came from, for the startup log.
    pub(crate) fn ensure_encryption_key(&mut self) -> Result<&'static str, AppError> {
        if self
            .token_encryption_key
            .as_deref()
            .is_some_and(|key| !key.trim().is_empty())
        {
            return Ok("environment");
        }
        let path = self.generated_key_path();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let key = text.trim().to_owned();
                if key.is_empty() {
                    return Err(AppError::message(format!(
                        "{} is empty; delete it only if no token was ever stored with it",
                        path.display()
                    )));
                }
                self.token_encryption_key = Some(key);
                Ok("file")
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let key = crate::crypto::generate_key_hex()?;
                crate::crypto::write_new_secret(&path, &key)?;
                self.token_encryption_key = Some(key);
                Ok("generated")
            }
            Err(err) => Err(AppError::message(format!(
                "cannot read {}: {err}",
                path.display()
            ))),
        }
    }

    pub(crate) fn public_settings(&self, admin: bool) -> Vec<PublicSetting> {
        let mut rows = Vec::new();
        let mut push = |label: &'static str, key: &str, value: String| {
            rows.push(PublicSetting {
                label,
                value,
                source: self.source_label(key),
            });
        };
        push("Domaine", "TESLA_DOMAIN", self.domain.clone());
        push(
            "URL publique",
            "TESLA_PUBLIC_BASE_URL",
            self.public_base_url.clone(),
        );
        push("Région", "TESLA_FLEET_AUDIENCE", self.region.to_string());
        if admin {
            push("Client ID", "TESLA_CLIENT_ID", self.client_id.clone());
        }
        push("Écoute", "TESLA_LISTEN_ADDR", self.listen_addr.to_string());
        push(
            "Poll conduite repli (60–3600 s)",
            "POLL_DRIVE_FALLBACK_SECS",
            self.drive_fallback_poll.as_secs().to_string(),
        );
        push(
            "Délai fin de trajet (s)",
            "DRIVE_END_GRACE_SECS",
            self.drive_end_grace.as_secs().to_string(),
        );
        push(
            "Délai à 0 km/h (s)",
            "DRIVE_PARK_GRACE_SECS",
            self.drive_park_grace.as_secs().to_string(),
        );
        push(
            "Confirmation parking (s)",
            "DRIVE_P_CONFIRM_SECS",
            self.drive_p_confirm.as_secs().to_string(),
        );
        push(
            "Arrêt en prise (s)",
            "DRIVE_STOP_IN_GEAR_SECS",
            self.drive_stop_in_gear.as_secs().to_string(),
        );
        push(
            "Poll charge (60–86400 s)",
            "POLL_CHARGE_SECS",
            self.charge_poll.as_secs().to_string(),
        );
        push(
            "Poll à l'arrêt (s)",
            "POLL_PARKED_SECS",
            self.parked_poll.as_secs().to_string(),
        );
        push(
            "Poll endormi (s)",
            "POLL_ASLEEP_SECS",
            self.asleep_poll.as_secs().to_string(),
        );
        push(
            "Poll repli (s)",
            "POLL_BACKOFF_SECS",
            self.backoff_poll.as_secs().to_string(),
        );
        push(
            "Lectures à l'arrêt",
            "POLL_PARKED_LIVE_LIMIT",
            self.parked_live_limit.to_string(),
        );
        push(
            "Repli GPS (s)",
            "POLL_GPS_FALLBACK_SECS",
            self.gps_fallback_poll.as_secs().to_string(),
        );
        push(
            "Plafond vehicle_data / jour (0–160)",
            "FLEET_DATA_DAILY_CAP",
            self.fleet_daily_cap.to_string(),
        );
        push(
            "Plafond vehicle_data / mois (0–1000000)",
            "FLEET_DATA_MONTHLY_CAP",
            self.fleet_monthly_cap.to_string(),
        );
        push(
            "Sonde blocage Tesla (300–86400 s)",
            "FLEET_BLOCKED_PROBE_SECS",
            self.fleet_blocked_probe.as_secs().to_string(),
        );
        push("Fuseau", "TESLA_TIMEZONE", self.timezone.clone());
        push(
            "Modèle de terrain",
            "TESLA_DEM_DIR",
            self.dem_dir.display().to_string(),
        );
        push(
            "Prix du kWh",
            "ENERGY_PRICE_PER_KWH",
            self.energy_price_per_kwh
                .map_or_else(|| "—".to_owned(), |price| price.to_string()),
        );
        push(
            "Nominatim",
            "NOMINATIM_ENABLED",
            self.nominatim_enabled.to_string(),
        );
        push("Nominatim URL", "NOMINATIM_URL", self.nominatim_url.clone());
        push(
            "Nominatim contact",
            "NOMINATIM_CONTACT",
            self.nominatim_contact
                .clone()
                .unwrap_or_else(|| "—".to_owned()),
        );
        push(
            "Nominatim intervalle (ms)",
            "NOMINATIM_MIN_INTERVAL_MS",
            self.nominatim_min_interval.as_millis().to_string(),
        );
        push("MQTT", "MQTT_ENABLED", self.mqtt_enabled.to_string());
        push("MQTT hôte", "MQTT_HOST", self.mqtt_host.clone());
        push("MQTT port", "MQTT_PORT", self.mqtt_port.to_string());
        if admin {
            push(
                "MQTT utilisateur",
                "MQTT_USERNAME",
                self.mqtt_username.clone().unwrap_or_else(|| "—".to_owned()),
            );
        }
        push(
            "MQTT préfixe",
            "MQTT_TOPIC_PREFIX",
            self.mqtt_prefix.clone(),
        );
        push(
            "Source de données",
            "TELEMETRY_ENABLED",
            self.data_source().to_owned(),
        );
        push(
            "Télémétrie",
            "TELEMETRY_ENABLED",
            self.telemetry_enabled.to_string(),
        );
        push(
            "Budget dynamique",
            "FLEET_DATA_DYNAMIC_BUDGET",
            self.fleet_dynamic_budget.to_string(),
        );
        push(
            "Télémétrie écoute",
            "TELEMETRY_BIND",
            self.telemetry_bind.to_string(),
        );
        push(
            "Télémétrie fraîche (s)",
            "TELEMETRY_FRESH_SECS",
            self.telemetry_fresh.as_secs().to_string(),
        );
        push(
            "Contrôle config télémétrie (s)",
            "TELEMETRY_CONFIG_CHECK_SECS",
            self.telemetry_config_check.as_secs().to_string(),
        );
        push(
            "Proxy commandes",
            "TELEMETRY_PROXY_URL",
            self.telemetry_proxy_url
                .clone()
                .unwrap_or_else(|| "—".to_owned()),
        );
        rows
    }

    pub(crate) fn source_label(&self, key: &str) -> &'static str {
        if self.env_explicit(key) {
            "env"
        } else {
            "défaut"
        }
    }

    pub(crate) fn env_explicit(&self, key: &str) -> bool {
        self.explicit_env.contains(key)
    }
}

pub(crate) struct PublicSetting {
    pub label: &'static str,
    pub value: String,
    pub source: &'static str,
}

/// Keys of the removed Owner API stream. An old `.env` may still set them.
const RETIRED_KEYS: [&str; 2] = ["OWNER_STREAM_ENABLED", "TESLA_OWNER_TOKEN_STORE_PATH"];

/// Retired keys present in `map`, so startup can warn instead of failing.
fn retired_keys(map: &BTreeMap<String, String>) -> Vec<&'static str> {
    RETIRED_KEYS
        .into_iter()
        .filter(|key| map.contains_key(*key))
        .collect()
}

pub(crate) fn environment() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let path = std::env::var("TESLA_LOGGER_ENV_FILE").unwrap_or_else(|_| ".env".to_owned());
    if let Ok(text) = std::fs::read_to_string(path) {
        for (key, value) in parse_dotenv(&text) {
            map.insert(key, value);
        }
    }
    for (key, value) in std::env::vars() {
        map.insert(key, value);
    }
    map
}

pub(crate) fn parse_dotenv(text: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || key.contains(char::is_whitespace) {
            continue;
        }
        let value = unquote(value.trim());
        if value.is_empty() {
            continue;
        }
        pairs.push((key.to_owned(), value));
    }
    pairs
}

fn unquote(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let quote = bytes[0];
        if (quote == b'"' || quote == b'\'') && bytes[bytes.len() - 1] == quote {
            return value[1..value.len() - 1].to_owned();
        }
    }
    value.to_owned()
}

fn required(map: &BTreeMap<String, String>, key: &'static str) -> Result<String, AppError> {
    match map
        .get(key)
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
    {
        Some(value) => Ok(value.to_owned()),
        None => Err(AppError::MissingEnv(key)),
    }
}

fn tile_upstream(map: &BTreeMap<String, String>) -> Result<Option<String>, AppError> {
    let Some(value) = optional(map, "TILE_UPSTREAM") else {
        return Ok(Some(TILE_UPSTREAM.to_owned()));
    };
    if value.eq_ignore_ascii_case("off") {
        return Ok(None);
    }
    let url = Url::parse(value.trim_end_matches('/'))
        .map_err(|_| AppError::message("TILE_UPSTREAM is invalid"))?;
    if url.scheme() != "https" || url.host_str().is_none() {
        return Err(AppError::message("TILE_UPSTREAM must be an https origin"));
    }
    let mut text = url.to_string();
    if text.ends_with('/') {
        text.pop();
    }
    Ok(Some(text))
}

const TILE_UPSTREAM: &str = "https://tiles.openfreemap.org";

fn telemetry_proxy(
    map: &BTreeMap<String, String>,
) -> Result<(Option<String>, Option<PathBuf>), AppError> {
    let Some(raw) = optional(map, "TELEMETRY_PROXY_URL") else {
        return Ok((None, optional(map, "TELEMETRY_PROXY_CA").map(PathBuf::from)));
    };
    let url =
        Url::parse(&raw).map_err(|_| AppError::message("TELEMETRY_PROXY_URL is not a URL"))?;
    if url.username() != "" || url.password().is_some() {
        return Err(AppError::message(
            "TELEMETRY_PROXY_URL must not include a username or password",
        ));
    }
    let ca = optional(map, "TELEMETRY_PROXY_CA").map(PathBuf::from);
    match url.scheme() {
        "https" => {
            if ca.is_none() {
                return Err(AppError::message(
                    "TELEMETRY_PROXY_CA is required when TELEMETRY_PROXY_URL is https",
                ));
            }
        }
        "http" => {
            let host = url.host_str().unwrap_or("");
            if !matches!(host, "localhost" | "127.0.0.1" | "::1") {
                return Err(AppError::message(
                    "TELEMETRY_PROXY_URL may use http only on localhost",
                ));
            }
        }
        _ => {
            return Err(AppError::message(
                "TELEMETRY_PROXY_URL must be http or https",
            ));
        }
    }
    let mut endpoint = url;
    endpoint.set_path("/api/1/vehicles/fleet_telemetry_config");
    endpoint.set_query(None);
    endpoint.set_fragment(None);
    Ok((Some(endpoint.to_string()), ca))
}

fn dem_dir_from(map: &BTreeMap<String, String>) -> PathBuf {
    optional(map, "TESLA_DEM_DIR")
        .filter(|value| !value.trim().is_empty())
        .map_or_else(|| PathBuf::from(crate::dem::DEFAULT_DIR), PathBuf::from)
}

fn dem_base_url_from(map: &BTreeMap<String, String>) -> String {
    optional(map, "TESLA_DEM_BASE_URL")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| crate::dem::DEFAULT_BASE_URL.to_owned())
}

fn optional(map: &BTreeMap<String, String>, key: &str) -> Option<String> {
    map.get(key)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn bounded_secs(
    map: &BTreeMap<String, String>,
    key: &'static str,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, AppError> {
    drive_grace_secs(map, key, default, min, max)
}

fn bounded_count(
    map: &BTreeMap<String, String>,
    key: &'static str,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, AppError> {
    let value = optional_u64(map, key, default)?;
    if value < min || value > max {
        return Err(AppError::message(format!(
            "{key} must be between {min} and {max}"
        )));
    }
    Ok(value)
}

fn drive_grace_secs(
    map: &BTreeMap<String, String>,
    key: &'static str,
    default: u64,
    min: u64,
    max: u64,
) -> Result<u64, AppError> {
    let value = optional_u64(map, key, default)?;
    if value < min || value > max {
        return Err(AppError::message(format!(
            "{key} must be between {min} and {max} seconds"
        )));
    }
    Ok(value)
}

fn optional_u64(
    map: &BTreeMap<String, String>,
    key: &'static str,
    default: u64,
) -> Result<u64, AppError> {
    match optional(map, key) {
        None => Ok(default),
        Some(value) => value
            .parse::<u64>()
            .map_err(|_| AppError::message(format!("{key} must be a positive integer"))),
    }
}

fn auth_mode(map: &BTreeMap<String, String>) -> Result<String, AppError> {
    let mode = optional(map, "AUTH_MODE").unwrap_or_else(|| "local".to_owned());
    if !matches!(mode.as_str(), "local" | "oidc" | "proxy") {
        return Err(AppError::message("AUTH_MODE must be local, oidc, or proxy"));
    }
    if mode == "proxy" && proxy_allowlist(map).is_empty() {
        return Err(AppError::message(
            "AUTH_MODE=proxy requires AUTH_PROXY_ALLOWLIST",
        ));
    }
    Ok(mode)
}

fn proxy_allowlist(map: &BTreeMap<String, String>) -> Vec<String> {
    optional(map, "AUTH_PROXY_ALLOWLIST")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

fn timezone_name(map: &BTreeMap<String, String>) -> Result<String, AppError> {
    let value = optional(map, "TESLA_TIMEZONE").unwrap_or_else(|| "Europe/Paris".to_owned());
    let ok = (1..=64).contains(&value.len())
        && !value.starts_with('/')
        && !value.ends_with('/')
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '/' | '_' | '+' | '-'));
    if ok {
        Ok(value)
    } else {
        Err(AppError::message(
            "TESLA_TIMEZONE must be an IANA name such as Europe/Paris",
        ))
    }
}

fn optional_f64(
    map: &BTreeMap<String, String>,
    key: &'static str,
) -> Result<Option<f64>, AppError> {
    match optional(map, key) {
        None => Ok(None),
        Some(value) => {
            let parsed = value
                .parse::<f64>()
                .map_err(|_| AppError::message(format!("{key} must be a non-negative number")))?;
            if parsed.is_finite() && parsed >= 0.0 {
                Ok(Some(parsed))
            } else {
                Err(AppError::message(format!(
                    "{key} must be a non-negative number"
                )))
            }
        }
    }
}

fn optional_bool(
    map: &BTreeMap<String, String>,
    key: &'static str,
) -> Result<Option<bool>, AppError> {
    match optional(map, key) {
        None => Ok(None),
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(Some(true)),
            "0" | "false" | "no" | "off" => Ok(Some(false)),
            _ => Err(AppError::message(format!("{key} must be true or false"))),
        },
    }
}

fn validate_public_base(value: &str) -> Result<(), AppError> {
    let url =
        Url::parse(value).map_err(|_| AppError::message("TESLA_PUBLIC_BASE_URL is invalid"))?;
    let host = url.host_str().unwrap_or("");
    let loopback = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if url.scheme() == "https" || (url.scheme() == "http" && loopback) {
        Ok(())
    } else {
        Err(AppError::message(
            "TESLA_PUBLIC_BASE_URL must be https, or http on localhost",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Config, parse_dotenv};

    #[test]
    fn parses_dotenv_without_overriding_later_process_values() {
        let pairs = parse_dotenv(
            "# comment\nexport TESLA_DOMAIN=\"tsl.b-612.fr\"\nEMPTY=\nTESLA_CLIENT_ID=abc\n",
        );
        assert_eq!(
            pairs,
            vec![
                ("TESLA_DOMAIN".to_owned(), "tsl.b-612.fr".to_owned()),
                ("TESLA_CLIENT_ID".to_owned(), "abc".to_owned()),
            ]
        );
    }

    #[test]
    fn debug_redacts_secrets() {
        let mut map = std::collections::BTreeMap::new();
        map.insert("TESLA_CLIENT_ID".to_owned(), "id".to_owned());
        map.insert(
            "TESLA_CLIENT_SECRET".to_owned(),
            "client-secret-value".to_owned(),
        );
        map.insert(
            "TESLA_FLEET_AUDIENCE".to_owned(),
            "https://fleet-api.prd.eu.vn.cloud.tesla.com".to_owned(),
        );
        map.insert("TESLA_DOMAIN".to_owned(), "tsl.b-612.fr".to_owned());
        map.insert(
            "DATABASE_URL".to_owned(),
            "postgres://tesla:db-secret@localhost/tesla".to_owned(),
        );
        map.insert(
            "TESLA_PRIVATE_KEY_PATH".to_owned(),
            "/keys/key.pem".to_owned(),
        );
        map.insert(
            "TESLA_TOKEN_STORE_PATH".to_owned(),
            "/data/tokens.json".to_owned(),
        );
        map.insert(
            "TESLA_LOGGER_UI_PASSWORD".to_owned(),
            "ui-secret-value".to_owned(),
        );
        map.insert(
            "TESLA_TOKEN_ENCRYPTION_KEY".to_owned(),
            "encrypt-secret".to_owned(),
        );
        let config = Config::from_map(&map).unwrap();
        let rendered = format!("{config:?}");
        assert!(!rendered.contains("client-secret-value"));
        assert!(!rendered.contains("db-secret"));
        assert!(!rendered.contains("ui-secret-value"));
        assert!(!rendered.contains("encrypt-secret"));
        let settings = config
            .public_settings(true)
            .into_iter()
            .map(|row| row.value)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!settings.contains("client-secret-value"));
        assert!(!settings.contains("db-secret"));
        assert!(!settings.contains("ui-secret-value"));
        assert!(!settings.contains("encrypt-secret"));
        assert!(settings.contains("tsl.b-612.fr"));
        let hidden = config
            .public_settings(false)
            .into_iter()
            .map(|row| row.label)
            .collect::<Vec<_>>();
        assert!(!hidden.contains(&"Client ID"));
        assert!(!hidden.contains(&"MQTT utilisateur"));
        assert_eq!(config.redirect_uri, "https://tsl.b-612.fr/auth/callback");
        assert_eq!(config.region, tesla_auth::Region::Europe);
        assert_eq!(config.timezone, "Europe/Paris");
        assert_eq!(config.energy_price_per_kwh, None);
        assert_eq!(config.auth_mode, "local");
        assert_eq!(
            config.gps_fallback_poll,
            std::time::Duration::from_secs(300)
        );
        assert_eq!(config.drive_end_grace, std::time::Duration::from_secs(300));
        assert_eq!(config.drive_park_grace, std::time::Duration::from_secs(300));
        assert_eq!(
            config.drive_fallback_poll,
            std::time::Duration::from_secs(120)
        );
        assert_eq!(config.charge_poll, std::time::Duration::from_secs(900));
        assert_eq!(config.fleet_daily_cap, 160);
        assert_eq!(config.fleet_monthly_cap, 5000);
        assert!(config.fleet_dynamic_budget);
        assert_eq!(config.parked_live_limit, 1);
        assert_eq!(config.data_source(), "polling");
        assert_eq!(config.telemetry_fresh, std::time::Duration::from_secs(900));
        assert_eq!(
            config.telemetry_config_check,
            std::time::Duration::from_secs(3600)
        );
        assert!(config.telemetry_proxy_url.is_none());
        assert_eq!(config.backoff_poll, std::time::Duration::from_secs(1_800));
        assert_eq!(
            config.fleet_blocked_probe,
            std::time::Duration::from_secs(3600)
        );
    }

    #[test]
    fn proxy_mode_requires_an_allowlist() {
        let mut map = std::collections::BTreeMap::new();
        map.insert("TESLA_CLIENT_ID".into(), "id".into());
        map.insert("TESLA_CLIENT_SECRET".into(), "secret".into());
        map.insert(
            "TESLA_FLEET_AUDIENCE".into(),
            "https://fleet-api.prd.eu.vn.cloud.tesla.com".into(),
        );
        map.insert("TESLA_DOMAIN".into(), "tsl.b-612.fr".into());
        map.insert("DATABASE_URL".into(), "postgres://localhost/tesla".into());
        map.insert("TESLA_PRIVATE_KEY_PATH".into(), "/keys/key.pem".into());
        map.insert("TESLA_TOKEN_STORE_PATH".into(), "/data/tokens.json".into());
        map.insert("TESLA_LOGGER_UI_PASSWORD".into(), "password-value".into());
        map.insert("AUTH_MODE".into(), "proxy".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("AUTH_PROXY_ALLOWLIST".into(), "10.0.0.1, 10.0.0.2".into());
        let config = Config::from_map(&map).unwrap();
        assert_eq!(config.auth_mode, "proxy");
        assert_eq!(config.proxy_allowlist, vec!["10.0.0.1", "10.0.0.2"]);
    }

    /// A prod `.env` written for the Owner stream must still start the logger.
    #[test]
    fn retired_owner_stream_keys_do_not_block_startup() {
        let mut map = std::collections::BTreeMap::new();
        map.insert("TESLA_CLIENT_ID".into(), "id".into());
        map.insert("TESLA_CLIENT_SECRET".into(), "secret".into());
        map.insert(
            "TESLA_FLEET_AUDIENCE".into(),
            "https://fleet-api.prd.eu.vn.cloud.tesla.com".into(),
        );
        map.insert("TESLA_DOMAIN".into(), "tsl.b-612.fr".into());
        map.insert("DATABASE_URL".into(), "postgres://localhost/tesla".into());
        map.insert("TESLA_PRIVATE_KEY_PATH".into(), "/keys/key.pem".into());
        map.insert("TESLA_TOKEN_STORE_PATH".into(), "/data/tokens.json".into());
        map.insert("TESLA_LOGGER_UI_PASSWORD".into(), "password-value".into());
        map.insert("OWNER_STREAM_ENABLED".into(), "plus utilisé".into());
        map.insert(
            "TESLA_OWNER_TOKEN_STORE_PATH".into(),
            "/data/owner-tokens.json".into(),
        );
        assert!(Config::from_map(&map).is_ok());
        assert_eq!(
            super::retired_keys(&map),
            vec!["OWNER_STREAM_ENABLED", "TESLA_OWNER_TOKEN_STORE_PATH"]
        );
    }

    #[test]
    fn drive_grace_rejects_out_of_range_and_park_longer_than_the_gap() {
        let mut map = std::collections::BTreeMap::new();
        map.insert("TESLA_CLIENT_ID".into(), "id".into());
        map.insert("TESLA_CLIENT_SECRET".into(), "secret".into());
        map.insert(
            "TESLA_FLEET_AUDIENCE".into(),
            "https://fleet-api.prd.eu.vn.cloud.tesla.com".into(),
        );
        map.insert("TESLA_DOMAIN".into(), "tsl.b-612.fr".into());
        map.insert("DATABASE_URL".into(), "postgres://localhost/tesla".into());
        map.insert("TESLA_PRIVATE_KEY_PATH".into(), "/keys/key.pem".into());
        map.insert("TESLA_TOKEN_STORE_PATH".into(), "/data/tokens.json".into());
        map.insert("TESLA_LOGGER_UI_PASSWORD".into(), "password-value".into());
        map.insert("DRIVE_END_GRACE_SECS".into(), "10".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("DRIVE_END_GRACE_SECS".into(), "120".into());
        map.insert("DRIVE_PARK_GRACE_SECS".into(), "200".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("DRIVE_PARK_GRACE_SECS".into(), "60".into());
        let config = Config::from_map(&map).unwrap();
        assert_eq!(config.drive_end_grace, std::time::Duration::from_secs(120));
        assert_eq!(config.drive_park_grace, std::time::Duration::from_secs(60));
    }

    fn base_map() -> std::collections::BTreeMap<String, String> {
        let mut map = std::collections::BTreeMap::new();
        map.insert("TESLA_CLIENT_ID".into(), "id".into());
        map.insert("TESLA_CLIENT_SECRET".into(), "secret".into());
        map.insert(
            "TESLA_FLEET_AUDIENCE".into(),
            "https://fleet-api.prd.eu.vn.cloud.tesla.com".into(),
        );
        map.insert("TESLA_DOMAIN".into(), "tsl.b-612.fr".into());
        map.insert("DATABASE_URL".into(), "postgres://localhost/tesla".into());
        map.insert("TESLA_PRIVATE_KEY_PATH".into(), "/keys/key.pem".into());
        map.insert("TESLA_TOKEN_STORE_PATH".into(), "/data/tokens.json".into());
        map.insert("TESLA_LOGGER_UI_PASSWORD".into(), "password-value".into());
        map
    }

    #[test]
    fn fleet_budget_knobs_reject_out_of_range_values() {
        let mut map = base_map();
        map.insert("POLL_DRIVE_FALLBACK_SECS".into(), "15".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("POLL_DRIVE_FALLBACK_SECS".into(), "60".into());
        map.insert("POLL_CHARGE_SECS".into(), "30".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("POLL_CHARGE_SECS".into(), "300".into());
        map.insert("FLEET_DATA_DAILY_CAP".into(), "5000".into());
        map.insert("FLEET_DATA_MONTHLY_CAP".into(), "100".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("FLEET_DATA_DAILY_CAP".into(), "100".into());
        map.insert("FLEET_DATA_MONTHLY_CAP".into(), "400".into());
        map.insert("FLEET_BLOCKED_PROBE_SECS".into(), "10".into());
        assert!(Config::from_map(&map).is_err());
        map.insert("FLEET_BLOCKED_PROBE_SECS".into(), "3600".into());
        map.insert("POLL_DRIVE_SECS".into(), "15".into());
        let config = Config::from_map(&map).unwrap();
        assert_eq!(
            config.drive_fallback_poll,
            std::time::Duration::from_secs(60)
        );
        assert_eq!(config.charge_poll, std::time::Duration::from_secs(300));
        assert_eq!(config.fleet_daily_cap, 100);
        assert_eq!(config.fleet_monthly_cap, 400);
    }

    #[test]
    fn command_proxy_url_requires_a_ca_on_https_and_loopback_on_http() {
        let mut map = base_map();
        map.insert(
            "TELEMETRY_PROXY_URL".into(),
            "https://proxy.example:4443".into(),
        );
        assert!(
            Config::from_map(&map)
                .unwrap_err()
                .to_string()
                .contains("CA")
        );
        map.insert("TELEMETRY_PROXY_CA".into(), "/certs/proxy-ca.pem".into());
        let config = Config::from_map(&map).unwrap();
        assert_eq!(
            config.telemetry_proxy_url.as_deref(),
            Some("https://proxy.example:4443/api/1/vehicles/fleet_telemetry_config")
        );
        map.insert(
            "TELEMETRY_PROXY_URL".into(),
            "http://proxy.example:4443".into(),
        );
        assert!(Config::from_map(&map).is_err());
        map.insert("TELEMETRY_PROXY_URL".into(), "http://127.0.0.1:4443".into());
        assert!(Config::from_map(&map).is_ok());
        map.insert(
            "TELEMETRY_PROXY_URL".into(),
            "https://user:secret@proxy.example:4443".into(),
        );
        let err = Config::from_map(&map).unwrap_err().to_string();
        assert!(!err.contains("secret"));
    }

    #[test]
    fn a_missing_encryption_key_is_generated_once_and_reused() {
        let dir = std::env::temp_dir().join(format!(
            "tesla-logger-key-{}-{}",
            std::process::id(),
            crate::crypto::random_token().unwrap()
        ));
        let mut map = base_map();
        map.insert(
            "TESLA_TOKEN_STORE_PATH".into(),
            dir.join("tokens.json").display().to_string(),
        );
        let mut first = Config::from_map(&map).unwrap();
        assert_eq!(first.ensure_encryption_key().unwrap(), "generated");
        let key = first.token_encryption_key.clone().unwrap();
        assert_eq!(key.len(), 64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(dir.join("secret.key"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let mut second = Config::from_map(&map).unwrap();
        assert_eq!(second.ensure_encryption_key().unwrap(), "file");
        assert_eq!(second.token_encryption_key.as_deref(), Some(key.as_str()));

        map.insert("TESLA_TOKEN_ENCRYPTION_KEY".into(), "from-env".into());
        let mut explicit = Config::from_map(&map).unwrap();
        assert_eq!(explicit.ensure_encryption_key().unwrap(), "environment");
        assert_eq!(explicit.token_encryption_key.as_deref(), Some("from-env"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn trusted_proxies_default_and_reject_garbage() {
        let map = base_map();
        assert_eq!(Config::from_map(&map).unwrap().trusted_proxies.len(), 2);
        let mut bad = base_map();
        bad.insert("TRUSTED_PROXIES".into(), "my-proxy".into());
        assert!(Config::from_map(&bad).is_err());
    }
}
