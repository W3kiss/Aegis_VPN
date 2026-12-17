# shellcheck shell=bash
# Shared helpers for Aegis VPN scripts. Source me; do not execute.
#
# Test/override env (all optional): AEGIS_STATE_DIR, XRAY_CONF, XRAY_BIN,
# CLIENTS_DIR, AEGIS_LOCK, AEGIS_SKIP_ROOT=1, DRY_RUN=1, NO_COLOR=1

umask 077

AEGIS_HOME="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd -P)"
AEGIS_STATE_DIR="${AEGIS_STATE_DIR:-/etc/aegis}"
STATE_FILE="${AEGIS_STATE_DIR}/state.json"
SUB_FILE="${AEGIS_STATE_DIR}/sub.json"
BACKUP_DIR="${AEGIS_STATE_DIR}/backups"
XRAY_CONF="${XRAY_CONF:-/usr/local/etc/xray/config.json}"
XRAY_BIN="${XRAY_BIN:-/usr/local/bin/xray}"
CLIENTS_DIR="${CLIENTS_DIR:-/root/aegis-clients}"
AEGIS_LOCK="${AEGIS_LOCK:-/run/lock/aegis.lock}"
INBOUND_TAG="vless-reality"
NAME_RE='^[A-Za-z0-9_-]{1,32}$'
DRY_RUN="${DRY_RUN:-0}"

# ---------------------------------------------------------------- logging
if [[ -t 2 && -z "${NO_COLOR:-}" ]]; then
  C_RED=$'\033[31m'; C_GRN=$'\033[32m'; C_YEL=$'\033[33m'
  C_BLU=$'\033[34m'; C_DIM=$'\033[2m'; C_RST=$'\033[0m'
else
  C_RED=''; C_GRN=''; C_YEL=''; C_BLU=''; C_DIM=''; C_RST=''
fi
log_info() { printf '%s[*]%s %s\n' "$C_BLU" "$C_RST" "$*" >&2; }
log_ok()   { printf '%s[+]%s %s\n' "$C_GRN" "$C_RST" "$*" >&2; }
log_warn() { printf '%s[!]%s %s\n' "$C_YEL" "$C_RST" "$*" >&2; }
log_err()  { printf '%s[x]%s %s\n' "$C_RED" "$C_RST" "$*" >&2; }
log_dry()  { printf '%s[DRY-RUN]%s %s\n' "$C_DIM" "$C_RST" "$*" >&2; }
die()      { log_err "$*"; exit 1; }

is_dry() { [[ "$DRY_RUN" == "1" ]]; }

# run CMD...: execute, or only print in DRY_RUN mode. No eval.
run() {
  if is_dry; then
    log_dry "$*"
    return 0
  fi
  "$@"
}

# write_file DEST MODE [OWNER:GROUP] < content   (atomic; honours DRY_RUN)
write_file() {
  local dest="$1" mode="$2" owner="${3:-root:root}" tmp
  if is_dry; then
    cat >/dev/null
    log_dry "write ${dest} (mode ${mode}, owner ${owner})"
    return 0
  fi
  mkdir -p "$(dirname "$dest")"
  tmp="$(mktemp "${dest}.XXXXXX")"
  cat >"$tmp"
  chmod "$mode" "$tmp"
  if [[ $EUID -eq 0 ]]; then
    chown "$owner" "$tmp" 2>/dev/null || chown root:root "$tmp"
  fi
  mv -f "$tmp" "$dest"
}

# --------------------------------------------------------------- checks
require_root() {
  [[ "${AEGIS_SKIP_ROOT:-0}" == "1" || $EUID -eq 0 ]] || die "Run as root (sudo -i)."
}

need_cmd() {
  local c
  for c in "$@"; do
    command -v "$c" >/dev/null 2>&1 || die "Required command not found: $c"
  done
}

validate_name() {
  [[ "${1:-}" =~ $NAME_RE ]] || die "Invalid name '${1:-}': allowed ^[A-Za-z0-9_-]{1,32}\$"
}

acquire_lock() {
  mkdir -p "$(dirname "$AEGIS_LOCK")"
  exec 9>"$AEGIS_LOCK"
  flock -n 9 || die "Another aegis script is running (lock: $AEGIS_LOCK)."
}

# ------------------------------------------------------------- generators
gen_uuid() {
  if [[ -r /proc/sys/kernel/random/uuid ]]; then
    cat /proc/sys/kernel/random/uuid
  else
    uuidgen
  fi
}
gen_token()    { openssl rand -hex 24; }   # 48 chars
gen_short_id() { openssl rand -hex 8; }    # 16 hex chars

now_iso() { date -u +%Y-%m-%dT%H:%M:%SZ; }

# ------------------------------------------------------------ python helper
aegis_py() { python3 -I "${AEGIS_HOME}/aegis-sub.py" "$@"; }

# ------------------------------------------------------------ xray control
xray_service_group() {
  local u g
  u="$(systemctl show -p User --value xray 2>/dev/null || true)"
  [[ -n "$u" ]] || u="nobody"
  g="$(id -gn "$u" 2>/dev/null || true)"
  printf '%s' "${g:-nogroup}"
}

# validate_config FILE -> 0 if xray accepts it
validate_config() {
  local f="$1"
  jq -e . "$f" >/dev/null 2>&1 || { log_err "Not valid JSON: $f"; return 1; }
  if [[ ! -x "$XRAY_BIN" ]]; then
    if is_dry; then log_dry "xray not installed, skipping 'xray run -test'"; return 0; fi
    log_err "xray binary not found: $XRAY_BIN"; return 1
  fi
  if ! "$XRAY_BIN" run -test -config "$f" >&2; then
    log_err "xray rejected the configuration."
    return 1
  fi
}

restart_xray() {
  run systemctl restart xray || return 1
  is_dry && return 0
  sleep 1
  systemctl is-active --quiet xray
}

# commit_config NEWFILE: validate -> back up -> install -> restart; roll back on failure.
commit_config() {
  local new="$1" backup="" grp
  log_info "Validating new config with xray..."
  validate_config "$new" || return 1
  grp="$(xray_service_group)"
  if is_dry; then
    log_dry "backup ${XRAY_CONF}; install new config (640 root:${grp}); systemctl restart xray"
    return 0
  fi
  mkdir -p "$BACKUP_DIR"
  if [[ -f "$XRAY_CONF" ]]; then
    backup="${BACKUP_DIR}/config.json.$(date +%Y%m%d-%H%M%S).$$"
    cp -p "$XRAY_CONF" "$backup"
  fi
  write_file "$XRAY_CONF" 640 "root:${grp}" <"$new"
  if ! restart_xray; then
    log_err "xray failed to (re)start with the new config."
    if [[ -n "$backup" ]]; then
      log_warn "Rolling back to the previous config..."
      cp -p "$backup" "$XRAY_CONF"
      restart_xray || log_err "Rollback restart failed too! Check: journalctl -u xray -n 50"
    else
      rm -f "$XRAY_CONF"
    fi
    return 1
  fi
  # keep the 5 newest backups
  # shellcheck disable=SC2012
  ls -1t "$BACKUP_DIR"/config.json.* 2>/dev/null | tail -n +6 | while IFS= read -r f; do rm -f -- "$f"; done
  log_ok "xray restarted with the new config."
}

# ------------------------------------------------------- state / sub / client
# commit_state NEWSTATE: install state.json (600) and regenerate sub.json
commit_state() {
  local new="$1"
  write_file "$STATE_FILE" 600 root:root <"$new"
  sync_sub_file "$new"
}

sync_sub_file() {
  local sf="$1"
  if [[ "$(jq -r '.sub_enabled' "$sf")" == "true" ]]; then
    jq 'del(.private_key)' "$sf" | write_file "$SUB_FILE" 640 "root:aegis"
  else
    run rm -f "$SUB_FILE"
  fi
}

# emit_client NAME STATEFILE: save client file, print link, sub URL and QR
emit_client() {
  local name="$1" sf="$2" link url
  link="$(aegis_py link --state "$sf" --user "$name")"
  url="$(aegis_py sub-url --state "$sf" --user "$name")"
  {
    printf '%s\n' "$link"
    [[ -z "$url" ]] || printf '\n# Subscription URL (plain HTTP):\n%s\n' "$url"
  } | write_file "${CLIENTS_DIR}/${name}.txt" 600 root:root
  printf '\n%s=== %s ===%s\n' "$C_GRN" "$name" "$C_RST"
  printf 'VLESS link:\n%s\n' "$link"
  [[ -z "$url" ]] || printf 'Subscription URL:\n%s\n' "$url"
  if command -v qrencode >/dev/null 2>&1; then
    qrencode -t ANSIUTF8 -m 1 "$link" || log_warn "qrencode failed"
  else
    log_warn "qrencode not installed, QR skipped."
  fi
  is_dry || printf 'Saved: %s/%s.txt\n' "$CLIENTS_DIR" "$name"
}

# jq edits shared by add/remove (operate on config.json)
config_add_client() { # file uuid name sid
  jq --arg id "$2" --arg email "$3" --arg sid "$4" --arg tag "$INBOUND_TAG" '
    .inbounds |= map(if .tag == $tag then
        .settings.clients += [{id: $id, flow: "xtls-rprx-vision", email: $email}]
        | .streamSettings.realitySettings.shortIds += [$sid]
      else . end)' "$1"
}
config_remove_client() { # file name sid
  jq --arg email "$2" --arg sid "$3" --arg tag "$INBOUND_TAG" '
    .inbounds |= map(if .tag == $tag then
        .settings.clients |= map(select(.email != $email))
        | .streamSettings.realitySettings.shortIds -= [$sid]
      else . end)' "$1"
}

load_state_or_die() {
  [[ -f "$STATE_FILE" ]] || die "No state at $STATE_FILE: run install.sh first."
  jq -e '.users and .public_key and .server_ip' "$STATE_FILE" >/dev/null 2>&1 \
    || die "State file is corrupt: $STATE_FILE"
}
