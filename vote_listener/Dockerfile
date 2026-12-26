# Build container
FROM rust:1.100-trixie AS builder

WORKDIR /tmp/compile

COPY . .

RUN set -eux && \
    cargo build --release --locked --bin vote_listener

# Prod container
FROM debian:trixie-slim

RUN set -eux && \
    apt-get update && \
    apt-get upgrade -y && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -m -u 1000 container

COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /tmp/compile/target/release/vote_listener /srv/vote_listener/vote_listener

USER 1000
WORKDIR /srv/vote_listener

CMD ["/srv/vote_listener/vote_listener"]
