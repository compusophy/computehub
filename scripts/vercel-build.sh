#!/usr/bin/env bash
# Vercel's own build of each push to main (vercel.json's buildCommand, through
# Vercel for GitHub: no token anywhere, whoever pushed). The toolchain CI pins
# (Rust 1.96.0 with the wasm targets, the wasm-bindgen CLI Cargo.lock locks,
# binaryen 112, each tarball by its SHA-256), the web build (which fails on a
# leak, so nothing ships), its sizes, then .vercel/output, which Vercel serves
# as it is.
set -euo pipefail
cd "$(dirname "$0")/.."

# Vercel's image has rustup already (its CARGO_HOME is /rust); elsewhere, get it.
if ! command -v rustup >/dev/null 2>&1; then
  curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
fi
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH" RUSTUP_TOOLCHAIN=1.96.0
rustup toolchain install 1.96.0 --profile minimal
rustup target add wasm32-unknown-unknown wasm32-wasip1

# The two tools come as release tarballs from GitHub, where a release's files can be replaced
# unless it was made immutable (binaryen 112's was not). What a visitor runs passes through
# both (the glue is wasm-bindgen's, the wasm is as wasm-opt rewrote it) and nothing after them
# would notice, so each is checked against the SHA-256 pinned here before it is unpacked, and
# anything else stops the build. A wasm-bindgen that Cargo.lock locks to a version with no pin
# stops it too: pin it with the bump, from the release's own word for the file
# (`gh release view <version> -R wasm-bindgen/wasm-bindgen --json assets` gives each digest).
tools=$(mktemp -d)
pinned() { # the tarball at URL $1, whose SHA-256 must be $2, unpacked into $tools
  local file="$tools/${1##*/}" got
  curl -sSfL -o "$file" "$1"
  got=$(sha256sum "$file" | cut -d' ' -f1)
  if [ "$got" != "$2" ]; then
    echo "ERROR: $1 is not the file pinned: its SHA-256 is $got, not $2" >&2
    exit 1
  fi
  tar -xzf "$file" -C "$tools"
}
locked=$(awk -F'"' '{ sub(/\r$/, "") } found && /^version = "/ { print $2; exit } /^name = "wasm-bindgen"$/ { found = 1 }' Cargo.lock)
bindgen="wasm-bindgen-$locked-x86_64-unknown-linux-musl"
case "$locked" in
  0.2.121) bindgen_sha256=3039f38f65fe237b640cf06a140c919ca8d717ec5012146d145d3f27bb4d6b28 ;;
  *)
    echo "ERROR: no SHA-256 is pinned for the wasm-bindgen CLI $locked: add it to scripts/vercel-build.sh" >&2
    exit 1
    ;;
esac
pinned "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$locked/$bindgen.tar.gz" "$bindgen_sha256"
pinned https://github.com/WebAssembly/binaryen/releases/download/version_112/binaryen-version_112-x86_64-linux.tar.gz \
  25a94f8129a532b4d84b6fa305ae630bcbd379d56416c895b3daa48d5fb2523e
export PATH="$tools/$bindgen:$tools/binaryen-version_112/bin:$PATH"

# Vercel builds exactly the commit it cloned, but rewrites vercel.json in its
# clone first, so git calls it changed (every prod build said eeedd98-dirty):
# the build id is that commit, and what git sees differ is printed for the log.
if [ -n "${VERCEL_GIT_COMMIT_SHA:-}" ]; then
  export COMPUSOPHY_BUILD="${VERCEL_GIT_COMMIT_SHA:0:7}"
  # sed reads it all (head would end git with SIGPIPE, which pipefail fails on).
  git status --porcelain | sed -n '1,20s/^/vercel clone differs: /p' || true
fi
bash scripts/build-web.sh
bash scripts/budget.sh
bash scripts/output.sh
