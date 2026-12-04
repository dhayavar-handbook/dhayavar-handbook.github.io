// Cache-first store for the big files whose names carry a content hash
// (map images, data blobs, the icon atlas). Their content never changes under
// the same name, so a hit needs no revalidation; GitHub Pages sends only
// `max-age=600`, which would otherwise re-fetch them every ten minutes.
const CACHE = "dhayavar-immutable-v1";
const HASHED = /^\/(maps\/.+|data\/.+)\.[0-9a-f]{8,}(\.thumb)?\.(png|bin\.gz)$/;

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (e) => {
  const req = e.request;
  if (req.method !== "GET" || req.headers.has("range")) return;
  const url = new URL(req.url);
  if (url.origin !== self.location.origin || !HASHED.test(url.pathname)) return;
  e.respondWith(
    caches.open(CACHE).then(async (cache) => {
      const hit = await cache.match(req);
      if (hit) return hit;
      const res = await fetch(req);
      if (res.status === 200) cache.put(req, res.clone());
      return res;
    })
  );
});
