FROM rust:1.100.1-alpine@sha256:2f8c15e04967a212aa08ed42123f793030e0db65b3d5da840b54cc48ef4bd51b
RUN apk --timeout 60 add --no-cache file git
ENV RUSTUP_TOOLCHAIN=1.100.1-x86_64-unknown-linux-musl \
    RUSTUP_AUTO_INSTALL=0
