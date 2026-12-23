// Browser smoke test for linchpinDocs (page-mode host).
// Usage: node smoke.cjs <base-url> <output-docx-path> [fixture-url]
//   e.g. node smoke.cjs http://127.0.0.1:8799 saved.docx /fixture.docx
// Env: PLAYWRIGHT_MODULE (default "playwright"), CHROMIUM_PATH (optional).
// Exits 1 on any failed assertion. Polls for conditions; no fixed sleeps > 1s.
const fs = require('fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const INSERTED_TEXT = 'SYNTHETIC EDIT ';
const failures = [];
function check(cond, message) {
  if (!cond) failures.push(message);
  console.log((cond ? 'ok - ' : 'FAIL - ') + message);
}

async function main() {
  const base = (process.argv[2] || 'http://127.0.0.1:8799').replace(/\/$/, '');
  const outPath = process.argv[3];
  const fixtureUrl = process.argv[4] || '/fixture.docx';
  if (!outPath) throw new Error('usage: node smoke.cjs <base-url> <output-docx-path> [fixture-url]');

  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM_PATH || undefined,
    args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  });
  const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  const consoleLog = [];
  const external = [];
  page.on('console', (m) => consoleLog.push(m.type() + ': ' + m.text()));
  page.on('pageerror', (e) => consoleLog.push('ERR ' + e.message));
  page.on('request', (r) => {
    const u = r.url();
    if (!u.startsWith(base) && !u.startsWith('data:') && !u.startsWith('blob:')) external.push(u);
  });

  await page.goto(base + '/index.html');

  // Started: the loading message is gone. A failed start leaves it on the page with the error.
  let ready = true;
  try {
    await page.waitForFunction(
      () => {
        const l = document.getElementById('wordcraft_loading');
        return !l || getComputedStyle(l).display === 'none'; // WordCraft removes it on start
      },
      null, { timeout: 60000 });
  } catch { ready = false; }
  check(ready, 'the editor started within 60s (loading message gone)');

  // Record save events from now on (save only happens after Ctrl+S below).
  await page.evaluate(() => {
    window.__wcSaves = [];
    document.getElementById('wordcraft_canvas').addEventListener('wordcraft:save', (e) => {
      window.__wcSaves.push({ name: e.detail.name, bytes: Array.from(new Uint8Array(e.detail.bytes)) });
    });
  });

  // Open the fixture through the host event.
  await page.evaluate(async ([fixtureUrl]) => {
    const bytes = await (await fetch(fixtureUrl)).arrayBuffer();
    document.getElementById('wordcraft_canvas').dispatchEvent(
      new CustomEvent('wordcraft:open', { detail: { name: 'affidavit.docx', bytes } }));
  }, [fixtureUrl]);

  // The fixture opens on a later frame; text inserted before that would go into the blank document.
  let opened = false;
  for (let attempt = 0; attempt < 80 && !opened; attempt++) {
    opened = await page.evaluate(async () => {
      try { return JSON.stringify(await window.wordcraft.docInspect()).includes('SAMPLE PLAINTIFF'); } catch { return false; }
    });
    if (!opened) await page.waitForTimeout(250);
  }
  check(opened, 'the fixture opened in the editor');

  // Poll until the API is usable and the insert succeeds (retry, no long sleeps).
  let inserted = false;
  for (let attempt = 0; attempt < 40 && !inserted; attempt++) {
    inserted = await page.evaluate(async (text) => {
      try {
        if (!window.wordcraft || typeof window.wordcraft.execute !== 'function') return false;
        await window.wordcraft.execute('text.insert', { text });
        return true;
      } catch { return false; }
    }, INSERTED_TEXT).catch(() => false);
    if (!inserted) await page.waitForTimeout(250);
  }
  check(inserted, `text inserted via window.wordcraft.execute("text.insert")`);

  await page.mouse.click(640, 500);
  await page.keyboard.press('Control+s');

  let saved = null;
  try {
    await page.waitForFunction(() => window.__wcSaves && window.__wcSaves.length > 0,
      null, { timeout: 30000 });
    saved = await page.evaluate(() => window.__wcSaves[0]);
  } catch { /* stays null */ }
  check(!!saved && saved.bytes && saved.bytes.length > 0, 'Ctrl+S yielded a wordcraft:save event with bytes');
  if (saved) fs.writeFileSync(outPath, Buffer.from(saved.bytes));

  const cspViolations = consoleLog.filter((l) =>
    /content security policy|refused to (load|execute|connect|inline|eval)/i.test(l));
  check(external.length === 0, `no external requests (${external.length ? external.join(', ') : 'none'})`);
  check(cspViolations.length === 0,
    `no CSP violations in console (${cspViolations.length ? cspViolations.join(' | ') : 'none'})`);

  await browser.close();
  if (failures.length) {
    console.error('smoke FAILED: ' + failures.join('; '));
    process.exit(1);
  }
  console.log('smoke PASSED');
}

main().catch((e) => { console.error(e); process.exit(1); });
