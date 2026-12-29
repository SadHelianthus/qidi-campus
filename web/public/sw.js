// Keep business data out of CacheStorage, including authenticated responses.
const version = 'qidi-static-v2'
self.addEventListener('install', (e) =>
  e.waitUntil(
    caches
      .open(version)
      .then((c) => c.addAll(['/offline.html', '/app-192.png']))
      .then(() => self.skipWaiting()),
  ),
)
self.addEventListener('activate', (e) =>
  e.waitUntil(Promise.all([self.clients.claim(), caches.delete('qidi-static-v1')])),
)
self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url)
  if (e.request.method !== 'GET' || url.origin !== self.location.origin || url.pathname.startsWith('/api/'))
    return
  if (e.request.mode === 'navigate')
    e.respondWith(fetch(e.request).catch(() => caches.match('/offline.html')))
  else if (url.pathname === '/app-192.png')
    e.respondWith(caches.match('/app-192.png').then((hit) => hit || fetch(e.request)))
})
