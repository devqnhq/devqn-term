# Everything the end-to-end tests need, so nothing is installed on your computer. Used by docker.sh.
FROM node:22-trixie-slim AS node

FROM rust:1-trixie
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
  && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx
RUN apt-get update && apt-get install -y --no-install-recommends \
    cmake nasm libwebkit2gtk-4.1-dev librsvg2-dev libudev-dev libasound2-dev libxdo-dev libssl-dev \
    webkit2gtk-driver xvfb xauth dbus-x11 gnome-keyring xclip x11-utils x11-apps xterm openssh-server pure-ftpd \
    tigervnc-standalone-server tigervnc-tools xrdp xorgxrdp tftp-hpa iputils-ping traceroute python3-pyftpdlib \
    procps psmisc iproute2 dnsutils fonts-dejavu \
  && rm -rf /var/lib/apt/lists/*
WORKDIR /work
