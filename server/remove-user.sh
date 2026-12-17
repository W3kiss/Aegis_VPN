#!/usr/bin/env bash
# remove-user.sh <name>: remove a VLESS user from Xray + subscription state.
set -euo pipefail
# shellcheck source=aegis-lib.sh
source "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/aegis-lib.sh"

usage() {
  cat <<USAGE
Usage: remove-user.sh <name>

Removes a user (validated config, rollback on failure), revokes the
subscription token and deletes ${CLIENTS_DIR}/<name>.txt.
Refuses to remove the last remaining user.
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
need_cmd jq python3 flock
acquire_lock
load_state_or_die
[[ -f "$XRAY_CONF" ]] || die "Xray config not found: $XRAY_CONF"

jq -e --arg n "$name" '.users | has($n)' "$STATE_FILE" >/dev/null || die "User '$name' does not exist."
[[ "$(jq '.users | length' "$STATE_FILE")" -gt 1 ]] || die "Refusing to remove the last user."

tmpd="$(mktemp -d)"
trap 'rm -rf "$tmpd"' EXIT
sid="$(jq -r --arg n "$name" '.users[$n].short_id' "$STATE_FILE")"

config_remove_client "$XRAY_CONF" "$name" "$sid" >"$tmpd/config.json"
jq --arg n "$name" 'del(.users[$n])' "$STATE_FILE" >"$tmpd/state.json"

commit_config "$tmpd/config.json" || die "Config change failed; nothing was changed."
commit_state "$tmpd/state.json"
run rm -f "${CLIENTS_DIR}/${name}.txt"
log_ok "User '$name' removed; their link and subscription token no longer work."
