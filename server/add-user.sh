#!/usr/bin/env bash
# add-user.sh <name>: add a VLESS user to Xray + subscription state.
set -euo pipefail
# shellcheck source=aegis-lib.sh
source "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/aegis-lib.sh"

usage() {
  cat <<USAGE
Usage: add-user.sh <name>

Adds a user (name must match ^[A-Za-z0-9_-]{1,32}\$), updates the Xray config
(validated, with rollback), state, subscription and prints link + QR.
Env: DRY_RUN=1 prints actions without changing the system.
USAGE
}

case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  "") usage >&2; exit 2 ;;
esac
[[ $# -eq 1 ]] || { usage >&2; exit 2; }
name="$1"
validate_name "$name"
require_root
need_cmd jq openssl python3 flock
acquire_lock
load_state_or_die
[[ -f "$XRAY_CONF" ]] || die "Xray config not found: $XRAY_CONF"

if jq -e --arg n "$name" '.users | has($n)' "$STATE_FILE" >/dev/null; then
  die "User '$name' already exists."
fi
if [[ -n "$(jq -r --arg n "$name" --arg tag "$INBOUND_TAG" \
     '.inbounds[] | select(.tag == $tag) | .settings.clients[] | select(.email == $n) | .email' \
     "$XRAY_CONF")" ]]; then
  die "User '$name' already exists in the Xray config."
fi

tmpd="$(mktemp -d)"
trap 'rm -rf "$tmpd"' EXIT
uuid="$(gen_uuid)"; token="$(gen_token)"; sid="$(gen_short_id)"

config_add_client "$XRAY_CONF" "$uuid" "$name" "$sid" >"$tmpd/config.json"
jq --arg n "$name" --arg u "$uuid" --arg t "$token" --arg s "$sid" --arg c "$(now_iso)" \
  '.users[$n] = {uuid: $u, short_id: $s, token: $t, created: $c}' "$STATE_FILE" >"$tmpd/state.json"

commit_config "$tmpd/config.json" || die "Config change failed; nothing was changed."
commit_state "$tmpd/state.json"
log_ok "User '$name' added."
emit_client "$name" "$tmpd/state.json"
