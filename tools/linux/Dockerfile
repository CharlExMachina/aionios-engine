FROM debian:trixie-slim
ARG BLOOD_VERSION=0.0.19
ARG TARGETARCH
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates curl git procps clang lld libc6-dev \
    libvulkan-dev mesa-vulkan-drivers vulkan-validationlayers vulkan-tools \
    libwayland-dev libasound2-dev weston \
    && rm -rf /var/lib/apt/lists/*
RUN set -eu; \
    case "$TARGETARCH" in \
    arm64) platform=linux-arm64 digest=248d179c4d42c238a05ab8508b5de2c9ee32782290532274e8056393e46d1e90 ;; \
    amd64) platform=linux-x86_64 digest=1ed9c1a22f26a5de04901a0cd2ac4e5dc86fc74dc1151231d30cc01f88a1b9c8 ;; \
    *) echo "no Blood toolchain for $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    archive=/tmp/blood.tar.gz; \
    toolchain=/root/.blood/toolchains/v$BLOOD_VERSION; \
    curl --proto '=https' --tlsv1.2 -fsSL -o "$archive" \
    "https://github.com/anomalyco/blood/releases/download/v$BLOOD_VERSION/blood-$BLOOD_VERSION-$platform.tar.gz"; \
    echo "$digest  $archive" | sha256sum -c -; \
    mkdir -p "$toolchain" /root/.blood/bin; \
    tar -xzf "$archive" -C "$toolchain" --no-same-owner; \
    rm "$archive"; \
    ln -s "toolchains/v$BLOOD_VERSION" /root/.blood/default; \
    ln -s ../default/blood /root/.blood/bin/blood
ENV PATH=/root/.blood/bin:$PATH XDG_RUNTIME_DIR=/tmp
WORKDIR /code
