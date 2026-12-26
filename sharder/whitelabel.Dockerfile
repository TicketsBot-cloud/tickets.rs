# Build container
FROM rust:1.100-trixie AS builder

WORKDIR /tmp/compile

COPY . .

RUN set -eux && \
    cargo build --release --locked --bin whitelabel --no-default-features --features whitelabel,skip-initial-guild-creates,use-sentry,metrics

# Prod container
FROM debian:trixie-slim

RUN set -eux && \
    apt-get update && \
    apt-get upgrade -y && \
    apt-get install -y --no-install-recommends "libssl3t64=3.5.*" "tini=0.19.*" && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -m -u 1000 container

COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /tmp/compile/target/release/whitelabel /srv/sharder/sharder
COPY ./sharder/entrypoint.sh /entrypoint.sh

USER 1000
WORKDIR /srv/sharder

ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["/bin/bash", "/entrypoint.sh"]
