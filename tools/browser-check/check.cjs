// Headless review of the browser build in the system Chrome.
// Run from the repo root with `python3 play.py --serve-only` running:
//   node tools/browser-check/check.cjs [demo|hosted|title|play|all]
// Writes screenshots, a ?demo=1 frame sequence and a video under review/, and prints
// fps, memory, console errors and the Hiosis contract checks.
const { chromium } = require('playwright-core');
const fs = require('fs');
const { execSync } = require('child_process');
const BASE = 'http://127.0.0.1:8090/';
const OUT = 'review';
const which = process.argv[2] || 'all';
fs.mkdirSync(`${OUT}/demo-frames`, { recursive: true });

const launch = () => chromium.launch({ channel: 'chrome', headless: true, args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist', '--enable-precise-memory-info', '--autoplay-policy=no-user-gesture-required'] });

async function open(browser, query, opts = {}) {
  const context = await browser.newContext({ viewport: { width: 1920, height: 1080 }, ...opts });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', e => errors.push('pageerror: ' + e.message.slice(0, 300)));
  page.on('console', m => { if (m.type() === 'error') errors.push('console: ' + m.text().slice(0, 300)); });
  await page.addInitScript(() => {
    window.__finishes = [];
    window.addEventListener('arena:finish', e => window.__finishes.push(e.detail));
  });
  await page.goto(BASE + query);
  return { context, page, errors };
}

const fps = page => page.evaluate(() => new Promise(done => {
  let n = 0; const t0 = performance.now(); let worst = 0; let last = t0;
  const tick = () => { const now = performance.now(); worst = Math.max(worst, now - last); last = now; n++;
    if (now - t0 < 5000) requestAnimationFrame(tick); else done({ fps: n / ((now - t0) / 1000), worstMs: worst }); };
  requestAnimationFrame(tick);
}));

async function memory(page) {
  const js = await page.evaluate(() => performance.memory ? Math.round(performance.memory.usedJSHeapSize / 1048576) : null);
  let chromeMb = null;
  try {
    const out = execSync("ps -axo rss,command | grep -i 'Google Chrome' | grep -i playwright | grep -v grep | awk '{s+=$1} END {print s}'").toString().trim();
    chromeMb = Math.round(Number(out) / 1024);
  } catch {}
  return { jsHeapMb: js, chromeProcessesRssMb: chromeMb };
}

const state = page => page.evaluate(() => window.arena.state());

async function demo(browser) {
  const { context, page, errors } = await open(browser, '?demo=1', { recordVideo: { dir: `${OUT}/video`, size: { width: 1280, height: 720 } } });
  const t0 = Date.now();
  await page.waitForFunction(() => window.arena.state().phase !== 'waiting', null, { timeout: 180000 });
  console.log('demo: loaded and counting down after', ((Date.now() - t0) / 1000).toFixed(1), 's');
  await page.waitForFunction(() => window.arena.state().phase === 'fight', null, { timeout: 30000 });
  const fightStart = Date.now();
  let frame = 0;
  const measures = [];
  const states = [];
  while (true) {
    const s = await state(page);
    states.push(s);
    if (s.phase === 'finished') break;
    if ((Date.now() - fightStart) > 120000) { console.log('demo: TIMEOUT'); break; }
    if (frame % 40 === 20) measures.push(await fps(page));
    await page.screenshot({ path: `${OUT}/demo-frames/frame-${String(frame).padStart(3, '0')}.jpg`, quality: 70, type: 'jpeg' });
    frame++;
    await page.waitForTimeout(250);
  }
  const fightSeconds = (Date.now() - fightStart) / 1000;
  await page.waitForTimeout(4500);
  await page.screenshot({ path: `${OUT}/demo-result.png` });
  const finishes = await page.evaluate(() => window.__finishes);
  const final = await state(page);
  console.log('demo: fight lasted', fightSeconds.toFixed(1), 's of wall time; frames', frame);
  console.log('demo: final state', JSON.stringify(final));
  console.log('demo: arena:finish events', JSON.stringify(finishes));
  const ok = finishes.length === 1 && finishes[0].stocks.includes(0) && finishes[0].outcome === final.winner;
  console.log('demo: contract', ok ? 'OK' : 'FAILED');
  console.log('demo: fps samples', measures.map(m => `${m.fps.toFixed(1)} (worst ${m.worstMs.toFixed(0)} ms)`).join(', '));
  console.log('demo: memory', JSON.stringify(await memory(page)));
  console.log('demo: errors', errors.length ? errors.join('\n  ') : 'none');
  await context.close();
}

async function hosted(browser) {
  const { context, page, errors } = await open(browser, '?hosted=1&p1=Team%20Nova&p2=Zenith&cpu=2&seed=5');
  await page.waitForTimeout(12000);
  const before = await state(page);
  await page.screenshot({ path: `${OUT}/hosted-waiting.png` });
  console.log('hosted: before start', JSON.stringify(before));
  await page.evaluate(() => window.arena.start());
  await page.waitForTimeout(1500);
  console.log('hosted: after start', JSON.stringify(await state(page)));
  await page.waitForTimeout(3500);
  await page.screenshot({ path: `${OUT}/hosted-fight.png` });
  console.log('hosted: then', JSON.stringify(await state(page)));
  console.log('hosted: errors', errors.length ? errors.join('\n  ') : 'none');
  await context.close();
}

async function title(browser) {
  const { context, page, errors } = await open(browser, '');
  await page.waitForTimeout(12000);
  await page.screenshot({ path: `${OUT}/title.png` });
  console.log('title: state', JSON.stringify(await state(page)), 'errors', errors.length ? errors.join(' | ') : 'none');
  await context.close();
}

async function play(browser) {
  // One human (P1) against the CPU, driven from the keyboard.
  const { context, page, errors } = await open(browser, '?p1=Tester');
  await page.waitForTimeout(10000);
  await page.click('canvas');
  await page.keyboard.press('Enter');
  await page.waitForFunction(() => window.arena.state().phase === 'fight', null, { timeout: 20000 });
  const down = async (k, ms) => { await page.keyboard.down(k); await page.waitForTimeout(ms); await page.keyboard.up(k); };
  await down('KeyD', 700);
  for (let i = 0; i < 6; i++) { await down('KeyF', 60); await page.waitForTimeout(110); }
  await down('KeyG', 60);
  await page.waitForTimeout(300);
  await page.screenshot({ path: `${OUT}/play-keyboard.png` });
  await page.keyboard.down('KeyH'); await down('KeyA', 80); await page.keyboard.up('KeyH');
  await page.waitForTimeout(1200);
  console.log('play: state after inputs', JSON.stringify(await state(page)));
  console.log('play: fps', JSON.stringify(await fps(page)));
  console.log('play: errors', errors.length ? errors.join('\n  ') : 'none');
  await context.close();
}

(async () => {
  const browser = await launch();
  if (which === 'all' || which === 'title') await title(browser);
  if (which === 'all' || which === 'hosted') await hosted(browser);
  if (which === 'all' || which === 'play') await play(browser);
  if (which === 'all' || which === 'demo') await demo(browser);
  await browser.close();
})().catch(e => { console.error(e); process.exitCode = 1; });
