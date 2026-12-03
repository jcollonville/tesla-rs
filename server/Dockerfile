# syntax=docker/dockerfile:1

# Tailsa web build (`/dist` of ghcr.io/jcollonville/tailsa-web), pinned by digest
# in web.lock and passed by CI: --build-arg TAILSA_WEB_IMAGE="$(grep -v '^#' web.lock)".
# The default builds an image without Tailsa; /app then says so.
ARG TAILSA_WEB_IMAGE=scratch
FROM ${TAILSA_WEB_IMAGE} AS web

FROM rust:1.100.1-bookworm AS build
WORKDIR /src
# Reported by /api/v1/info. CI passes the commit sha.
ARG TESLA_LOGGER_REVISION=unknown
ENV TESLA_LOGGER_REVISION=${TESLA_LOGGER_REVISION}
COPY . .
RUN cargo build --release --locked -p tesla-logger

FROM debian:bookworm-slim
# Client only, from the signed PostgreSQL repo, so it matches the Postgres 17 server.
# curl is removed after the key is fetched.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && install -d /usr/share/postgresql-common/pgdg \
    && curl -fsSL -o /usr/share/postgresql-common/pgdg/apt.postgresql.org.asc \
        https://www.postgresql.org/media/keys/ACCC4CF8.asc \
    && echo "deb [signed-by=/usr/share/postgresql-common/pgdg/apt.postgresql.org.asc] https://apt.postgresql.org/pub/repos/apt bookworm-pgdg main" \
        > /etc/apt/sources.list.d/pgdg.list \
    && apt-get update \
    && apt-get install -y --no-install-recommends postgresql-client-17 \
    && apt-get purge -y curl \
    && apt-get autoremove -y \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home --home-dir /data logger \
    && chown -R logger:logger /data
RUN --mount=type=bind,from=web,source=/,target=/tmp/tailsa-web \
    if [ -f /tmp/tailsa-web/dist/index.html ]; then \
        mkdir -p /usr/share/tailsa && cp -R /tmp/tailsa-web/dist /usr/share/tailsa/web; \
    fi
COPY --from=build /src/target/release/tesla-logger /usr/local/bin/tesla-logger
USER logger
WORKDIR /data
EXPOSE 4000
ENV TESLA_LISTEN_ADDR=0.0.0.0:4000
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s --retries=3 \
    CMD ["tesla-logger", "healthcheck", "--url", "http://127.0.0.1:4000/healthz"]
ENTRYPOINT ["tesla-logger"]
CMD ["serve"]
