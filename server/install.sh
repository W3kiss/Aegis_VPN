#!/usr/bin/env bash
# Aegis VPN: Xray (VLESS + Reality + xtls-rprx-vision) server installer.
# Ubuntu 22.04/24.04, Debian 12. Run as root.
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd -P)"
# shellcheck source=aegis-lib.sh
source "${SCRIPT_DIR}/aegis-lib.sh"

# Overridable paths (mostly for testing)
INSTALL_DIR="${AEGIS_INSTALL_DIR:-/opt/aegis}"
BIN_LINK_DIR="${BIN_LINK_DIR:-/usr/local/bin}"
SYSTEMD_DIR="${SYSTEMD_DIR:-/etc/systemd/system}"
SYSCTL_DIR="${SYSCTL_DIR:-/etc/sysctl.d}"
XRAY_INSTALL_URL="https://github.com/XTLS/Xray-install/raw/main/install-release.sh"

usage() {
  cat <<USAGE
Usage: install.sh [options]

Options:
  --force         regenerate x25519 keys, UUIDs, shortIds and sub tokens
                  (existing users are kept by name; old links stop working)
  --no-sub        do not install/run the subscription server (and stop it if present)
  --sub           (re-)enable the subscription server
  --no-firewall   do not touch ufw
  -h, --help      this help

Environment:
  XRAY_PORT           Xray TCP port                        (default 443)
  REALITY_DEST        Reality dest host:port               (default www.microsoft.com:443)
  REALITY_SERVER_NAMES  comma-separated SNI list           (default: host of REALITY_DEST)
  SERVER_IP           public IP or domain                  (default: auto-detect)
  SUB_PORT            subscription server port             (default 2096)
  SSH_PORT            sshd port(s) to allow, space/comma separated (default: auto-detect)
  EXTRA_TCP_PORTS     extra TCP ports to allow in ufw, e.g. "80 8080"
  XRAY_VERSION        pin Xray release, e.g. v25.3.6       (default: latest)
  DRY_RUN=1           print system-changing actions instead of executing them
  NO_COLOR=1          disable colors

Re-running is safe: keys/UUIDs/tokens are kept unless --force is given.
Re-running regenerates config.json from /etc/aegis/state.json.
USAGE
}

FORCE=0; FIREWALL=1; SUB_OPT=""
while [[ $# -gt 0 ]]; do
  case "$1" in
    --force) FORCE=1 ;;
    --no-sub) SUB_OPT=false ;;
    --sub) SUB_OPT=true ;;
    --no-firewall) FIREWALL=0 ;;
    -h|--help) usage; exit 0 ;;
    *) log_err "Unknown option: $1"; usage >&2; exit 2 ;;
  esac
  shift
done

TMPD=""
cleanup() { [[ -z "$TMPD" ]] || rm -rf "$TMPD"; }
trap cleanup EXIT

valid_port() { [[ "${1:-}" =~ ^[0-9]+$ ]] && (( $1 >= 1 && $1 <= 65535 )); }
valid_host() { [[ "${1:-}" =~ ^[A-Za-z0-9.:-]+$ ]]; }

# ------------------------------------------------------------ preflight
preflight() {
  require_root
  is_dry && log_warn "DRY_RUN=1: nothing will be changed."
  need_cmd awk sed grep date mktemp flock
  local osr="${OS_RELEASE_FILE:-/etc/os-release}" id="" ver=""
  if [[ -r "$osr" ]]; then
    id="$(awk -F= '$1=="ID"{gsub(/"/,"",$2); print $2}' "$osr")"
    ver="$(awk -F= '$1=="VERSION_ID"{gsub(/"/,"",$2); print $2}' "$osr")"
  fi
  case "${id}:${ver}" in
    ubuntu:22.04|ubuntu:24.04|debian:12) log_info "OS: ${id} ${ver}" ;;
    *) log_warn "Untested OS '${id} ${ver}' (supported: Ubuntu 22.04/24.04, Debian 12)." ;;
  esac
  command -v apt-get >/dev/null 2>&1 || die "apt-get not found: only Debian/Ubuntu are supported."
  command -v systemctl >/dev/null 2>&1 || die "systemd is required."
}

install_packages() {
  log_info "Installing dependencies..."
  export DEBIAN_FRONTEND=noninteractive
  run apt-get update -qq
  run apt-get install -y -qq --no-install-recommends \
    ca-certificates curl jq unzip openssl python3 qrencode iproute2 util-linux ufw
}

install_xray() {
  if [[ -x "$XRAY_BIN" && -z "${XRAY_VERSION:-}" ]]; then
    log_ok "Xray already installed: $("$XRAY_BIN" version 2>/dev/null | head -n1 || echo unknown)"
    return 0
  fi
  log_info "Installing Xray-core via the official XTLS/Xray-install script..."
  local script args=(install)
  [[ -z "${XRAY_VERSION:-}" ]] || args+=(--version "$XRAY_VERSION")
  if is_dry; then
    log_dry "curl -fsSL ${XRAY_INSTALL_URL} -o <tmp>/install-release.sh"
    log_dry "bash <tmp>/install-release.sh ${args[*]}"
    return 0
  fi
  TMPD="${TMPD:-$(mktemp -d)}"
  script="${TMPD}/install-release.sh"
  curl -fsSL --retry 3 "$XRAY_INSTALL_URL" -o "$script"
  head -n1 "$script" | grep -q '^#!' || die "Downloaded installer looks wrong."
  # The installer itself verifies the .dgst checksum of the release archive.
  bash "$script" "${args[@]}"
  [[ -x "$XRAY_BIN" ]] || die "Xray install finished but $XRAY_BIN is missing."
}

# ---------------------------------------------------------- detection
detect_ip() {
  local u ip
  for u in https://api.ipify.org https://ifconfig.me/ip https://icanhazip.com; do
    ip="$(curl -4 -fsS --max-time 6 "$u" 2>/dev/null | tr -d '[:space:]' || true)"
    if [[ "$ip" =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ ]]; then printf '%s' "$ip"; return 0; fi
  done
  return 1
}

detect_ssh_ports() {
  local ports=""
  if [[ -n "${SSH_PORT:-}" ]]; then
    ports="$(tr ',' ' ' <<<"$SSH_PORT")"
  else
    if command -v sshd >/dev/null 2>&1; then
      ports="$(sshd -T 2>/dev/null | awk '$1=="port"{print $2}' || true)"
    fi
    if [[ -z "$ports" ]] && command -v ss >/dev/null 2>&1; then
      ports="$(ss -tlnpH 2>/dev/null | awk '/sshd/ {n=split($4,a,":"); print a[n]}' || true)"
    fi
    if [[ -n "${SSH_CONNECTION:-}" ]]; then   # port of the session we are in right now
      ports+=" $(awk '{print $4}' <<<"$SSH_CONNECTION")"
    fi
    [[ -n "${ports// /}" ]] || ports=22
  fi
  tr -s ' \n\t' '\n' <<<"$ports" | grep -E '^[0-9]+$' | sort -un
}

port_owner_conflict() { # port: die if a non-xray process listens there
  local port="$1" line
  command -v ss >/dev/null 2>&1 || return 0
  line="$(ss -tlnpH "sport = :${port}" 2>/dev/null || true)"
  [[ -z "$line" ]] && return 0
  grep -q '"xray"' <<<"$line" && return 0
  grep -q 'aegis-sub' <<<"$line" && return 0
  if is_dry; then log_warn "Port ${port} is in use: ${line}"; return 0; fi
  die "TCP port ${port} is already in use by another process: ${line}"
}

# -------------------------------------------------------------- state
parse_x25519() { # stdin: output of 'xray x25519' (old and new formats)
  local out priv pub
  out="$(cat)"
  priv="$(awk -F': *' 'tolower($1) ~ /^private ?key$/ {gsub(/[ \r]/,"",$2); print $2; exit}' <<<"$out")"
  pub="$(awk -F': *' 'tolower($1) ~ /^(public ?key|password)$/ {gsub(/[ \r]/,"",$2); print $2; exit}' <<<"$out")"
  [[ -n "$priv" && -n "$pub" ]] || return 1
  printf '%s\n%s\n' "$priv" "$pub"
}

gen_keypair() {
  local out
  if [[ ! -x "$XRAY_BIN" ]]; then
    is_dry || die "xray binary missing: $XRAY_BIN"
    log_dry "xray not installed: using placeholder keys"
    printf 'DRYRUN_PRIVATE_KEY\nDRYRUN_PUBLIC_KEY\n'
    return 0
  fi
  out="$("$XRAY_BIN" x25519)" || die "xray x25519 failed"
  parse_x25519 <<<"$out" || die "Could not parse 'xray x25519' output."
}

build_state() { # writes new state to $1
  local out="$1" old="" ip port dest names sub sub_port kp priv pub
  [[ ! -f "$STATE_FILE" ]] || old="$STATE_FILE"   # with --force: keep names/settings, rotate creds below

  getold() { if [[ -n "$old" ]]; then jq -r "($1) | select(. != null)" "$old"; fi; }

  port="${XRAY_PORT:-$(getold .port)}";            port="${port:-443}"
  dest="${REALITY_DEST:-$(getold .dest)}";         dest="${dest:-www.microsoft.com:443}"
  if [[ -n "${REALITY_SERVER_NAMES:-}" ]]; then names="$REALITY_SERVER_NAMES"
  elif [[ -n "${REALITY_DEST:-}" || -z "$old" ]]; then names="${dest%:*}"
  else names="$(getold '.server_names | join(",")')"; fi
  sub_port="${SUB_PORT:-$(getold .sub_port)}";     sub_port="${sub_port:-2096}"
  case "$SUB_OPT" in
    true|false) sub="$SUB_OPT" ;;
    *) sub="$(getold .sub_enabled)"; sub="${sub:-true}" ;;
  esac
  ip="${SERVER_IP:-$(getold .server_ip)}"
  if [[ -z "$ip" ]]; then
    log_info "Detecting public IP..."
    if is_dry && ! command -v curl >/dev/null 2>&1; then ip="203.0.113.10"
    else ip="$(detect_ip)" || die "Cannot detect public IP. Set SERVER_IP=1.2.3.4"; fi
  fi

  valid_port "$port" || die "Invalid XRAY_PORT: $port"
  if ! valid_port "$sub_port" || (( sub_port < 1024 )); then die "Invalid SUB_PORT (1024-65535): $sub_port"; fi
  [[ "$sub" == "false" || "$port" != "$sub_port" ]] || die "XRAY_PORT and SUB_PORT must differ."
  [[ "$dest" =~ ^[A-Za-z0-9.-]+:[0-9]{1,5}$ ]] || die "Invalid REALITY_DEST (want host:port): $dest"
  [[ "$names" =~ ^[A-Za-z0-9.,*-]+$ ]] || die "Invalid REALITY_SERVER_NAMES: $names"
  valid_host "$ip" || die "Invalid SERVER_IP: $ip"

  # users: keep existing names, otherwise me + girlfriend
  local user_names
  if [[ -n "$old" ]]; then user_names="$(jq -r '.users | keys_unsorted[]' "$old")"
  else user_names=$'me\ngirlfriend'; fi

  if [[ -n "$old" && $FORCE -eq 0 ]]; then
    priv="$(jq -r .private_key "$old")"; pub="$(jq -r .public_key "$old")"
    [[ -n "$priv" && -n "$pub" ]] || die "State file has no keys; use --force."
    log_ok "Reusing existing keys and users from $STATE_FILE"
    jq --argjson port "$port" --arg dest "$dest" --arg names "$names" --arg ip "$ip" \
       --argjson sub "$sub" --argjson sub_port "$sub_port" '
      .port = $port | .dest = $dest | .server_names = ($names | split(","))
      | .server_ip = $ip | .sub_enabled = $sub | .sub_port = $sub_port' "$old" >"$out"
    return 0
  fi

  [[ -z "$old" ]] || { log_warn "--force: rotating keys, UUIDs, shortIds and tokens."; }
  kp="$(gen_keypair)"; priv="$(sed -n 1p <<<"$kp")"; pub="$(sed -n 2p <<<"$kp")"
  local users_json='{}' n
  while IFS= read -r n; do
    [[ -n "$n" ]] || continue
    users_json="$(jq --arg n "$n" --arg u "$(gen_uuid)" --arg s "$(gen_short_id)" \
      --arg t "$(gen_token)" --arg c "$(now_iso)" \
      '.[$n] = {uuid: $u, short_id: $s, token: $t, created: $c}' <<<"$users_json")"
  done <<<"$user_names"
  jq -n --argjson port "$port" --arg dest "$dest" --arg names "$names" --arg ip "$ip" \
    --argjson sub "$sub" --argjson sub_port "$sub_port" --arg priv "$priv" --arg pub "$pub" \
    --argjson users "$users_json" '{
      version: 1, server_ip: $ip, port: $port, dest: $dest,
      server_names: ($names | split(",")), private_key: $priv, public_key: $pub,
      sub_enabled: $sub, sub_port: $sub_port, profile_title: "Aegis VPN",
      remark_prefix: "Aegis", users: $users }' >"$out"
}

render_config() { # state file -> stdout
  jq --arg tag "$INBOUND_TAG" '{
    log: {loglevel: "warning"},
    inbounds: [{
      tag: $tag, listen: "0.0.0.0", port: .port, protocol: "vless",
      settings: {
        clients: [.users | to_entries[] | {id: .value.uuid, flow: "xtls-rprx-vision", email: .key}],
        decryption: "none"
      },
      streamSettings: {
        network: "tcp", security: "reality",
        realitySettings: {
          show: false, dest: .dest, xver: 0, serverNames: .server_names,
          privateKey: .private_key, shortIds: [.users[].short_id]
        }
      },
      sniffing: {enabled: true, destOverride: ["http", "tls", "quic"], routeOnly: true}
    }],
    outbounds: [
      {tag: "direct", protocol: "freedom"},
      {tag: "block", protocol: "blackhole"}
    ],
    routing: {
      domainStrategy: "IPIfNonMatch",
      rules: [
        {type: "field", ip: ["geoip:private"], outboundTag: "block"},
        {type: "field", protocol: ["bittorrent"], outboundTag: "block"}
      ]
    }
  }' "$1"
}

# ------------------------------------------------------ system tuning
setup_bbr() {
  log_info "Enabling BBR..."
  printf 'net.core.default_qdisc=fq\nnet.ipv4.tcp_congestion_control=bbr\n' \
    | write_file "${SYSCTL_DIR}/99-aegis-bbr.conf" 644 root:root
  is_dry || { modprobe tcp_bbr 2>/dev/null || true; }
  run sysctl -q -p "${SYSCTL_DIR}/99-aegis-bbr.conf" || log_warn "sysctl failed (container without BBR support?)"
  if ! is_dry; then
    local cc; cc="$(sysctl -n net.ipv4.tcp_congestion_control 2>/dev/null || true)"
    if [[ "$cc" == "bbr" ]]; then log_ok "BBR active."
    else log_warn "BBR not active (current: ${cc:-unknown}); kernel/VPS may not support it."; fi
  fi
}

setup_firewall() {
  local ports=() p ssh_ports
  ssh_ports="$(detect_ssh_ports)"
  if systemctl is-active --quiet firewalld 2>/dev/null; then
    log_warn "firewalld is active: ufw skipped. Open TCP ${XRAY_PORT_FINAL} manually."; return 0
  fi
  log_info "Configuring ufw (SSH: $(tr '\n' ' ' <<<"$ssh_ports"))..."
  while IFS= read -r p; do ports+=("$p"); done <<<"$ssh_ports"
  ports+=("$XRAY_PORT_FINAL")
  [[ "$SUB_FINAL" != "true" ]] || ports+=("$SUB_PORT_FINAL")
  for p in ${EXTRA_TCP_PORTS:-}; do valid_port "$p" && ports+=("$p"); done
  # rules first, enable last: SSH is always allowed before ufw can become active
  for p in "${ports[@]}"; do run ufw allow "${p}/tcp"; done
  if is_dry || ! LC_ALL=C ufw status | grep -q '^Status: active'; then
    log_warn "ufw is/was inactive: enabling with default 'deny incoming'."
    run ufw --force enable
  else
    run ufw reload
  fi
}

ensure_aegis_user() {
  getent group aegis >/dev/null 2>&1 || run groupadd --system aegis
  getent passwd aegis >/dev/null 2>&1 \
    || run useradd --system --no-create-home --shell /usr/sbin/nologin -g aegis aegis
}

install_helpers() {
  log_info "Installing helper scripts to ${INSTALL_DIR}..."
  run install -d -m 755 "$INSTALL_DIR"
  local f
  for f in aegis-lib.sh aegis-sub.py add-user.sh remove-user.sh; do
    run install -m 755 "${SCRIPT_DIR}/${f}" "${INSTALL_DIR}/${f}"
  done
  run ln -sf "${INSTALL_DIR}/add-user.sh" "${BIN_LINK_DIR}/aegis-add-user"
  run ln -sf "${INSTALL_DIR}/remove-user.sh" "${BIN_LINK_DIR}/aegis-remove-user"
}

setup_sub_service() {
  if [[ "$SUB_FINAL" != "true" ]]; then
    log_info "Subscription server disabled (--no-sub)."
    if [[ -f "${SYSTEMD_DIR}/aegis-sub.service" ]]; then
      run systemctl disable --now aegis-sub || true
    fi
    return 0
  fi
  log_info "Setting up subscription server on port ${SUB_PORT_FINAL}..."
  port_owner_conflict "$SUB_PORT_FINAL"
  sed -e "s|@INSTALL_DIR@|${INSTALL_DIR}|g" -e "s|@STATE_DIR@|${AEGIS_STATE_DIR}|g" \
      -e "s|@SUB_PORT@|${SUB_PORT_FINAL}|g" "${SCRIPT_DIR}/aegis-sub.service" \
    | write_file "${SYSTEMD_DIR}/aegis-sub.service" 644 root:root
  run systemctl daemon-reload
  run systemctl enable aegis-sub >/dev/null
  run systemctl restart aegis-sub
}

# ------------------------------------------------------------------ main
main() {
  preflight
  acquire_lock
  install_packages
  install_xray
  need_cmd jq openssl python3
  is_dry || { [[ -x "$XRAY_BIN" ]] || die "Xray not found at $XRAY_BIN"; }

  TMPD="${TMPD:-$(mktemp -d)}"
  ensure_aegis_user
  local grp=root
  if getent group aegis >/dev/null 2>&1; then grp=aegis; fi
  run install -d -m 750 -g "$grp" "$AEGIS_STATE_DIR"

  local new_state="${TMPD}/state.json" new_conf="${TMPD}/config.json"
  [[ -f "$STATE_FILE" && $FORCE -eq 1 ]] && run cp -p "$STATE_FILE" "${STATE_FILE}.bak-$(date +%s)"
  build_state "$new_state"
  XRAY_PORT_FINAL="$(jq -r .port "$new_state")"
  SUB_FINAL="$(jq -r .sub_enabled "$new_state")"
  SUB_PORT_FINAL="$(jq -r .sub_port "$new_state")"
  SNI_FINAL="$(jq -r '.server_names[0]' "$new_state")"
  port_owner_conflict "$XRAY_PORT_FINAL"

  if ! is_dry && command -v curl >/dev/null 2>&1; then
    curl -sS -o /dev/null --max-time 8 "https://${SNI_FINAL}" 2>/dev/null \
      || log_warn "Reality dest ${SNI_FINAL} not reachable from this server; pick another REALITY_DEST."
  fi

  render_config "$new_state" >"$new_conf"
  run mkdir -p "$(dirname "$XRAY_CONF")"
  commit_config "$new_conf" || die "Could not apply Xray config."
  commit_state "$new_state"
  run systemctl enable xray >/dev/null

  install_helpers
  setup_bbr
  if [[ $FIREWALL -eq 1 ]]; then setup_firewall; else log_warn "Firewall untouched (--no-firewall). Open TCP ${XRAY_PORT_FINAL}$([[ "$SUB_FINAL" == true ]] && echo " and ${SUB_PORT_FINAL}")."; fi
  setup_sub_service

  local n
  while IFS= read -r n; do emit_client "$n" "$new_state"; done < <(jq -r '.users | keys_unsorted[]' "$new_state")

  printf '\n'
  log_ok "Done. Xray listens on TCP ${XRAY_PORT_FINAL}. Check: systemctl status xray"
  log_warn "Open TCP ${XRAY_PORT_FINAL}$([[ "$SUB_FINAL" == true ]] && echo " and ${SUB_PORT_FINAL}") in your provider's firewall panel too."
  log_info "Add/remove users: aegis-add-user <name> / aegis-remove-user <name>"
}
main
