#!/usr/bin/env sh
set -eu

REPO="${GEM2OBS_REPO:-TheMagicianDev/gem2obs}"
BIN_NAME="gem2obs"
VERSION="${GEM2OBS_VERSION:-}"
INSTALL_DIR="${GEM2OBS_INSTALL_DIR:-$HOME/.local/bin}"

usage() {
  cat <<EOF
Install ${BIN_NAME} from GitHub Releases (macOS / Linux).

Usage:
  install.sh [--version vX.Y.Z] [--dir /path/to/bin]

Options:
  -v, --version <TAG>   Release tag to install (default: latest)
  -d, --dir <DIR>       Install directory (default: \$HOME/.local/bin)
  -h, --help            Show this help message

Environment variables:
  GEM2OBS_REPO          GitHub repository owner/name (default: TheMagicianDev/gem2obs)
  GEM2OBS_VERSION       Same as --version
  GEM2OBS_INSTALL_DIR   Same as --dir
EOF
}

log() {
  printf '%s\n' "$*"
}

err() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "required command not found: $1"
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    -v|--version)
      [ "$#" -ge 2 ] || err "missing value for $1"
      VERSION="$2"
      shift 2
      ;;
    -d|--dir)
      [ "$#" -ge 2 ] || err "missing value for $1"
      INSTALL_DIR="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      err "unknown option: $1 (run with --help for usage)"
      ;;
  esac
done

need_cmd curl
need_cmd tar

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
  Darwin)
    case "$ARCH" in
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      x86_64|amd64)  TARGET="x86_64-apple-darwin" ;;
      *) err "unsupported macOS architecture: $ARCH" ;;
    esac
    ;;
  Linux)
    case "$ARCH" in
      aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
      x86_64|amd64)  TARGET="x86_64-unknown-linux-gnu" ;;
      *) err "unsupported Linux architecture: $ARCH" ;;
    esac
    ;;
  *)
    err "unsupported operating system: $OS (supported: macOS, Linux)"
    ;;
esac

if [ -z "$VERSION" ]; then
  log "Fetching latest release tag for ${REPO}..."
  VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' \
    | head -n 1)"
  [ -n "$VERSION" ] || err "could not determine latest release tag from GitHub (specify --version vX.Y.Z)"
fi

ARCHIVE="${BIN_NAME}-${VERSION}-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"

TMP_DIR="$(mktemp -d 2>/dev/null || mktemp -d -t gem2obs)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

log "Downloading ${ARCHIVE}..."
curl -fsSL "${BASE_URL}/${ARCHIVE}" -o "${TMP_DIR}/${ARCHIVE}"
curl -fsSL "${BASE_URL}/SHA256SUMS.txt" -o "${TMP_DIR}/SHA256SUMS.txt"

verify_checksum() {
  expected="$(awk -v file="$ARCHIVE" '$2 == file || $2 == "*" file { print $1; exit }' "${TMP_DIR}/SHA256SUMS.txt")"
  [ -n "$expected" ] || err "checksum entry for ${ARCHIVE} not found in SHA256SUMS.txt"

  if command -v sha256sum >/dev/null 2>&1; then
    actual="$(sha256sum "${TMP_DIR}/${ARCHIVE}" | awk '{ print $1 }')"
  elif command -v shasum >/dev/null 2>&1; then
    actual="$(shasum -a 256 "${TMP_DIR}/${ARCHIVE}" | awk '{ print $1 }')"
  else
    log "warning: neither sha256sum nor shasum found; skipping checksum verification"
    return 0
  fi

  if [ "$actual" != "$expected" ]; then
    err "checksum mismatch for ${ARCHIVE} (expected ${expected}, got ${actual})"
  fi
  log "Checksum verified."
}

verify_checksum

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"

EXTRACTED_BIN="${TMP_DIR}/${BIN_NAME}-${VERSION}-${TARGET}/${BIN_NAME}"
[ -f "$EXTRACTED_BIN" ] || err "binary not found in archive: ${EXTRACTED_BIN}"

mkdir -p "$INSTALL_DIR"
if [ -w "$INSTALL_DIR" ]; then
  install -m 755 "$EXTRACTED_BIN" "${INSTALL_DIR}/${BIN_NAME}"
else
  command -v sudo >/dev/null 2>&1 || err "cannot write to ${INSTALL_DIR} and sudo is unavailable"
  sudo install -m 755 "$EXTRACTED_BIN" "${INSTALL_DIR}/${BIN_NAME}"
fi

log "Installed ${BIN_NAME} ${VERSION} to ${INSTALL_DIR}/${BIN_NAME}"

case ":${PATH}:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    log ""
    log "Note: ${INSTALL_DIR} is not in your PATH."
    log "Add this line to your shell profile (~/.zshrc or ~/.bashrc):"
    log "  export PATH=\"${INSTALL_DIR}:\$PATH\""
    ;;
esac
