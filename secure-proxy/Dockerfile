# Build container
FROM rust:1.100-trixie AS builder

WORKDIR /tmp/compile

COPY . .

RUN set -eux && \
    cargo build --release --locked --bin secure-proxy

# Prod container
FROM debian:trixie-slim

RUN set -eux && \
    apt-get update && \
    apt-get upgrade -y && \
    rm -rf /var/lib/apt/lists/* && \
    useradd -m -u 1000 container

COPY --from=builder /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /tmp/compile/target/release/secure-proxy /srv/proxy/secure-proxy

USER 1000
WORKDIR /srv/proxy

CMD ["/srv/proxy/secure-proxy"]
