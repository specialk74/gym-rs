// Opens the app without network: files from the server, or the copy made by
// device.js (saveForOffline) when it does not answer within 4 seconds.
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => e.waitUntil(self.clients.claim()));

self.addEventListener('fetch', (event) => {
    const url = new URL(event.request.url);
    if (event.request.method !== 'GET' || url.origin !== location.origin || url.pathname.startsWith('/api/')) return;
    event.respondWith((async () => {
        const network = fetch(event.request);
        network.catch(() => {});
        const saved = await (await caches.open('gym')).match(event.request, { ignoreVary: true });
        if (!saved) return network;
        const late = new Promise((_, reject) => setTimeout(reject, 4000));
        try { return await Promise.race([network, late]); } catch { return saved; }
    })());
});
