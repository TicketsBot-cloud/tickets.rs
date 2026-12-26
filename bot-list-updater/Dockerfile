# Build container
FROM rust:1.100-trixie AS builder

WORKDIR /tmp/compile

COPY . .

RUN set -eux && \
    cargo build --release --locked --bin bot_list_updater

# Prod container
FROM debian:trixie-slim

RUN set -eux && \
    apt-get update && \
    apt-get upgrade -y && \
    apt-get install -y --no-install-recommends "libssl3t64=3.5.*" && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -m -u 1000 container

COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /tmp/compile/target/release/bot_list_updater /srv/bot_list_updater/bot_list_updater

USER 1000
WORKDIR /srv/bot_list_updater

CMD ["/srv/bot_list_updater/bot_list_updater"]
