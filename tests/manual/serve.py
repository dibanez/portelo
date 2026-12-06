#!/usr/bin/env python3
"""Serves isolation.html on 127.0.0.1 and prints what each instance reports.

Usage: python3 tests/manual/serve.py [port]   (default 8765)
"""
import http.server
import sys
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(ROOT), **kwargs)

    def do_GET(self):
        parsed = urllib.parse.urlparse(self.path)
        if parsed.path == "/report":
            query = dict(urllib.parse.parse_qsl(parsed.query))
            details = " ".join(f"{k}={v}" for k, v in query.items() if k != "instance")
            print(f"REPORT instance={query.get('instance')} {details}", flush=True)
            self.send_response(204)
            self.end_headers()
            return
        super().do_GET()

    def log_message(self, format, *args):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    print(f"Serving on http://127.0.0.1:{port}/isolation.html", flush=True)
    http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
