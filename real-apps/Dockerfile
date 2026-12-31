# What the real apps need for a build on Linux: Paron, Swift Build, and the tools of their projects.
# scripts/build-real-apps.sh makes the image. Apple's SDK is not in it.
ARG PARON=paron-linux
FROM $PARON AS paron

FROM swift:6.4
RUN apt-get update && apt-get install -y --no-install-recommends \
        # As in docker/Dockerfile.linux-build.
        curl git build-essential ca-certificates lld-21 llvm-21 unzip bsdextrautils file rsync \
        # CocoaPods, the installs of npm packages, and scripts of the apps.
        ruby ruby-dev libffi-dev libsqlite3-dev zlib1g-dev python3 python3-venv python3-pip python3-setuptools \
        git-lfs gnupg jq openssh-client procps time xz-utils zip \
    && rm -rf /var/lib/apt/lists/*
ARG NODE=24.24.0
RUN cd /tmp && file=node-v$NODE-linux-arm64.tar.xz \
    && curl -fsSLO "https://nodejs.org/dist/v$NODE/$file" \
    && curl -fsSL "https://nodejs.org/dist/v$NODE/SHASUMS256.txt" | grep " $file\$" | sha256sum -c - \
    && tar -xJf "$file" -C /usr/local --strip-components=1 && rm "$file" \
    && npm install -g corepack && corepack enable && gem install --no-document cocoapods -v 1.17.0
ENV CI=1 COCOAPODS_ALLOW_ROOT=1 COCOAPODS_DISABLE_STATS=1 COREPACK_ENABLE_DOWNLOAD_PROMPT=0 EXPO_NO_TELEMETRY=1 \
    LANG=C.UTF-8 LC_ALL=C.UTF-8 SENTRY_DISABLE_AUTO_UPLOAD=true
ARG SWIFT_BUILD
RUN mkdir -p /usr/local/lib/paron && curl -fsSL \
    "https://github.com/matinzd/paron/releases/download/swift-build-$SWIFT_BUILD/swift-build-$SWIFT_BUILD-linux-aarch64.tar.xz" \
    | tar -xJf - -C /usr/local/lib/paron
COPY --from=paron /workspace/target/release/paron /usr/local/bin/paron
