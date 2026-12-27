// Browser test of the editor inside a host page.
// Usage: node smoke.cjs <base-url> <output-docx-path> [fixture-url]
//   e.g. node smoke.cjs http://127.0.0.1:8799 saved.docx /fixture.docx
// Env: PLAYWRIGHT_MODULE (default "playwright"), CHROMIUM_PATH (optional),
//      SCREENSHOT (optional path of a picture of the editor with the document open).
// Exits 1 on any failed check. Polls for conditions; no fixed sleep over 1 s.
// All input is by mouse and keyboard, as a person's: the page API has no typing command.
const fs = require('fs');
const { chromium } = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

const TYPED = 'SYNTHETIC EDIT ';
const USER = 'Robin Synthetic';
const failures = [];
function check(cond, message) {
  if (!cond) failures.push(message);
  console.log((cond ? 'ok - ' : 'FAIL - ') + message);
}

async function until(page, what, times = 80) {
  for (let i = 0; i < times; i++) {
    if (await what().catch(() => false)) return true;
    await page.waitForTimeout(250);
  }
  return false;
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
  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  // Chrome gives this permission to the page in front. A browser without a window does not.
  await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: base });
  const page = await context.newPage();
  const consoleLog = [];
  const external = [];
  const opened = [];
  page.on('console', (m) => consoleLog.push(`${m.type()}: ${m.text()} ${m.location().url}`));
  page.on('pageerror', (e) => consoleLog.push('ERR ' + e.message));
  page.on('filechooser', () => opened.push('a file chooser'));
  context.on('page', (p) => { if (p !== page) opened.push('a page: ' + p.url()); });
  context.on('request', (r) => {
    const u = r.url();
    if (!u.startsWith(base) && !u.startsWith('data:') && !u.startsWith('blob:')) external.push(u);
  });

  const started = Date.now();
  await page.goto(`${base}/index.html?author=${encodeURIComponent(USER)}`);
  let ready = true;
  try {
    // The app removes the loading message on start; a failed start leaves it with the error.
    await page.waitForFunction(() => {
      const l = document.getElementById('wordcraft_loading');
      return !l || getComputedStyle(l).display === 'none';
    }, null, { timeout: 60000 });
  } catch { ready = false; }
  const startMs = Date.now() - started;
  check(ready, 'the editor started within 60 s (loading message gone)');

  await page.evaluate(() => {
    window.__saves = [];
    document.getElementById('wordcraft_canvas').addEventListener('wordcraft:save', (e) => {
      window.__saves.push({ name: e.detail.name, bytes: Array.from(new Uint8Array(e.detail.bytes)) });
    });
  });
  const text = () => page.evaluate(async () => JSON.stringify(await window.wordcraft.docInspect()));
  const saves = () => page.evaluate(() => window.__saves.length);

  const sent = Date.now();
  await page.evaluate(async ([fixtureUrl]) => {
    const bytes = await (await fetch(fixtureUrl)).arrayBuffer();
    document.getElementById('wordcraft_canvas').dispatchEvent(
      new CustomEvent('wordcraft:open', { detail: { name: 'affidavit.docx', bytes } }));
  }, [fixtureUrl]);
  check(await until(page, async () => (await text()).includes('SAMPLE PLAINTIFF')), 'the document opened in the editor');
  const openMs = Date.now() - sent;

  // The page API: reading the document and four commands, nothing else.
  const api = await page.evaluate(async () => {
    const tries = {};
    const attempt = async (name, call) => {
      try { const r = await call(); tries[name] = !(r && r.ok === false); } catch { tries[name] = false; }
    };
    await attempt('text.insert', () => window.wordcraft.execute('text.insert', { text: 'INJECTED' }));
    await attempt('tools.macros', () => window.wordcraft.execute('tools.macros', {}));
    await attempt('insert.link to a script', () => window.wordcraft.execute('insert.link', { url: 'javascript:alert(1)', text: 'INJECTED' }));
    await attempt('ui.discord', () => window.wordcraft.execute('ui.discord', {}));
    await attempt('ui.screenshot', () => window.wordcraft.request('ui.screenshot', {}));
    await attempt('engine.commands', () => window.wordcraft.request('engine.commands', {}));
    return { functions: Object.keys(window.wordcraft).sort(), tries };
  });
  check(JSON.stringify(api.functions) === JSON.stringify(['docInspect', 'execute', 'request']),
    `the page API has only docInspect, execute and request (${api.functions.join(', ')})`);
  for (const [name, worked] of Object.entries(api.tries)) check(!worked, `the page API refuses ${name}`);
  check(!(await text()).includes('INJECTED'), 'a refused call changed nothing');

  // Typing, as a person does it.
  await page.mouse.click(640, 560);
  await page.keyboard.press('Control+Home'); // check_docx.py expects the edit in the first paragraph
  await page.keyboard.type(TYPED);
  check(await until(page, async () => (await text()).includes(TYPED.trim())), 'text typed on the keyboard is in the document');
  // A copy and a paste, both with the keys: a page cannot read the clipboard outside a paste event.
  await page.keyboard.press('Shift+Home');
  await page.keyboard.press('Control+c');
  await page.waitForTimeout(500);
  await page.keyboard.press('End');
  await page.keyboard.press('Control+v');
  check(await until(page, async () => (await text()).includes(`"${TYPED}ONTARIO${TYPED}\\n`)), 'copied text is pasted one time');
  await page.keyboard.press('Control+z');
  check(await until(page, async () => !(await text()).includes(`ONTARIO${TYPED}`)), 'Undo removes the pasted text');
  if (process.env.SCREENSHOT) await page.screenshot({ path: process.env.SCREENSHOT });

  // Keys and drops that would put another document in its place.
  for (const key of ['Control+o', 'Control+n', 'Control+F12']) await page.keyboard.press(key);
  await page.evaluate(async ([fixtureUrl]) => {
    const file = new File([await (await fetch(fixtureUrl)).arrayBuffer()], 'other.docx');
    const data = new DataTransfer();
    data.items.add(file);
    const canvas = document.getElementById('wordcraft_canvas');
    for (const type of ['dragover', 'drop']) {
      canvas.dispatchEvent(new DragEvent(type, { dataTransfer: data, bubbles: true, cancelable: true, clientX: 640, clientY: 400 }));
    }
  }, [fixtureUrl]);
  await page.waitForTimeout(1000);
  check((await text()).includes(TYPED.trim()), 'Open, New and a dropped file leave the document in place');
  check(opened.length === 0, `nothing opened outside the page (${opened.join(', ') || 'none'})`);

  const before = await saves();
  await page.mouse.click(640, 560);
  await page.keyboard.press('Control+s');
  check(await until(page, async () => (await saves()) > before, 120), 'Ctrl+S gives the host page the file');
  const saved = await page.evaluate(() => window.__saves[window.__saves.length - 1]);
  if (saved) fs.writeFileSync(outPath, Buffer.from(saved.bytes));
  check(!!saved && saved.name === 'affidavit.docx' && saved.bytes.length > 0, 'the saved file keeps its name and has content');

  const again = await saves();
  await page.evaluate(() => window.wordcraft.execute('file.save', {}));
  check(await until(page, async () => (await saves()) > again, 120), 'the host page can ask for a save');

  const beforePdf = await saves();
  await page.evaluate(() => window.wordcraft.execute('file.exportPdf', {}));
  check(await until(page, async () => (await saves()) > beforePdf, 120), 'the host page can ask for a PDF');
  const pdf = await page.evaluate(() => window.__saves[window.__saves.length - 1]);
  check(pdf.name.endsWith('.pdf') && Buffer.from(pdf.bytes).subarray(0, 5).toString() === '%PDF-', `the PDF arrives as a PDF file (${pdf.name})`);
  await page.evaluate(() => window.wordcraft.execute('insert.link', { url: 'https://example.org/case', text: 'A v. B' }));
  check(await until(page, async () => (await text()).includes('A v. B')), 'the host page can insert text with a secure web link');
  const memoryBytes = await page.evaluate(() => (window.editorMemoryBytes ? window.editorMemoryBytes() : 0));

  // Nothing stays in the browser: read again after the editor is gone, from an empty page of its origin.
  await page.goto(`${base}/assets.json`);
  const stored = await page.evaluate(async () => ({
    localStorage: Object.entries(localStorage), sessionStorage: Object.entries(sessionStorage),
    databases: (await indexedDB.databases()).map((d) => d.name),
    caches: 'caches' in window ? await caches.keys() : [], cookies: document.cookie,
  }));
  for (const [place, found] of Object.entries(stored)) {
    check(found.length === 0, `${place} is empty after the editor closed${found.length ? ': ' + JSON.stringify(found).slice(0, 300) : ''}`);
  }

  const csp = consoleLog.filter((l) => /content security policy|refused to (load|execute|connect|inline|eval)/i.test(l));
  check(external.length === 0, `no request to another origin (${external.length ? external.join(', ') : 'none'})`);
  check(csp.length === 0, `no Content-Security-Policy violation (${csp.length ? csp.join(' | ') : 'none'})`);
  const errors = consoleLog.filter((l) => /^(ERR|error)/.test(l));
  check(errors.length === 0, `no error in the console (${errors.length ? errors.join(' | ').slice(0, 500) : 'none'})`);
  console.log('measured ' + JSON.stringify({ startMs, openMs, memoryMB: Math.round(memoryBytes / 1048576) }));

  await browser.close();
  if (failures.length) {
    console.error('smoke FAILED: ' + failures.join('; '));
    process.exit(1);
  }
  console.log('smoke PASSED');
}

main().catch((e) => { console.error(e); process.exit(1); });
