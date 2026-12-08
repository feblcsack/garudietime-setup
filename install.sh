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

# Parse arguments: <api-key> <api-url>, with optional --yes/-y and
# --vscode-extension=<publisher.name> anywhere
YES=""
EXTENSION=""
POSITIONAL=()
for arg in "$@"; do
    case "$arg" in
        -y|--yes) YES="--yes" ;;
        --vscode-extension=*) EXTENSION="${arg#*=}" ;;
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

# Download straight from the latest release. The GitHub API is rate limited per
# IP address, which a venue full of people sharing one network would exhaust.
DOWNLOAD_URL="https://github.com/${REPO}/releases/latest/download/${ASSET_NAME}"

# Download and extract to temp directory
TEMP_DIR=$(mktemp -d)
trap "rm -rf $TEMP_DIR" EXIT

echo "Downloading GarudieTime setup..."
if ! curl -fsSL "$DOWNLOAD_URL" -o "$TEMP_DIR/$ASSET_NAME"; then
    echo "Error: Could not download $DOWNLOAD_URL"
    echo "Check your internet connection, then run the command again."
    exit 1
fi
tar -xzf "$TEMP_DIR/$ASSET_NAME" -C "$TEMP_DIR"
chmod +x "$TEMP_DIR/$BINARY_NAME"

ARGS=(--key "$API_KEY" --api-url "$API_URL")
if [ -n "$EXTENSION" ]; then
    ARGS+=(--vscode-extension "$EXTENSION")
fi
if [ -n "$YES" ]; then
    ARGS+=("$YES")
    "$TEMP_DIR/$BINARY_NAME" "${ARGS[@]}"
else
    "$TEMP_DIR/$BINARY_NAME" "${ARGS[@]}" </dev/tty
fi
