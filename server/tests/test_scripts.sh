#!/usr/bin/env bash
# End-to-end test of install/add-user/remove-user with stubbed system commands.
# Everything runs inside a temp dir; nothing outside is touched.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd -P)"
SRV="$(dirname "$HERE")"
T="$(mktemp -d)"
trap 'rm -rf "$T"' EXIT
mkdir -p "$T/stub" "$T/etc/xray"
pass=0; fail=0
ok()  { pass=$((pass+1)); printf 'ok   %s\n' "$1"; }
bad() { fail=$((fail+1)); printf 'FAIL %s\n' "$1"; }
check() { local d="$1"; shift; if "$@" >/dev/null 2>&1; then ok "$d"; else bad "$d"; fi; }
nocheck() { local d="$1"; shift; if "$@" >/dev/null 2>&1; then bad "$d"; else ok "$d"; fi; }

# ---- stubs
stub() { printf '#!/usr/bin/env bash\n%s\n' "$2" >"$T/stub/$1"; chmod +x "$T/stub/$1"; }
stub xray 'case "$1" in
 x25519) if [[ "${X25519_FMT:-new}" == old ]]; then printf "Private key: PRIVKEYoldAAAA\nPublic key: PUBKEYoldAAAA\n"; else printf "PrivateKey: PRIVKEYnewBBBB\nPassword: PUBKEYnewBBBB\nHash32: HHHH\n"; fi ;;
 version) echo "Xray 99.0.0 (stub)" ;;
 run) [[ "${STUB_XRAY_FAIL:-0}" != 1 ]] && jq -e ".inbounds[0].port" "$4" >/dev/null && echo "Configuration OK." ;;
esac'
stub systemctl 'echo "systemctl $*" >>"$T_LOG"
case "$1" in
 show) echo nobody ;;
 is-active) [[ "${*: -1}" != firewalld ]] ;;
 restart) if [[ "$2" == xray && -e "$T_FAILFLAG" ]]; then rm -f "$T_FAILFLAG"; exit 1; fi ;;
esac'
for c in ufw apt-get groupadd useradd sysctl modprobe; do stub "$c" 'echo "'"$c"' $*" >>"$T_LOG"; [[ "'"$c"' $1" == "ufw status" ]] && echo "Status: inactive"; exit 0'; done
stub sshd 'echo "port 2222"'
stub qrencode 'echo "[QR:${*: -1}]" | cut -c1-40'
stub curl 'echo 198.51.100.4'
export T_LOG="$T/log" T_FAILFLAG="$T/failflag"; : >"$T_LOG"
export PATH="$T/stub:$PATH"
export AEGIS_STATE_DIR="$T/etc/aegis" XRAY_CONF="$T/etc/xray/config.json" XRAY_BIN="$T/stub/xray" \
  CLIENTS_DIR="$T/clients" AEGIS_LOCK="$T/lock" AEGIS_INSTALL_DIR="$T/opt" BIN_LINK_DIR="$T/bin" \
  SYSTEMD_DIR="$T/systemd" SYSCTL_DIR="$T/sysctl" NO_COLOR=1 SSH_CONNECTION="1.1.1.1 5555 2.2.2.2 2200"
mkdir -p "$T/bin" "$T/systemd" "$T/sysctl"
unset SERVER_IP XRAY_PORT REALITY_DEST || true

I="$SRV/install.sh"; A="$SRV/add-user.sh"; R="$SRV/remove-user.sh"
cfg() { jq -r "$1" "$XRAY_CONF"; }
st()  { jq -r "$1" "$AEGIS_STATE_DIR/state.json"; }

# ---- syntax / help
for f in install.sh add-user.sh remove-user.sh aegis-lib.sh; do check "bash -n $f" bash -n "$SRV/$f"; done
check "install --help" bash "$I" --help
check "add-user --help" bash "$A" --help
nocheck "install unknown flag" bash "$I" --bogus

# ---- fresh install
bash "$I" >"$T/out1" 2>&1 || { cat "$T/out1"; bad "fresh install exit"; }
check "config valid json" jq -e . "$XRAY_CONF"
check "port 443" test "$(cfg .inbounds[0].port)" = 443
check "flow vision x2" test "$(cfg '[.inbounds[0].settings.clients[].flow]|unique|join(",")')" = xtls-rprx-vision
check "2 users in config" test "$(cfg '.inbounds[0].settings.clients|length')" = 2
check "reality privkey (new fmt)" test "$(cfg .inbounds[0].streamSettings.realitySettings.privateKey)" = PRIVKEYnewBBBB
check "pbk in state (Password field)" test "$(st .public_key)" = PUBKEYnewBBBB
check "dest default" test "$(cfg .inbounds[0].streamSettings.realitySettings.dest)" = www.microsoft.com:443
check "serverNames default" test "$(cfg '.inbounds[0].streamSettings.realitySettings.serverNames[0]')" = www.microsoft.com
check "shortIds == 2" test "$(cfg '.inbounds[0].streamSettings.realitySettings.shortIds|length')" = 2
check "blackhole+freedom outbounds" test "$(cfg '[.outbounds[].protocol]|join(",")')" = freedom,blackhole
check "bittorrent+private blocked" test "$(cfg '.routing.rules|length')" = 2
check "sniffing on" test "$(cfg .inbounds[0].sniffing.enabled)" = true
check "state mode 600" test "$(stat -c %a "$AEGIS_STATE_DIR/state.json")" = 600
check "client file me.txt mode 600" test "$(stat -c %a "$CLIENTS_DIR/me.txt")" = 600
check "client dir exists" test -s "$CLIENTS_DIR/girlfriend.txt"
check "IP detected via curl" test "$(st .server_ip)" = 198.51.100.4
check "sub.json has no private key" test "$(jq 'has("private_key")' "$AEGIS_STATE_DIR/sub.json")" = false
check "unit has port 2096" grep -q -- '--port 2096' "$T/systemd/aegis-sub.service"
check "no unreplaced @ placeholders" bash -c "! grep -q '@[A-Z_]*@' '$T/systemd/aegis-sub.service'"
check "bbr conf" grep -q bbr "$T/sysctl/99-aegis-bbr.conf"
check "ufw allows ssh 2222 and conn port 2200" bash -c "grep -q 'ufw allow 2222/tcp' '$T_LOG' && grep -q 'ufw allow 2200/tcp' '$T_LOG'"
check "ufw allows 443 and 2096" bash -c "grep -q 'ufw allow 443/tcp' '$T_LOG' && grep -q 'ufw allow 2096/tcp' '$T_LOG'"
check "ufw enabled AFTER allow rules" bash -c "[[ \$(grep -n 'ufw allow' '$T_LOG' | tail -1 | cut -d: -f1) -lt \$(grep -n 'ufw --force enable' '$T_LOG' | cut -d: -f1) ]]"
check "xray restarted+enabled" bash -c "grep -q 'systemctl restart xray' '$T_LOG' && grep -q 'systemctl enable xray' '$T_LOG'"
check "output has vless link" grep -q '^vless://.*flow=xtls-rprx-vision.*pbk=PUBKEYnewBBBB' "$T/out1"
check "QR printed" grep -q '^\[QR:vless' "$T/out1"
check "helpers installed" test -x "$T/opt/add-user.sh"
check "bin symlink" test -L "$T/bin/aegis-add-user"

# link in file must equal what python builds
exp="$(python3 -I "$SRV/aegis-sub.py" link --state "$AEGIS_STATE_DIR/state.json" --user me)"
check "client file == generated link" test "$(head -n1 "$CLIENTS_DIR/me.txt")" = "$exp"
# the user's uuid in the link matches config
uuid_me="$(st .users.me.uuid)"
check "uuid in xray clients" jq -e --arg u "$uuid_me" '.inbounds[0].settings.clients[]|select(.id==$u and .email=="me")' "$XRAY_CONF"

# ---- idempotence
before="$(cat "$AEGIS_STATE_DIR/state.json")"
bash "$I" >"$T/out2" 2>&1 || { cat "$T/out2"; bad "re-run exit"; }
check "re-run keeps state byte-identical" test "$(cat "$AEGIS_STATE_DIR/state.json")" = "$before"
check "re-run says reusing" grep -q 'Reusing existing keys' "$T/out2"

# ---- port / dest override on re-run keep creds
XRAY_PORT=8444 REALITY_DEST=www.apple.com:443 bash "$I" >/dev/null 2>&1
check "port override applied" test "$(cfg .inbounds[0].port)" = 8444
check "dest override applied" test "$(cfg .inbounds[0].streamSettings.realitySettings.serverNames[0])" = www.apple.com
check "uuid unchanged after override" test "$(st .users.me.uuid)" = "$uuid_me"
bash "$I" >/dev/null 2>&1   # port stays 8444 (from state)
check "port persisted from state" test "$(cfg .inbounds[0].port)" = 8444
XRAY_PORT=443 REALITY_DEST=www.microsoft.com:443 bash "$I" >/dev/null 2>&1

# ---- --force
bash "$I" --force >"$T/out3" 2>&1 || { cat "$T/out3"; bad "force exit"; }
check "--force rotates uuid" test "$(st .users.me.uuid)" != "$uuid_me"
check "--force keeps names" test "$(st '.users|keys|join(",")')" = "girlfriend,me"
check "--force wrote backup" bash -c "ls '$AEGIS_STATE_DIR'/state.json.bak-* >/dev/null"

# ---- old x25519 format + validation
X25519_FMT=old bash "$I" --force >/dev/null 2>&1
check "old x25519 format parsed" test "$(st .public_key)" = PUBKEYoldAAAA
nocheck "bad XRAY_PORT rejected" env XRAY_PORT=99999 bash "$I"
nocheck "bad dest rejected" env 'REALITY_DEST=evil;rm' bash "$I"
nocheck "same port sub/xray rejected" env XRAY_PORT=2096 bash "$I"

# ---- --no-sub
bash "$I" --no-sub >"$T/out4" 2>&1
check "--no-sub: no sub url in output" bash -c "! grep -q 'Subscription URL' '$T/out4'"
check "--no-sub: sub.json removed" test ! -e "$AEGIS_STATE_DIR/sub.json"
check "--no-sub persisted" bash -c "bash '$I' >/dev/null 2>&1; [[ \$(jq -r .sub_enabled '$AEGIS_STATE_DIR/state.json') == false ]]"
bash "$I" --sub >/dev/null 2>&1
check "--sub re-enables" test -e "$AEGIS_STATE_DIR/sub.json"

# ---- add-user
for bad_name in "" "a b" "../x" 'a;b' "$(printf 'x%.0s' {1..33})" 'ю'; do
  nocheck "add-user rejects '${bad_name:0:12}'" bash "$A" "$bad_name"
done
bash "$A" alice >"$T/out5" 2>&1 || { cat "$T/out5"; bad "add alice"; }
check "alice in config" jq -e '.inbounds[0].settings.clients[]|select(.email=="alice")' "$XRAY_CONF"
check "alice in state w/ token>=32" test "$(st '.users.alice.token|length')" -ge 32
check "alice sid in config shortIds" jq -e --arg s "$(st .users.alice.short_id)" '.inbounds[0].streamSettings.realitySettings.shortIds|index($s)' "$XRAY_CONF"
check "alice client file" test -s "$CLIENTS_DIR/alice.txt"
check "alice in sub.json" jq -e '.users.alice' "$AEGIS_STATE_DIR/sub.json"
nocheck "duplicate refused" bash "$A" alice
check "duplicate left config unchanged (3 clients)" test "$(cfg '.inbounds[0].settings.clients|length')" = 3

# ---- rollback: xray -test fails
cp "$XRAY_CONF" "$T/conf.before"; cp "$AEGIS_STATE_DIR/state.json" "$T/state.before"
STUB_XRAY_FAIL=1 bash "$A" bob >/dev/null 2>&1 && bad "bob should fail" || ok "add-user fails when xray -test fails"
check "config untouched after test failure" cmp -s "$XRAY_CONF" "$T/conf.before"
check "state untouched after test failure" cmp -s "$AEGIS_STATE_DIR/state.json" "$T/state.before"
# ---- rollback: restart fails
touch "$T_FAILFLAG"
bash "$A" carol >/dev/null 2>&1 && bad "carol should fail" || ok "add-user fails when restart fails"
check "config rolled back after restart failure" cmp -s "$XRAY_CONF" "$T/conf.before"
check "state untouched after restart failure" cmp -s "$AEGIS_STATE_DIR/state.json" "$T/state.before"
check "no carol client file" test ! -e "$CLIENTS_DIR/carol.txt"

# ---- remove-user
nocheck "remove unknown refused" bash "$R" nobody
nocheck "remove invalid name refused" bash "$R" 'a/b'
bash "$R" alice >/dev/null 2>&1 || bad "remove alice"
check "alice gone from config" bash -c "! jq -e '.inbounds[0].settings.clients[]|select(.email==\"alice\")' '$XRAY_CONF'"
check "alice gone from state/sub" bash -c "! jq -e '.users.alice' '$AEGIS_STATE_DIR/state.json' && ! jq -e '.users.alice' '$AEGIS_STATE_DIR/sub.json'"
check "alice client file removed" test ! -e "$CLIENTS_DIR/alice.txt"
check "alice shortId removed" test "$(cfg '.inbounds[0].streamSettings.realitySettings.shortIds|length')" = 2
bash "$R" girlfriend >/dev/null 2>&1
nocheck "last user cannot be removed" bash "$R" me

# ---- DRY_RUN on add/remove changes nothing
cp "$XRAY_CONF" "$T/conf.before"; cp "$AEGIS_STATE_DIR/state.json" "$T/state.before"
DRY_RUN=1 bash "$A" dry1 >"$T/out6" 2>&1 || { cat "$T/out6"; bad "dry add"; }
check "dry-run add prints actions" grep -q DRY-RUN "$T/out6"
check "dry-run add changed nothing" bash -c "cmp -s '$XRAY_CONF' '$T/conf.before' && cmp -s '$AEGIS_STATE_DIR/state.json' '$T/state.before' && [[ ! -e '$CLIENTS_DIR/dry1.txt' ]]"

printf '\n%d passed, %d failed\n' "$pass" "$fail"
[[ $fail -eq 0 ]]
