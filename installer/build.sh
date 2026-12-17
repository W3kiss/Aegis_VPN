#!/usr/bin/env bash
# Builds the Aegis VPN web installer. Used locally and in CI (ubuntu runner).
# Env: APP_REPO (default W3kiss/Aegis_VPN), APP_ASSET (default Aegis-VPN-Setup.exe),
#      APP_VERSION (default 0.1.0), OUT_FILE (default <repo>/dist/Aegis-VPN-Installer.exe)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
ROOT="$(cd .. && pwd)"

if ! command -v makensis >/dev/null 2>&1; then
  SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"
  $SUDO apt-get update -y
  $SUDO apt-get install -y nsis
fi

APP_REPO="${APP_REPO:-W3kiss/Aegis_VPN}"
APP_ASSET="${APP_ASSET:-Aegis-VPN-Setup.exe}"
APP_VERSION="${APP_VERSION:-0.1.0}"
OUT_FILE="${OUT_FILE:-$ROOT/dist/Aegis-VPN-Installer.exe}"
mkdir -p "$(dirname "$OUT_FILE")"

makensis -V2 -WX \
  "-DAPP_REPO=$APP_REPO" "-DAPP_ASSET=$APP_ASSET" "-DAPP_VERSION=$APP_VERSION" "-DOUT_FILE=$OUT_FILE" \
  aegis-installer.nsi

ls -l "$OUT_FILE"
