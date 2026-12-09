// The Spacebar CDN caches responses without `Vary: Origin`, so a media response first cached by
// another origin (the local dev page on 127.0.0.1:8081) carries the wrong Access-Control-Allow-Origin
// for this site. Giving the demo its own query namespace keeps a separate browser/edge cache entry
// whose CORS header was produced for this origin.
const CDN_HOST = "cdn.rory.server.spacebar.chat";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  if (url.hostname !== CDN_HOST) return;
  if (url.searchParams.has("_cb")) return;
  url.searchParams.set("_cb", "pages");
  event.respondWith(
    fetch(url.toString(), {
      credentials: event.request.credentials,
      mode: "cors",
      cache: "default",
    })
  );
});
