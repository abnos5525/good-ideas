// QA-only: drives a headless Chromium over CDP to capture real viewport screenshots.
// Usage: node scripts/qa_shot.mjs [outDir] [baseUrl]
import { spawn } from 'node:child_process';
import { mkdirSync, writeFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const OUT = process.argv[2] || join(tmpdir(), 'capital-desk-qa');
const BASE = process.argv[3] || 'http://127.0.0.1:4321';
const PORT = 9333;
const PROFILE = join(tmpdir(), 'capital-desk-qa-profile');
const CANDIDATES = [
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
];
const browser = CANDIDATES.find((p) => existsSync(p));
if (!browser) { console.error('No Chromium browser found'); process.exit(1); }
mkdirSync(OUT, { recursive: true });
try { rmSync(PROFILE, { recursive: true, force: true }); } catch { /* ignore */ }

const proc = spawn(browser, [
  '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--no-default-browser-check',
  `--remote-debugging-port=${PORT}`, `--user-data-dir=${PROFILE}`, '--window-size=1440,1000', 'about:blank',
], { stdio: 'ignore' });

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function getTarget() {
  for (let i = 0; i < 60; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${PORT}/json/list`)).json();
      const page = list.find((t) => t.type === 'page');
      if (page) return page;
    } catch { /* not up yet */ }
    await sleep(250);
  }
  throw new Error('DevTools endpoint did not come up');
}

const target = await getTarget();
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', rej); });
let nextId = 1;
const pending = new Map();
const events = [];
ws.addEventListener('message', (ev) => {
  const msg = JSON.parse(ev.data);
  if (msg.id && pending.has(msg.id)) {
    const { resolve, reject } = pending.get(msg.id);
    pending.delete(msg.id);
    if (msg.error) reject(new Error(msg.error.message)); else resolve(msg.result);
  } else if (msg.method) events.push(msg);
});
const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = nextId++;
  pending.set(id, { resolve, reject });
  ws.send(JSON.stringify({ id, method, params }));
});
const evaluate = async (expression) => {
  const r = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.text + ' ' + (r.exceptionDetails.exception?.description || ''));
  return r.result?.value;
};
const waitLoad = () => new Promise((resolve) => {
  const timer = setTimeout(resolve, 8000);
  const check = setInterval(() => {
    if (events.some((e) => e.method === 'Page.loadEventFired' && !e._seen)) {
      clearTimeout(timer); clearInterval(check); resolve();
    }
  }, 40);
});
await send('Page.enable'); await send('Runtime.enable'); await send('Log.enable');

const consoleErrors = [];
async function shot(name, { width = 1440, height = 1000, url = BASE + '/', wait = 900, mobile = false, after, scrollTo, scrollOffset = -78 } = {}) {
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile });
  events.length = 0;
  await send('Page.navigate', { url });
  await sleep(wait);
  if (scrollTo) {
    await evaluate(`(() => { const el = document.querySelector(${JSON.stringify(scrollTo)}); if (!el) return 'missing'; const y = el.getBoundingClientRect().top + window.scrollY + (${scrollOffset}); window.scrollTo({ top: y, behavior: 'instant' }); return y; })()`);
    await sleep(950);
  }
  if (after) { await evaluate(after); await sleep(650); }
  const dims = await evaluate(`({ sw: document.documentElement.scrollWidth, iw: window.innerWidth, sh: document.documentElement.scrollHeight, y: window.scrollY })`);
  const { data } = await send('Page.captureScreenshot', { format: 'png', fromSurface: true, captureBeyondViewport: false });
  const file = join(OUT, name + '.png');
  writeFileSync(file, Buffer.from(data, 'base64'));
  // collect page console errors since navigation
  const errs = await evaluate(`window.__qaErrors || (() => { const e = []; return e; })()`).catch(() => []);
  console.log(`${name}: ${width}x${height} scrollY=${Math.round(dims.y)} docH=${dims.sh} overflowX=${dims.sw - dims.iw} -> ${file}`);
  return dims;
}

await evaluate(`window.__qaErrors = []; window.addEventListener('error', (e) => window.__qaErrors.push(String(e.message)));`);

const results = {};
results.hero = await shot('desktop-hero', {});
results.opportunity = await shot('desktop-opportunity', { scrollTo: '#opportunity', scrollOffset: -66 });
results.charts2 = await shot('desktop-charts-radar', { scrollTo: '#radarChart', scrollOffset: -110 });
results.top7a = await shot('desktop-top7-a', { scrollTo: '#top7', scrollOffset: -66 });
results.top7b = await shot('desktop-top7-b', { scrollTo: '#top7Grid', scrollOffset: -470 });
results.econ = await shot('desktop-economics', { scrollTo: '#economics', scrollOffset: -66 });
results.matrix = await shot('desktop-matrix', { scrollTo: '#matrix', scrollOffset: -66 });
results.constraints = await shot('desktop-constraints', { scrollTo: '#constraints', scrollOffset: -66 });
results.gate = await shot('desktop-gate', { scrollTo: '#gateBar', scrollOffset: -160 });
results.radar = await shot('desktop-radar', { scrollTo: '#radar', scrollOffset: -66 });
results.radarMid = await shot('desktop-radar-mid', { scrollTo: '#radarProposals', scrollOffset: -150 });
results.radarEnd = await shot('desktop-radar-end', { scrollTo: '#radarRecent', scrollOffset: -150 });
results.method = await shot('desktop-method', { scrollTo: '#sources', scrollOffset: -66 });
results.sources = await shot('desktop-sources', { scrollTo: '#sourcesList', scrollOffset: -120 });
results.sheetTop = await shot('desktop-sheet-top', { url: BASE + '/#idea=meetmind', wait: 1100 });
results.sheetMid = await shot('desktop-sheet-mid', { url: BASE + '/#idea=meetmind', wait: 1100, after: `document.getElementById('ideaSheet').scrollTop = 820; true` });
results.sheetPlan = await shot('desktop-sheet-plan', { url: BASE + '/#idea=telegram_os', wait: 1100, after: `document.getElementById('ideaSheet').scrollTop = 1750; true` });
results.sheetShort = await shot('desktop-sheet-shortlist', { url: BASE + '/#idea=tender_copilot', wait: 1100 });
// mobile
results.mHero = await shot('mobile-hero', { width: 390, height: 844, mobile: true });
results.mCharts = await shot('mobile-charts', { width: 390, height: 844, mobile: true, scrollTo: '#barChart', scrollOffset: -150 });
results.mTop7 = await shot('mobile-top7', { width: 390, height: 844, mobile: true, scrollTo: '#top7Grid', scrollOffset: -70 });
results.mMatrix = await shot('mobile-matrix', { width: 390, height: 844, mobile: true, scrollTo: '#matrix', scrollOffset: -60 });
results.mRadar = await shot('mobile-radar', { width: 390, height: 844, mobile: true, scrollTo: '#radar', scrollOffset: -60 });
results.mRadarMid = await shot('mobile-radar-mid', { width: 390, height: 844, mobile: true, scrollTo: '#radarProposals', scrollOffset: -100 });
results.mRadarEnd = await shot('mobile-radar-end', { width: 390, height: 844, mobile: true, scrollTo: '#radarRecent', scrollOffset: -90 });
results.mSheet = await shot('mobile-sheet', { width: 390, height: 844, mobile: true, url: BASE + '/#idea=voice_notes', wait: 1100 });

console.log('QA_RESULTS ' + JSON.stringify(results));
ws.close();
proc.kill();
process.exit(0);
