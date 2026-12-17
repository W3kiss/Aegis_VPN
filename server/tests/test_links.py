import base64
import importlib.util
import json
import os
import threading
import unittest
import urllib.error
import urllib.request
from http.server import ThreadingHTTPServer

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("aegis_sub", os.path.join(HERE, "..", "aegis-sub.py"))
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)

UUID = "b831381d-6324-4d53-ad4f-8cda48b30811"
PBK = "Zk3o0vH9x1Qy8mJc5nW2dLr7sTfA6uEiB4pXgKjVhYw"
SID = "6ba85179e30d4fc2"
TOKEN = "a" * 48

STATE = {
    "server_ip": "203.0.113.7", "port": 443, "server_names": ["www.microsoft.com"],
    "public_key": PBK, "sub_enabled": True, "sub_port": 2096, "profile_title": "Aegis VPN",
    "remark_prefix": "Aegis",
    "users": {"me": {"uuid": UUID, "short_id": SID, "token": TOKEN}},
}


class LinkTests(unittest.TestCase):
    def test_known_example(self):
        expected = ("vless://b831381d-6324-4d53-ad4f-8cda48b30811@203.0.113.7:443"
                    "?encryption=none&flow=xtls-rprx-vision&security=reality"
                    "&sni=www.microsoft.com&fp=chrome&pbk=" + PBK +
                    "&sid=6ba85179e30d4fc2&type=tcp#Aegis-me")
        self.assertEqual(mod.user_link(STATE, "me"), expected)

    def test_remark_is_url_encoded(self):
        link = mod.build_link(UUID, "1.2.3.4", 443, "a.com", PBK, SID, "My phone #1/Ж")
        self.assertTrue(link.endswith("#My%20phone%20%231%2F%D0%96"))
        self.assertEqual(link.count("#"), 1)

    def test_ipv6_host_bracketed(self):
        link = mod.build_link(UUID, "2001:db8::1", 8443, "a.com", PBK, SID, "x")
        self.assertIn("@[2001:db8::1]:8443?", link)

    def test_parses_back(self):
        from urllib.parse import urlsplit, parse_qs, unquote
        u = urlsplit(mod.user_link(STATE, "me"))
        self.assertEqual((u.scheme, u.username, u.hostname, u.port), ("vless", UUID, "203.0.113.7", 443))
        q = parse_qs(u.query)
        self.assertEqual(q["pbk"], [PBK])
        self.assertEqual(q["flow"], ["xtls-rprx-vision"])
        self.assertEqual(unquote(u.fragment), "Aegis-me")

    def test_sub_url(self):
        self.assertEqual(mod.sub_url(STATE, "me"), "http://203.0.113.7:2096/sub/" + TOKEN)
        self.assertEqual(mod.sub_url(dict(STATE, sub_enabled=False), "me"), "")

    def test_subscription_encoding(self):
        body = mod.encode_subscription(["vless://a", "vless://b"])
        self.assertEqual(base64.b64decode(body).decode().split("\n"), ["vless://a", "vless://b"])

    def test_profile_title(self):
        self.assertEqual(mod.profile_title_header("Aegis VPN"), "Aegis VPN")
        self.assertEqual(mod.profile_title_header("Щит"), "base64:" + base64.b64encode("Щит".encode()).decode())


class ServerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import tempfile
        cls.tmp = tempfile.NamedTemporaryFile("w", suffix=".json", delete=False)
        json.dump(STATE, cls.tmp)
        cls.tmp.close()
        cls.srv = ThreadingHTTPServer(("127.0.0.1", 0), mod.make_handler(cls.tmp.name))
        cls.port = cls.srv.server_address[1]
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown()
        os.unlink(cls.tmp.name)

    def get(self, path):
        return urllib.request.urlopen("http://127.0.0.1:%d%s" % (self.port, path))

    def test_valid_token(self):
        r = self.get("/sub/" + TOKEN)
        self.assertEqual(r.status, 200)
        self.assertEqual(r.headers["Profile-Title"], "Aegis VPN")
        self.assertIn("upload=0", r.headers["Subscription-Userinfo"])
        self.assertEqual(base64.b64decode(r.read()).decode(), mod.user_link(STATE, "me"))

    def test_bad_token_404(self):
        for p in ("/sub/" + "b" * 48, "/sub/short", "/", "/sub/" + TOKEN + "/x"):
            with self.assertRaises(urllib.error.HTTPError) as c:
                self.get(p)
            self.assertEqual(c.exception.code, 404)


if __name__ == "__main__":
    unittest.main()
