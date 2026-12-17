#!/usr/bin/env bash
# Скачивает sing-box для Linux (только для разработки на Linux; kill switch там не работает).
set -euo pipefail
dest="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/resources"
mkdir -p "$dest"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
url="$(curl -fsSL https://api.github.com/repos/SagerNet/sing-box/releases/latest \
  | grep -Eo 'https://[^"]+linux-amd64\.tar\.gz' | grep -v legacy | head -n1)"
[ -n "$url" ] || { echo "не нашёл архив linux-amd64" >&2; exit 1; }
curl -fsSL "$url" -o "$tmp/sb.tgz"
tar -xzf "$tmp/sb.tgz" -C "$tmp"
install -m 755 "$(find "$tmp" -name sing-box -type f | head -n1)" "$dest/sing-box"
"$dest/sing-box" version
