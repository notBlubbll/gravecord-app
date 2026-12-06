"""Serves the web client, with a server-side asset proxy in front of Discord's asset hosts.

`asset_proxy` mirrors `spacebar-cs`'s `CdnAssetRoutes.cs`: storage first, upstream on a miss,
bounded and redirect-free, cached immutably. The page never needs CORS because everything it
fetches for its chrome comes from here, same-origin.
"""

import http.server
import os
import socketserver

import asset_proxy

HEADERS = {
    "Cross-Origin-Opener-Policy": "same-origin",
    "Cross-Origin-Embedder-Policy": "require-corp",
    "Cross-Origin-Resource-Policy": "cross-origin",
}

PORT = int(os.environ.get("PORT", "8081"))
ROOT = os.path.dirname(os.path.abspath(__file__))


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=ROOT, **kwargs)

    def end_headers(self):
        for name, value in HEADERS.items():
            self.send_header(name, value)
        super().end_headers()

    def guess_type(self, path):
        if path.endswith(".wasm"):
            return "application/wasm"
        return super().guess_type(path)

    def do_GET(self):
        route = asset_proxy.route_of(self.path.split("?", 1)[0])
        if route is not None:
            self.serve_asset(*route)
            return
        super().do_GET()

    def serve_asset(self, host: str, url: str, key: str) -> None:
        """Their UpstreamAsset: cached bytes, else a policy-checked upstream fetch, else 404.

        The per-key lock makes a parallel burst of misses cost one upstream fetch: the first
        waiter fills the cache and the rest read it straight back.
        """
        data = asset_proxy.read_cached(key)
        if data is None:
            if host not in asset_proxy.ALLOWED_HOSTS:
                self.send_error(403, "upstream host is not allowed")
                return
            with asset_proxy.lock_for(key):
                data = asset_proxy.read_cached(key)
                if data is None:
                    fetched = asset_proxy.fetch_upstream(url)
                    if fetched is None:
                        self.send_error(404, "asset not found upstream")
                        return
                    data, _ = fetched
                    asset_proxy.store(key, data)
        self.send_response(200)
        self.send_header("Content-Type", asset_proxy.sniff(data, key))
        self.send_header("Cache-Control", asset_proxy.CACHE_CONTROL)
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("Content-Security-Policy", asset_proxy.CSP)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


if __name__ == "__main__":
    with Server(("127.0.0.1", PORT), Handler) as httpd:
        print(f"serving {ROOT} on http://127.0.0.1:{PORT} (COOP/COEP enabled, asset proxy on)")
        httpd.serve_forever()