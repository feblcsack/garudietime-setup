#!/bin/bash
set -euo pipefail

# This script downloads the GarudieTime installer. It's written in Rust and is
# open source (AGPL-3.0):
# https://github.com/feblcsack/garudietime-setup
#
# Get the full command, with your API key and server, from your GarudieTime
# setup page.

REPO="feblcsack/garudietime-setup"
BINARY_NAME="garudietime_setup"

# Parse arguments: <api-key> <api-url> with optional --yes/-y flag anywhere
YES=""
POSITIONAL=()
for arg in "$@"; do
    case "$arg" in
        -y|--yes) YES="--yes" ;;
        *)        POSITIONAL+=("$arg") ;;
    esac
done

if [ "${#POSITIONAL[@]}" -lt 2 ]; then
    echo "Usage: $0 <api-key> <api-url> [--yes]"
    echo "  curl -fsSL https://raw.githubusercontent.com/$REPO/main/install.sh | bash -s -- YOUR_API_KEY https://YOUR_GARUDIETIME_HOST/api/hackatime/v1"
    echo "Copy the exact command from your GarudieTime setup page."
    exit 1
fi

API_KEY="${POSITIONAL[0]}"
API_URL="${POSITIONAL[1]}"

# Detect OS
OS="$(uname -s)"
case "$OS" in
    Linux*)  OS_NAME="linux" ;;
    Darwin*) OS_NAME="macos" ;;
    *)       echo "Unsupported OS: $OS"; exit 1 ;;
esac

# Detect architecture
ARCH="$(uname -m)"
case "$ARCH" in
    x86_64|amd64)  ARCH_NAME="x86_64" ;;
    arm64|aarch64) ARCH_NAME="aarch64" ;;
    *)             echo "Unsupported architecture: $ARCH"; exit 1 ;;
esac

ASSET_NAME="garudietime_setup-${OS_NAME}-${ARCH_NAME}.tar.gz"

# Get latest release download URL
DOWNLOAD_URL=$(curl -sL "https://api.github.com/repos/${REPO}/releases/latest" \
    | grep "browser_download_url.*${ASSET_NAME}" \
    | cut -d '"' -f 4)

if [ -z "$DOWNLOAD_URL" ]; then
    echo "Error: Could not find release for $ASSET_NAME"
    exit 1
fi

# Download and extract to temp directory
TEMP_DIR=$(mktemp -d)
trap "rm -rf $TEMP_DIR" EXIT

curl -sL "$DOWNLOAD_URL" -o "$TEMP_DIR/$ASSET_NAME"
tar -xzf "$TEMP_DIR/$ASSET_NAME" -C "$TEMP_DIR"
chmod +x "$TEMP_DIR/$BINARY_NAME"

ARGS=(--key "$API_KEY" --api-url "$API_URL")
if [ -n "$YES" ]; then
    ARGS+=("$YES")
    "$TEMP_DIR/$BINARY_NAME" "${ARGS[@]}"
else
    "$TEMP_DIR/$BINARY_NAME" "${ARGS[@]}" </dev/tty
fi
