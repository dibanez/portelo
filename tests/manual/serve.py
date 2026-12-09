#!/usr/bin/env python3
"""Serves the test pages on 127.0.0.1 and prints what each instance reports.

/files/<name> answers with a small attachment, to test downloads.
/echo?instance=<name> reports the User-Agent and Host headers it got, and
whether it came through a proxy: the server is also a plain HTTP proxy for
any host, answering every proxied request itself.

Usage: python3 tests/manual/serve.py [port] [--tls CERT KEY]   (default 8765)
"""
import http.server
import ssl
import sys
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parent


class Handler(http.server.SimpleHTTPRequestHandler):
    # A connection that never sends a request frees its thread.
    timeout = 10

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
        if parsed.path == "/echo":
            query = dict(urllib.parse.parse_qsl(parsed.query))
            ua = urllib.parse.quote(self.headers.get("User-Agent", ""), safe="")
            host = self.headers.get("Host", "")
            proxied = "1" if self.path.startswith("http://") else "0"
            print(f"REPORT instance={query.get('instance')} ua={ua} host={host} proxied={proxied}", flush=True)
            body = b"<!doctype html><title>Echo</title><p>Echo</p>"
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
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


class TLSServer(http.server.ThreadingHTTPServer):
    """Does each TLS handshake in the connection's own thread.

    Wrapping the listening socket would do it inside accept(), on the one
    thread that accepts connections: a client that opens a connection and
    sends nothing (a browser warming one up, say) would block every other.
    """

    def __init__(self, address, handler, context):
        super().__init__(address, handler)
        self.context = context

    def get_request(self):
        sock, address = self.socket.accept()
        return self.context.wrap_socket(sock, server_side=True, do_handshake_on_connect=False), address

    def handle_error(self, request, client_address):
        # Clients that reject the self-signed certificate end the handshake.
        if isinstance(sys.exc_info()[1], (ssl.SSLError, ConnectionError, TimeoutError)):
            return
        super().handle_error(request, client_address)


if __name__ == "__main__":
    args = sys.argv[1:]
    tls = None
    if "--tls" in args:
        at = args.index("--tls")
        tls = args[at + 1 : at + 3]
        del args[at : at + 3]
    port = int(args[0]) if args else 8765
    scheme = "http"
    if tls:
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(*tls)
        server = TLSServer(("127.0.0.1", port), Handler, context)
        scheme = "https"
    else:
        server = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
    print(f"Serving on {scheme}://127.0.0.1:{port}/isolation.html", flush=True)
    server.serve_forever()
