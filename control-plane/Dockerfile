# Control-plane image: the `armoury` binary and the web app build. Build context: repository root.
# Targets: `dev` (the `okteto up` dev container) and the default runtime image (last stage).
# ponytail: slow Rust rebuilds are the ceiling; cargo-chef caches the dependency layer and the dev
# container keeps a persistent cargo cache. Upgrade path: a remote build cache shared by Okteto and CI.

FROM docker.io/library/rust:1.100.1-bookworm@sha256:06c6f058ead65e977c85a8efe6896e543d0785db44c185831733b58ec74084cd AS chef
RUN cargo install cargo-chef --version 0.1.78 --locked
WORKDIR /src

FROM chef AS planner
COPY Cargo.toml Cargo.lock ./
COPY proto proto
COPY agent-proto agent-proto
COPY agent agent
COPY control-plane control-plane
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS rust-build
ARG CARGO_PROFILE=release
COPY --from=planner /src/recipe.json recipe.json
RUN cargo chef cook --profile "$CARGO_PROFILE" --locked --package armoury --recipe-path recipe.json
COPY Cargo.toml Cargo.lock ./
COPY proto proto
COPY agent-proto agent-proto
COPY agent agent
COPY control-plane control-plane
RUN cargo build --profile "$CARGO_PROFILE" --locked --package armoury \
  && cp "target/$([ "$CARGO_PROFILE" = dev ] && echo debug || echo "$CARGO_PROFILE")/armoury" /armoury

FROM docker.io/library/node:26.15.1-bookworm-slim@sha256:83b11e2ee6dd5f53333df2d3ac948dc22e66696cc9c9ab2070ec87edda58db4b AS web-build
WORKDIR /src/web
COPY web/package.json web/package-lock.json web/.npmrc ./
RUN npm ci --no-audit --no-fund
COPY web/ ./
RUN npm run build

# Syft for central SBOM generation (ARCH7): the release archive of the target architecture, checked
# against the SHA-256 of `syft_<version>_checksums.txt`. mise.toml pins the same version for the tests.
FROM docker.io/library/rust:1.100.1-bookworm@sha256:06c6f058ead65e977c85a8efe6896e543d0785db44c185831733b58ec74084cd AS syft
ARG TARGETARCH
ARG SYFT_VERSION=1.57.2
ARG SYFT_SHA256_AMD64=ad92bd3ec1b94a3df01d4d0aec199afa9c42b72e86da436ff5f837914d32706b
ARG SYFT_SHA256_ARM64=8efe605309c98798e1ee0cffdcf8c05ca26819b4cd44c0b03650f1e963e9bdb6
RUN set -eu; \
  case "$TARGETARCH" in \
    amd64) sum="$SYFT_SHA256_AMD64" ;; \
    arm64) sum="$SYFT_SHA256_ARM64" ;; \
    *) echo "no pinned Syft for $TARGETARCH" >&2; exit 1 ;; \
  esac; \
  archive="syft_${SYFT_VERSION}_linux_${TARGETARCH}.tar.gz"; \
  curl -fsSLo "/tmp/$archive" "https://github.com/anchore/syft/releases/download/v${SYFT_VERSION}/$archive"; \
  echo "$sum  /tmp/$archive" >/tmp/syft.sha256; \
  sha256sum -c /tmp/syft.sha256; \
  tar -xzf "/tmp/$archive" -C /usr/local/bin syft; \
  /usr/local/bin/syft version

# Grype for uniform vulnerability scanning (ARCH7): the release archive of the target architecture,
# checked against the SHA-256 of `grype_<version>_checksums.txt`. mise.toml pins the same version.
FROM docker.io/library/rust:1.100.1-bookworm@sha256:06c6f058ead65e977c85a8efe6896e543d0785db44c185831733b58ec74084cd AS grype
ARG TARGETARCH
ARG GRYPE_VERSION=0.122.1
ARG GRYPE_SHA256_AMD64=f1ba7e2917ee1395618de20a98da0aa7c0fb1788927797651047c50502a37538
ARG GRYPE_SHA256_ARM64=819e5be3d9516432fedb7b6b56df7306c3a16607606dfc05826eefbb00e471da
RUN set -eu; \
  case "$TARGETARCH" in \
    amd64) sum="$GRYPE_SHA256_AMD64" ;; \
    arm64) sum="$GRYPE_SHA256_ARM64" ;; \
    *) echo "no pinned Grype for $TARGETARCH" >&2; exit 1 ;; \
  esac; \
  archive="grype_${GRYPE_VERSION}_linux_${TARGETARCH}.tar.gz"; \
  curl -fsSLo "/tmp/$archive" "https://github.com/anchore/grype/releases/download/v${GRYPE_VERSION}/$archive"; \
  echo "$sum  /tmp/$archive" >/tmp/grype.sha256; \
  sha256sum -c /tmp/grype.sha256; \
  tar -xzf "/tmp/$archive" -C /usr/local/bin grype; \
  /usr/local/bin/grype version

# cosign for offline feed bundles (Story 4.5): the release binary of the target architecture, checked
# against its published SHA-256. mise.toml pins the same version, and mise.lock holds the same sums.
FROM docker.io/library/rust:1.100.1-bookworm@sha256:06c6f058ead65e977c85a8efe6896e543d0785db44c185831733b58ec74084cd AS cosign
ARG TARGETARCH
ARG COSIGN_VERSION=3.1.6
ARG COSIGN_SHA256_AMD64=318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6
ARG COSIGN_SHA256_ARM64=bbb2ebc765f483cf9fac42da8763dddc2b55b350ee12ea0c44a520a6d6d52334
RUN set -eu; \
  case "$TARGETARCH" in \
    amd64) sum="$COSIGN_SHA256_AMD64" ;; \
    arm64) sum="$COSIGN_SHA256_ARM64" ;; \
    *) echo "no pinned cosign for $TARGETARCH" >&2; exit 1 ;; \
  esac; \
  curl -fsSLo /usr/local/bin/cosign "https://github.com/sigstore/cosign/releases/download/v${COSIGN_VERSION}/cosign-linux-${TARGETARCH}"; \
  echo "$sum  /usr/local/bin/cosign" >/tmp/cosign.sha256; \
  sha256sum -c /tmp/cosign.sha256; \
  chmod 0755 /usr/local/bin/cosign; \
  /usr/local/bin/cosign version

# Dev container for `mise run dev`: debug profile, `cargo watch`, source synced to /usr/src/armoury.
FROM chef AS dev
RUN cargo install cargo-watch --version 8.5.3 --locked
COPY --from=web-build /src/web/build /usr/share/armoury/web
COPY --from=syft /usr/local/bin/syft /usr/local/bin/syft
COPY --from=grype /usr/local/bin/grype /usr/local/bin/grype
COPY --from=cosign /usr/local/bin/cosign /usr/local/bin/cosign
ENV CARGO_TARGET_DIR=/var/cache/armoury/target
WORKDIR /usr/src/armoury
EXPOSE 8080
CMD ["cargo", "watch", "--why", "--watch", "control-plane", "--watch", "Cargo.toml", "--watch", "Cargo.lock", "-x", "run --locked --package armoury"]

FROM gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
COPY --from=rust-build /armoury /usr/local/bin/armoury
COPY --from=syft /usr/local/bin/syft /usr/local/bin/syft
COPY --from=grype /usr/local/bin/grype /usr/local/bin/grype
COPY --from=cosign /usr/local/bin/cosign /usr/local/bin/cosign
COPY --from=web-build /src/web/build /usr/share/armoury/web
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/armoury"]
