#!/usr/bin/env node
// End-to-end test: the real server and WASM in a headless Chrome with a phone screen,
// on a temporary database.
//
//   cargo leptos build --release
//   node tests/e2e/run.mjs [--server target/release/gym-rs] [--shots <dir>]
//
// Chrome: $CHROME, or the macOS app. Node 22.13+, no npm packages.

import { spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';

const arg = (name, def) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : def; };
const SERVER = arg('--server', 'target/release/gym-rs');
const SHOTS = arg('--shots', '');
const CHROME = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const PORT = 19085, DEBUG = 19086, URL_ = `http://localhost:${PORT}/`;

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const assert = (ok, message) => { if (!ok) throw new Error(message); };
async function waitFor(what, fn, timeout = 8000) {
    const end = Date.now() + timeout;
    let last;
    while (Date.now() < end) {
        try { last = await fn(); if (last) return last; } catch (e) { last = e; }
        await sleep(50);
    }
    throw new Error(`timeout waiting for: ${what} (last: ${last})`);
}

const dir = mkdtempSync(join(tmpdir(), 'gym-e2e-'));
let server;
const startServer = async () => {
    server = spawn(SERVER, ['--port', PORT, '--path', join(dir, 'data'), '--site', 'target/site'], { stdio: ['ignore', 'ignore', 'inherit'] });
    await waitFor('server', async () => (await fetch(URL_)).ok);
};
const stopServer = () => new Promise((r) => { server.once('exit', r); server.kill(); });

let failed = false, chrome, pageText;
try {
    await startServer();
    chrome = spawn(CHROME, ['--headless=new', '--no-sandbox', '--disable-gpu', `--remote-debugging-port=${DEBUG}`, `--user-data-dir=${join(dir, 'chrome')}`,
        '--no-first-run', '--autoplay-policy=no-user-gesture-required', 'about:blank'], { stdio: 'ignore' });
    const tab = await waitFor('Chrome', async () =>
        (await (await fetch(`http://127.0.0.1:${DEBUG}/json`)).json()).find((t) => t.type === 'page'), 20000);
    const ws = new WebSocket(tab.webSocketDebuggerUrl);
    await new Promise((r) => { ws.onopen = r; });
    let id = 0;
    const pending = new Map(), errors = [];
    ws.onmessage = ({ data }) => {
        const m = JSON.parse(data);
        if (m.id) { pending.get(m.id)(m); pending.delete(m.id); }
        if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
        if (m.method === 'Runtime.consoleAPICalled' && m.params.type === 'error') errors.push(m.params.args.map((a) => a.value).join(' '));
        if (m.method === 'Page.javascriptDialogOpening') send('Page.handleJavaScriptDialog', { accept: true });
    };
    const send = (method, params = {}) => new Promise((resolve, reject) => {
        pending.set(++id, (m) => (m.error ? reject(new Error(`${method}: ${m.error.message}`)) : resolve(m.result)));
        ws.send(JSON.stringify({ id, method, params }));
    });
    const js = async (expression) => {
        const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
        if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description);
        return r.result.value;
    };
    const text = () => js('document.body.innerText');
    pageText = text;
    const has = (t) => waitFor(`text "${t}"`, async () => (await text()).includes(t));
    const tap = async (name) => {
        const at = await waitFor(`button "${name}"`, () => js(`(() => {
            const b = [...document.querySelectorAll('button, summary, .check')].find((b) => !b.disabled &&
                (b.getAttribute('aria-label') ?? b.innerText.trim()) === ${JSON.stringify(name)});
            if (!b) return null;
            // wider than the screen, the phone zooms out and taps land elsewhere
            if (document.documentElement.scrollWidth > screen.width) return { overflow: document.documentElement.scrollWidth };
            b.scrollIntoView({ block: 'center' });
            const r = b.getBoundingClientRect();
            return { x: r.x + r.width / 2, y: r.y + r.height / 2 };
        })()`));
        assert(!at.overflow, `page ${at.overflow} px wide, wider than the screen, tapping "${name}"`);
        await send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [at] });
        await send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
        await sleep(60);
    };
    const typeIn = async (text) => {
        await js(`document.querySelector('.field input').focus()`);
        await send('Input.insertText', { text });
    };
    const addPerson = async (name, template) => {
        await has('Nuova persona');
        await typeIn(name);
        await js(`[...document.querySelectorAll('.choice')].find((c) => c.innerText.startsWith(${JSON.stringify(template)})).querySelector('input').click()`);
        await tap('Aggiungi');
    };
    const planOf = (name) => JSON.parse(query(`SELECT plan FROM profiles WHERE name = '${name}'`)[0].plan);
    const shot = async (name) => {
        const wide = await js('document.documentElement.scrollWidth > innerWidth');
        assert(!wide, `${name}: the page is wider than the screen`);
        if (!SHOTS) return;
        const { data } = await send('Page.captureScreenshot', { format: 'png' });
        writeFileSync(join(SHOTS, `${name}.png`), Buffer.from(data, 'base64'));
    };
    const reload = async () => { await send('Page.reload'); await sleep(300); await has('Allenamento'); await waitFor('data', async () => !(await text()).includes('Carico')); };
    // makes the pause in progress end now
    const endPause = async () => {
        await js(`(() => { const a = JSON.parse(localStorage['gym.active']); a.rest_until = Date.now() - 1000; localStorage['gym.active'] = JSON.stringify(a); })()`);
        await reload();
    };
    const db = () => new DatabaseSync(join(dir, 'data', 'gym.db'));
    const query = (sql) => { const d = db(); try { return d.prepare(sql).all(); } finally { d.close(); } };

    await send('Page.enable');
    await send('Runtime.enable');
    await send('Emulation.setDeviceMetricsOverride', { width: 360, height: 740, deviceScaleFactor: 2, mobile: true });
    await send('Emulation.setTouchEmulationEnabled', { enabled: true });
    await send('Page.navigate', { url: URL_ });

    const heading = () => js(`document.querySelector('main h1')?.textContent ?? ''`);
    const rate = (label) => js(`[...document.querySelectorAll('.ratings button')]
        .find((b) => b.innerText.startsWith(${JSON.stringify(label)})).click()`);
    // a whole session, every set as planned; `ratings`: exercise -> how it felt.
    // Returns the exercises asked about at the end
    const workout = async (name, ratings = {}) => {
        let left;
        await has(`Seduta ${name}`);
        await tap('Inizia allenamento');
        await tap('Passa ai pesi');
        for (;;) {
            await waitFor('a step', async () => (await heading()) !== 'Riscaldamento');
            const h = await heading();
            const asked = await js(`document.querySelector('.feel h2')?.textContent ?? ''`);
            for (const [exercise, label] of Object.entries(ratings)) {
                if (asked === `Com'è andato ${exercise}?`) {
                    await rate(label);
                    await waitFor('rated', () => js(`!!document.querySelector('.ratings .selected')`));
                    if (SHOTS && exercise === 'Squat') await shot('4b-com-e-andato');
                }
            }
            if (h === 'Allenamento finito') {
                left = await js(`[...document.querySelectorAll('.feel h2')].map((h) => h.textContent.slice("Com'è andato ".length, -1)).join()`);
                if (SHOTS) await shot(`4c-finito-${name}`);
                break;
            }
            await tap(h.startsWith('Pausa') ? 'Riprendi' : 'Fatto');
        }
        await tap('Salva');
        await has('Inizia allenamento');
        return left;
    };

    const TESTS = {
        async 'primo allenamento, con correzioni, pausa e pagina ricaricata'() {
            await has('Chi si allena?');
            await shot('0-chi-si-allena');
            await addPerson('Marco', 'Adulto');
            await has('questo sarà il primo');
            await has('Seduta A · circa 40 min');
            await has('Squat 3×5');
            await has('Bench 3×5');
            await has('Rematore 3×8 + Bicep 3×10');
            await tap("Fai l'altra seduta");
            await has('Seduta B');
            await has('Military 3×8 + Trazioni negative 3×3');
            await has('Affondi 3×10 per gamba + Rematore inverso 2×8');
            await has('circa 43 min');
            await tap('Torna alla seduta prevista');
            await has('Seduta A');
            await shot('1-inizio');
            await tap('Inizia allenamento');
            await tap('100 Jumping jack');
            await shot('2-riscaldamento');
            await has('mancano circa 40 min');
            await tap('Passa ai pesi');
            await has('mancano circa 35 min');
            await has('riscaldamento 1 di 2');
            await has('5×28 kg');
            await has('10 per lato · bilanciere dritto da 8 kg');
            await tap('Ripetizioni: meno');
            await tap('Kg per lato: più');
            await has('4×30 kg');
            await tap('Fatto');
            await has('Ora: riscaldamento 2 di 2');
            await waitFor('timer', async () => /0:5\d/.test(await text()));
            await reload();
            await waitFor('timer after reload', async () => /0:5\d/.test(await text()));
            await endPause();
            await has('Pausa finita');
            await waitFor('alarm marked', () => js(`JSON.parse(localStorage['gym.active']).alarm_done`));
            await tap('+30 secondi');
            await waitFor('30 more seconds', async () => /0:(30|2\d)/.test(await text()));
            await tap('Riprendi');
            await tap('Fatto');
            await tap('Riprendi');
            await has('serie 1 di 3');
            await shot('3-serie');
            await tap('Salta');
            await has('serie 2 di 3');
            await tap('Fatto');
            await has('Ora: serie 3 di 3');
            await shot('4-pausa');
            await tap('Riprendi');
            await tap('Fatto');
            await tap('Riprendi');
            await has('Bench');
            await tap('Termina qui');
            await waitFor('saved', () => query('SELECT * FROM sessions').length === 1);
            assert(query('SELECT workout FROM sessions')[0].workout === 'A', 'workout');
            const sets = query('SELECT * FROM sets ORDER BY position');
            assert(sets.length === 15, `${sets.length} sets`);
            assert(sets[0].reps === 4 && sets[0].load === 11000 && sets[0].ramp === 1, 'first set');
            assert(sets[1].reps === 3 && sets[2].reps === null && sets[3].reps === 5 && sets[5].reps === null, 'sets');
            const now = Date.now() / 1000;
            assert(sets[0].at > now - 600 && sets[0].at <= sets[1].at && sets[2].at === null, 'times of the sets');
        },
        async 'elimina dallo storico'() {
            await tap('Storico');
            await js(`document.querySelector('summary').click()`);
            await tap('Elimina');
            await has('Qui troverai');
            assert(query('SELECT * FROM sets').length === 0, 'sets left');
            await tap('Allenamento');
        },
        async 'sedute alternate, una senza server; poi le proposte'() {
            const left = await workout('A', { Squat: 'Facile', Bench: 'Al limite' });
            assert(left === 'Rematore,Bicep', `asked at the end: ${left}`);
            await waitFor('first saved', () => query('SELECT * FROM sessions').length === 1);
            const feel = JSON.parse(query('SELECT feel FROM sessions')[0].feel);
            assert(feel.length === 2 && feel[0].exercise === 'squat' && feel[0].rating === 'easy'
                && feel[1].rating === 'hard', `feel: ${JSON.stringify(feel)}`);
            // easy: proposed after one session; no bigger jump, the long bar is nearly full
            await has("L'ultima volta era facile.");
            await has('3×5 58 kg → 3×5 60 kg');
            await waitFor('offline copy', () => js(`caches.open('gym').then((c) => c.keys()).then((k) =>
                ['.wasm', '.js', '.css'].every((e) => k.some((r) => r.url.includes('/pkg/') && r.url.endsWith(e))))`));
            await stopServer();
            await reload();
            const all = await workout('B');
            assert(all === 'Deadlift,Military,Trazioni negative,Affondi,Rematore inverso', `asked at the end: ${all}`);
            await tap('Storico');
            await has('da inviare');
            // a rating forgotten, given later and without server; the session stays open
            await js(`document.querySelector('summary').click()`);
            await tap('Giudizio Deadlift');
            await has('Quante ripetizioni');
            await shot('4d-giudizio-dopo');
            await rate('Al limite');
            await has('· al limite');
            assert(await js(`document.querySelector('details').open`), 'session closed after rating');
            await tap('Allenamento');
            errors.length = 0; // failed requests while offline are expected
            await startServer();
            await reload();
            await waitFor('second sent', () => query('SELECT * FROM sessions').length === 2);
            const later = () => query("SELECT feel FROM sessions WHERE workout = 'B'")[0].feel;
            assert(later() === '[{"exercise":"deadlift","rating":"hard"}]', `rated later: ${later()}`);
            // changed, with the server
            await tap('Storico');
            await js(`document.querySelector('summary').click()`);
            await tap('Giudizio Deadlift');
            await rate('Giusto');
            await waitFor('rating changed', () => later() === '[{"exercise":"deadlift","rating":"right"}]');
            assert(query('SELECT * FROM sessions').length === 2, 'session duplicated');
            await tap('Allenamento');
            await workout('A');
            await workout('B');
            await has('3×5 58 kg → 3×5 60 kg');
            await has('3×3 corpo libero → 3×4 corpo libero');
            // at the limit the first time: one more session needed
            assert(!(await text()).includes('Bench · seduta A'), 'bench proposed');
            await shot('5-proposte');
            await tap('Accetta');
            await waitFor('plan saved', () => JSON.stringify(planOf('Marco')).includes('26000'));
            await waitFor('Squat accepted', async () => !(await text()).includes('Squat · seduta A'));
            await tap('Non ora');
            await waitFor('Rematore refused', async () => !(await text()).includes('Rematore · seduta A'));
        },
        async 'riprendere dopo una pausa lunga'() {
            const d = db();
            const now = Math.floor(Date.now() / 1000);
            // the four sessions spread over the last weeks, plus three older A sessions, lighter
            const all = d.prepare('SELECT id FROM sessions ORDER BY started_at').all();
            all.forEach(({ id }, i) => d.prepare('UPDATE sessions SET started_at = ?, ended_at = ? WHERE id = ?')
                .run(now - (41 - i * 7) * 86400, now - (41 - i * 7) * 86400 + 2400, id));
            [[62, -3000], [55, -2000], [48, -1000]].forEach(([days, less], i) => {
                d.prepare('INSERT INTO sessions (id, profile, started_at, ended_at, workout, light) SELECT ?, profile, ?, ?, workout, light FROM sessions WHERE id = ?').run(`old${i}`, now - days * 86400, now - days * 86400 + 2500, all[0].id);
                d.prepare('INSERT INTO sets (session_id, position, exercise, ramp, target_reps, target_load, load, reps, rest) SELECT ?, position, exercise, ramp, target_reps, target_load + ?, load + ?, reps, rest FROM sets WHERE session_id = ?').run(`old${i}`, less, less, all[0].id);
            });
            d.close();
            await reload();
            await has('20 giorni fa');
            await waitFor('all loaded', () => js(`JSON.parse(localStorage['gym.data']).sessions.length === 7`));
            await tap('Inizia più leggero');
            await tap('Passa ai pesi');
            await has('Seduta A leggera');
            await tap('Annulla');
            await has('Inizia allenamento');
        },
        async 'storico, progressi, scheda'() {
            await tap('Storico');
            await has('kg sollevati');
            await js(`document.querySelectorAll('details').forEach((d) => { d.open = true; })`);
            await has('· facile');
            await has('· al limite');
            await js(`document.querySelectorAll('details').forEach((d, i) => { d.open = i === 0; })`);
            await shot('6-storico');
            await tap('Progressi');
            assert(await js(`document.querySelectorAll('.chart circle').length`) === 5, 'points');
            await shot('7-progressi');
            await tap('Trazioni negative');
            await has('Ripetizioni per allenamento');
            await send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
            await shot('8-progressi-scuro');
            await tap('Scheda');
            await shot('9-scheda');
            await tap('Seduta A Squat, pausa: più');
            await tap('Salva scheda');
            await waitFor('plan saved', () => planOf('Marco').workouts[0].blocks[0][0].rest === 165);
            await waitFor('save bar gone', () => js(`!document.querySelector('.save')`));
            await tap('Attrezzi');
            await has('Ci stanno fino a 27 kg per lato (10 + 5 + 5 + 5 + 2): 62 kg in tutto.');
            await has('Per: Squat, Bench, Rematore, Deadlift, Stacco rumeno.');
            // a new kind of plate, one removed
            await js(`(() => { const s = document.querySelector('select'); s.value = '500'; s.dispatchEvent(new Event('change')); })()`);
            await tap('Aggiungi');
            await has('Da 0,5 kg');
            await tap('Togli i dischi da 1 kg');
            await waitFor('1 kg removed', () => js(`![...document.querySelectorAll('button')].some((b) => b.innerText === 'Togli i dischi da 1 kg')
                && [...document.querySelectorAll('option')].some((o) => o.value === '1000')`));
            // the 6 kg bar is a curl bar; a second straight bar with more room
            await tap('Bilanciere 1, spazio per lato: più');
            await has('Ci stanno fino a 27,5 kg per lato');
            await js(`[...document.querySelectorAll('.choice-row')][1].querySelectorAll('button')[1].click()`);
            await has('Bilanciere curl da 6 kg');
            await tap('Aggiungi dritto');
            await has('Bilanciere dritto da 10 kg');
            await shot('10-attrezzi');
            await tap('Togli il bilanciere dritto da 10 kg');
            await waitFor('bar removed', async () => !(await text()).includes('Bilanciere dritto da 10 kg'));
            await tap('Salva attrezzi');
            const setting = (key) => JSON.parse(query(`SELECT json FROM settings WHERE key = '${key}'`)[0]?.json ?? 'null');
            await waitFor('gear saved', () => {
                const bars = setting('bars'), plates = setting('plates');
                return bars?.length === 2 && bars[0].sleeve === 135 && bars[1].kind === 'curl'
                    && plates.some((p) => p.size === 500 && p.count === 2 && p.thick === 9) && !plates.some((p) => p.size === 1000);
            });
            await waitFor('save bar gone', () => js(`!document.querySelector('.save')`));
        },
        async 'una persona in più, con i suoi dati'() {
            await send('Emulation.setEmulatedMedia', { features: [] });
            await tap('Allenamento');
            await has('Marco');
            await tap('cambia');
            await has('Chi si allena?');
            await tap('+ Aggiungi una persona');
            await addPerson('marco', 'Adulto');
            await has("C'è già qualcuno che si chiama marco.");
            await tap('Chiudi');
            await js(`(() => { const i = document.querySelector('.field input'); i.value = '';
                i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
            await typeIn('Sofia');
            await js(`[...document.querySelectorAll('.choice')].find((c) => c.innerText.startsWith('Ragazzi')).querySelector('input').click()`);
            await shot('11-nuova-persona');
            await tap('Aggiungi');
            await has('questo sarà il primo');
            await has('Goblet squat 3×10');
            await has('Piegamenti 3×6 + Rematore inverso 3×8');
            await shot('12-ragazzi');
            await tap('Inizia allenamento');
            await tap('Passa ai pesi');
            await has('manubrio da 6 kg');
            await has('Un manubrio tenuto al petto');
            await tap('Annulla');
            await has('Inizia allenamento');
            await tap('Storico');
            await has('Qui troverai');
            // the plates are of the house
            await tap('Scheda');
            await has('Goblet squat');
            await tap('Attrezzi');
            await has('Bilanciere curl da 6 kg');
            assert(await js(`document.querySelector('[aria-label="Dischi da 0,5 kg"] span').textContent`) === '2 dischi', 'plates');
            assert(query("SELECT COUNT(*) AS n FROM profiles")[0].n === 2, 'profiles');
            // back to Marco: his sessions are there
            await tap('Allenamento');
            await tap('cambia');
            await tap('Marco');
            await tap('Storico');
            await has('kg sollevati');
            // Sofia stays on her phone: here it is Marco after a reload too
            await reload();
            await has('Marco');
        },
    };
    for (const [name, test] of Object.entries(TESTS)) {
        await test();
        assert(errors.length === 0, `${name}: errors in the page:\n${errors.join('\n')}`);
        console.log(`ok   ${name}`);
    }
} catch (e) {
    failed = true;
    console.error(`FAILED: ${e.stack}`);
    // what the page showed, for a failure where only the log is seen (CI)
    try {
        if (pageText) console.error(`page: ${(await pageText()).slice(0, 3000)}`);
        if (errors.length) console.error(`errors in the page:\n${errors.join('\n')}`);
    } catch { /* no page */ }
} finally {
    chrome?.kill();
    server.kill();
    await sleep(500);
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
}
process.exit(failed ? 1 : 0);
