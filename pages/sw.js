// The Spacebar CDN caches responses without `Vary: Origin`, so a media response first cached by
// another origin (the local dev page on 127.0.0.1:8081) carries the wrong Access-Control-Allow-Origin
// for this site. Giving the demo its own query namespace keeps a separate browser/edge cache entry
// whose CORS header was produced for this origin.
const CDN_HOST = "cdn.rory.server.spacebar.chat";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  // Pages serves HTML with max-age=600; a network-first document keeps deploys from sitting
  // behind a stale tab (the rest of the assets keep their normal caching).
  if (event.request.mode === "navigate") {
    event.respondWith(
      fetch(event.request, { cache: "no-store" }).catch(async () =>
        // Offline: answer with whatever the HTTP cache still holds, if anything.
        (await caches.match(event.request)) || Response.error()
      )
    );
    return;
  }
  if (event.request.method !== "GET") return;
  const url = new URL(event.request.url);
  if (url.hostname !== CDN_HOST) return;
  if (url.searchParams.has("_cb")) return;
  url.searchParams.set("_cb", "pages");
  // Rebuild from the original request so its headers (Range for media), mode,
  // credentials and cache settings survive; only the query namespace changes.
  event.respondWith(fetch(new Request(url.toString(), event.request)));
});
