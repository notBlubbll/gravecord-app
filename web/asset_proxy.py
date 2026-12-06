"""Server-side asset proxy for the web client.

The browser refuses to read Discord's asset hosts cross-origin (`discord.com/assets` answers
`Access-Control-Allow-Origin: https://discord.com`, and the page runs under
`Cross-Origin-Embedder-Policy: require-corp`), so the client fetches them from *this* server
instead and this server fetches them from upstream. Everything the page then sees is same-origin.

Mirrors `spacebar-cs` `Server/Spacebar.Server/Media/CdnAssetRoutes.cs`:

- storage first, upstream only on a miss (`UpstreamAsset`)
- an allow-list standing in for `ExternalRequestPolicy` — Discord's client/asset hosts are on,
  third-party hosts are off (`AllowsCdnUpstream`)
- upstream is contacted directly: no redirects, no compression, no cookies, 5s connect and 15s
  overall, bounded to 10 MiB (`FetchUpstreamBytes`)
- a failed cache write is not fatal: the asset is still served, just not cached
- the answer carries `Cache-Control: public, max-age=21600, s-maxage=21600, immutable`,
  `X-Content-Type-Options: nosniff` and a sandbox CSP (`MediaContent`)
- the content type is sniffed from the bytes, then the extension, then octet-stream (`AssetMime`)

Routes (upstream Spacebar's own naming):

    /assets/<file>          -> https://discord.com/assets/<file>
    /content-assets/<file>  -> https://cdn.discordapp.com/assets/content/<file>
"""

import hashlib
import mimetypes
import os
import threading
import urllib.error
import urllib.parse
import urllib.request

MAX_BYTES = 10 * 1024 * 1024
CONNECT_TIMEOUT = 5
TOTAL_TIMEOUT = 15

CACHE_CONTROL = "public, max-age=21600, s-maxage=21600, immutable"
NOT_FOUND_CACHE_CONTROL = "no-store"
CSP = "sandbox; default-src 'none'; img-src 'self' data: blob:; media-src 'self' data: blob:;"

# ExternalRequestPolicy.AllowsCdnUpstream: Discord's own asset hosts, nothing else.
ALLOWED_HOSTS = frozenset({"discord.com", "cdn.discordapp.com"})

Route prefix → (upstream host, upstream base). Same shape as their MapGet groups.
ROUTES = {
    "/assets/": ("discord.com", "https://discord.com/assets/"),
    "/content-assets/": ("cdn.discordapp.com", "https://cdn.discordapp.com/assets/content/"),
}

CACHE_DIR = os.path.join(
    os.environ.get("LOCALAPPDATA") or os.path.expanduser("~"), "gravecord", "asset-proxy"
)


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """Upstream is contacted directly: a redirect is not followed, it is a miss (their AllowAutoRedirect = false)."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


_OPENER = urllib.request.build_opener(_NoRedirect)


def route_of(path: str):
    """The (host, upstream URL, cache key) for a request path, or None when it is not a proxy route."""
    for prefix, (host, base) in ROUTES.items():
        if path.startswith(prefix):
            name = path[len(prefix):]
            # A cache key, not a filesystem path: no traversal, no separators to escape with.
            if not name or ".." in name or name.startswith(("/", "\\")):
                return None
            safe = name.replace("/", "_").replace("\\", "_")
            digest = hashlib.sha256(name.encode("utf-8")).hexdigest()[:16]
            return host, base + urllib.parse.quote(name), os.path.join(prefix.strip("/"), f"{digest}-{safe}")
    return None


def cached_path(key: str) -> str:
    return os.path.join(CACHE_DIR, key.replace("/", os.sep))


# One fetch per asset even when the page asks for the same file in parallel: a UI that opens on a
# dozen emoji misses must not stampede upstream. The lock is per cache key; the cache read that
# follows is the fast path for every later request.
_LOCKS_GUARD = threading.Lock()
_LOCKS: dict[str, threading.Lock] = {}


def lock_for(key: str) -> threading.Lock:
    with _LOCKS_GUARD:
        return _LOCKS.setdefault(key, threading.Lock())


def sniff(data: bytes, name: str) -> str:
    """Their AssetMime: the bytes decide, then the extension, then octet-stream."""
    if data.startswith(b"\x89PNG\r\n\x1a\n"):
        return "image/png"
    if data.startswith(b"\xff\xd8\xff"):
        return "image/jpeg"
    if data.startswith(b"GIF87a") or data.startswith(b"GIF89a"):
        return "image/gif"
    if data[:4] == b"RIFF" and data[8:12] == b"WEBP":
        return "image/webp"
    if data[:4] == b"wOF2":
        return "font/woff2"
    if data[:4] == b"ODTF":
        return "font/woff"
    if data[:4] in (b"\x00\x01\x00\x00", b"OTTO", b"ttcf"):
        return "font/ttf" if data[:4] == b"\x00\x01\x00\x00" else "font/otf"
    if data[:3] == b"ID3" or data[0] == 0xFF:
        return "audio/mpeg"
    if data[:4] == b"OggS":
        return "audio/ogg"
    if data[:4] == b"\x1aE\xdf\xa3":
        return "video/webm"
    if data.lstrip()[:1] == b"<":
        return "image/svg+xml" if b"<svg" in data[:400].lower() else "text/html; charset=utf-8"
    if data[:1] == b"{":
        return "application/json"
    guessed = mimetypes.guess_type(name)[0]
    return guessed or "application/octet-stream"


def fetch_upstream(url: str):
    """Their FetchUpstreamBytes: bounded, no redirects, no compression; None on any failure."""
    request = urllib.request.Request(url, headers={"Accept-Encoding": "identity", "User-Agent": "gravecord-asset-proxy"})
    try:
        with _OPENER.open(request, timeout=TOTAL_TIMEOUT) as response:
            if not (200 <= response.status < 300):
                return None
            length = response.headers.get("Content-Length")
            if length and length.isdigit() and int(length) > MAX_BYTES:
                return None
            data = response.read(MAX_BYTES + 1)
            if len(data) > MAX_BYTES:
                return None
            return data, response.headers.get("Content-Type")
    except (urllib.error.URLError, OSError, ValueError):
        return None


def store(key: str, data: bytes) -> None:
    """Their store.Write: a failure here is not fatal, the asset is still served."""
    try:
        path = cached_path(key)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as handle:
            handle.write(data)
    except OSError:
        pass


def read_cached(key: str):
    try:
        with open(cached_path(key), "rb") as handle:
            return handle.read()
    except OSError:
        return None