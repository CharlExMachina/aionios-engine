FROM rust:1.99.1-slim-bookworm
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    libvulkan1 mesa-vulkan-drivers vulkan-tools vulkan-validationlayers \
    libwayland-dev libasound2-dev pkg-config glslc weston ffmpeg mediainfo nodejs ca-certificates time git procps \
    && rm -rf /var/lib/apt/lists/*
RUN rustup target add wasm32-unknown-unknown
ENV XDG_RUNTIME_DIR=/tmp
WORKDIR /code
