# Build the test environment without sending game data to an image builder.
# docker build -t aionios-linux - < tools/linux.Dockerfile
FROM rust:1.99.1-slim-bookworm
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    libvulkan1 mesa-vulkan-drivers vulkan-tools ca-certificates time git \
    && rm -rf /var/lib/apt/lists/*
ENV XDG_RUNTIME_DIR=/tmp
WORKDIR /code
