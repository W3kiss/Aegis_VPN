#!/usr/bin/env python3
"""Aegis VPN helper: VLESS link builder + tiny subscription server (stdlib only).

Commands:
  serve     run the subscription HTTP server
  link      print the vless:// link of one user
  links     print "name<TAB>link" for every user
  sub-url   print the subscription URL of one user (empty if sub disabled)

Data file (state.json / sub.json) schema:
  {"server_ip", "port", "server_names": [...], "public_key", "sub_enabled",
   "sub_port", "profile_title", "remark_prefix",
   "users": {"<name>": {"uuid", "short_id", "token"}}}
"""
import argparse
import base64
import hmac
import ipaddress
import json
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import quote

TOKEN_MIN_LEN = 32


# --------------------------------------------------------------------------
# Link building
# --------------------------------------------------------------------------
def _host(host):
    """Bracket IPv6 literals for use in URLs."""
    try:
        if isinstance(ipaddress.ip_address(host), ipaddress.IPv6Address):
            return "[" + host + "]"
    except ValueError:
        pass
    return host


def build_link(uuid, host, port, sni, pbk, sid, remark, flow="xtls-rprx-vision", fp="chrome"):
    """Return a vless:// share link (Xray "VLESS-XTLS-uTLS-REALITY" format)."""
    q = [
        ("encryption", "none"),
        ("flow", flow),
        ("security", "reality"),
        ("sni", sni),
        ("fp", fp),
        ("pbk", pbk),
        ("sid", sid),
        ("type", "tcp"),
    ]
    query = "&".join("%s=%s" % (k, quote(str(v), safe="")) for k, v in q)
    return "vless://%s@%s:%d?%s#%s" % (
        quote(uuid, safe="-"), _host(host), int(port), query, quote(remark, safe=""))


def user_link(data, name):
    u = data["users"][name]
    prefix = data.get("remark_prefix", "Aegis")
    return build_link(u["uuid"], data["server_ip"], data["port"], data["server_names"][0],
                      data["public_key"], u["short_id"], "%s-%s" % (prefix, name))


def sub_url(data, name):
    if not data.get("sub_enabled"):
        return ""
    return "http://%s:%d/sub/%s" % (_host(data["server_ip"]), int(data["sub_port"]),
                                   data["users"][name]["token"])


def encode_subscription(links):
    """Standard v2ray subscription body: base64 of newline-separated links."""
    return base64.b64encode("\n".join(links).encode("utf-8"))


def profile_title_header(title):
    """Plain ASCII is sent as-is; anything else as 'base64:<b64>' (Happ/v2rayTun style)."""
    try:
        title.encode("ascii")
        if "\r" not in title and "\n" not in title:
            return title
    except UnicodeEncodeError:
        pass
    return "base64:" + base64.b64encode(title.encode("utf-8")).decode("ascii")


def load_data(path):
    if path == "-":
        return json.load(sys.stdin)
    with open(path, "r", encoding="utf-8") as fh:
        return json.load(fh)


# --------------------------------------------------------------------------
# Subscription server
# --------------------------------------------------------------------------
class RateLimiter:
    """Very small per-IP limiter for failed lookups (token guessing)."""

    def __init__(self, limit=30, window=60.0):
        self.limit, self.window = limit, window
        self.fails = {}
        self.lock = threading.Lock()

    def blocked(self, ip):
        now = time.monotonic()
        with self.lock:
            hits = [t for t in self.fails.get(ip, []) if now - t < self.window]
            self.fails[ip] = hits
            return len(hits) >= self.limit

    def fail(self, ip):
        with self.lock:
            self.fails.setdefault(ip, []).append(time.monotonic())


def make_handler(data_path):
    limiter = RateLimiter()

    class Handler(BaseHTTPRequestHandler):
        server_version = "aegis"
        sys_version = ""
        protocol_version = "HTTP/1.1"

        def log_message(self, fmt, *args):
            # never log the token: print only the method and a redacted path
            sys.stderr.write("%s %s %s\n" % (self.client_address[0], self.command,
                                             "/sub/<redacted>" if self.path.startswith("/sub/") else "-"))

        def _send(self, code, body=b"", headers=None):
            self.send_response(code)
            for k, v in (headers or {}).items():
                self.send_header(k, v)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("Connection", "close")
            self.end_headers()
            if self.command != "HEAD":
                self.wfile.write(body)

        def _handle(self):
            ip = self.client_address[0]
            if limiter.blocked(ip):
                return self._send(429, b"too many requests\n")
            path = self.path.split("?", 1)[0]
            parts = path.strip("/").split("/")
            if len(parts) != 2 or parts[0] != "sub" or len(parts[1]) < TOKEN_MIN_LEN:
                limiter.fail(ip)
                return self._send(404, b"not found\n")
            try:
                data = load_data(data_path)
            except (OSError, ValueError) as exc:
                sys.stderr.write("cannot read data file: %s\n" % exc)
                return self._send(503, b"unavailable\n")
            match = None
            for name, u in data.get("users", {}).items():
                # compare every token (constant time per comparison, no early exit)
                if hmac.compare_digest(str(u.get("token", "")).encode(), parts[1].encode()):
                    match = name
            if match is None:
                limiter.fail(ip)
                return self._send(404, b"not found\n")
            body = encode_subscription([user_link(data, match)])
            headers = {
                "Content-Type": "text/plain; charset=utf-8",
                "Profile-Title": profile_title_header(data.get("profile_title", "Aegis VPN")),
                "Profile-Update-Interval": "12",
                # unlimited traffic, no expiry; no accounting is done
                "Subscription-Userinfo": "upload=0; download=0; total=0; expire=0",
            }
            self._send(200, body, headers)

        do_GET = _handle
        do_HEAD = _handle

        def _deny(self):
            self._send(405, b"method not allowed\n", {"Allow": "GET, HEAD"})

        do_POST = do_PUT = do_DELETE = do_PATCH = _deny

    return Handler


def cmd_serve(args):
    srv = ThreadingHTTPServer((args.bind, args.port), make_handler(args.data))
    srv.daemon_threads = True
    srv.timeout = 10
    sys.stderr.write("aegis-sub listening on %s:%d\n" % (args.bind, args.port))
    try:
        srv.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------
def main(argv=None):
    p = argparse.ArgumentParser(prog="aegis-sub.py", description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    sp = p.add_subparsers(dest="cmd", required=True)

    s = sp.add_parser("serve")
    s.add_argument("--data", default="/etc/aegis/sub.json")
    s.add_argument("--bind", default="0.0.0.0")
    s.add_argument("--port", type=int, default=2096)
    s.set_defaults(fn=cmd_serve)

    for name in ("link", "sub-url"):
        s = sp.add_parser(name)
        s.add_argument("--state", required=True, help="JSON file or - for stdin")
        s.add_argument("--user", required=True)
        s.set_defaults(fn=None)
    s = sp.add_parser("links")
    s.add_argument("--state", required=True)
    s.set_defaults(fn=None)

    args = p.parse_args(argv)
    if args.fn:
        return args.fn(args)
    data = load_data(args.state)
    if args.cmd == "links":
        for n in data["users"]:
            print("%s\t%s" % (n, user_link(data, n)))
        return 0
    if args.user not in data["users"]:
        sys.stderr.write("unknown user: %s\n" % args.user)
        return 2
    print(user_link(data, args.user) if args.cmd == "link" else sub_url(data, args.user))
    return 0


if __name__ == "__main__":
    sys.exit(main())
