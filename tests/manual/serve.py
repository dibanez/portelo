#!/usr/bin/env python3
"""Serves the test pages on 127.0.0.1 and prints what each instance reports.

/files/<name> answers with a small attachment, to test downloads.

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
        if parsed.path.startswith("/files/"):
            name = Path(urllib.parse.unquote(parsed.path[len("/files/"):])).name or "file.bin"
            body = f"Portelo download test: {name}\n".encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/octet-stream")
            self.send_header("Content-Disposition", f'attachment; filename="{name}"')
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        super().do_GET()

    def log_message(self, format, *args):
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    print(f"Serving on http://127.0.0.1:{port}/isolation.html", flush=True)
    http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler).serve_forever()
