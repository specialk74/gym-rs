// What the app needs from the phone; called by src/device.rs.
(() => {
    let audio = null;
    let awake = false;
    let lock = null;

    // Browsers allow sounds only after a touch: get ready at every touch.
    document.addEventListener('pointerdown', () => {
        try {
            audio ??= new AudioContext();
            if (audio.state === 'suspended') audio.resume();
        } catch { /* no sound */ }
    });

    async function updateLock() {
        try {
            if (awake && !lock && document.visibilityState === 'visible') {
                lock = await navigator.wakeLock.request('screen');
                lock.addEventListener('release', () => { lock = null; });
                if (!awake) lock?.release();
            } else if (!awake && lock) {
                await lock.release();
            }
        } catch { /* not supported, or not over HTTPS */ }
    }
    // The phone drops the lock when the app is hidden: take it again.
    document.addEventListener('visibilitychange', updateLock);

    window.gymDevice = {
        now: () => Date.now(),
        read: (key) => localStorage.getItem('gym.' + key) ?? undefined,
        write: (key, value) => localStorage.setItem('gym.' + key, value),
        date: (seconds, long) => new Date(seconds * 1000).toLocaleString('it-IT', long
            ? { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' }
            : { day: 'numeric', month: 'short' }),
        ask: (question) => window.confirm(question),
        keepAwake: (on) => { awake = on; updateLock(); },
        alarm: () => {
            navigator.vibrate?.([400, 200, 400, 200, 800]);
            if (!audio) return;
            for (let i = 0; i < 3; i++) {
                const t = audio.currentTime + i * 0.35;
                const tone = audio.createOscillator();
                const volume = audio.createGain();
                tone.frequency.value = i === 2 ? 1320 : 880;
                volume.gain.setValueAtTime(0.5, t);
                volume.gain.exponentialRampToValueAtTime(0.001, t + 0.3);
                tone.connect(volume).connect(audio.destination);
                tone.start(t);
                tone.stop(t + 0.3);
            }
        },
        // Keeps a copy of the page and of the files it uses, for sw.js.
        saveForOffline: async () => {
            try {
                await navigator.serviceWorker.register('/sw.js');
                navigator.storage?.persist?.();
                const used = performance.getEntriesByType('resource')
                    .map((r) => new URL(r.name))
                    .filter((u) => u.origin === location.origin && !u.pathname.startsWith('/api/'))
                    .map((u) => u.pathname + u.search);
                const cache = await caches.open('gym');
                await cache.addAll([...new Set(['/', '/device.js', ...used])]);
            } catch { /* offline, or not over HTTPS */ }
        },
    };
})();
