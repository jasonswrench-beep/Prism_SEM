// Tries the installed Windows program: starts it the way File Explorer would and works in its window, which is reached
// through the web view's debugging port. Run by check.ps1.

const assert = require('node:assert/strict');
const { execFileSync, spawn } = require('node:child_process');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { chromium } = require('playwright-core');

const [exe, out] = process.argv.slice(2);
const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'Prism SEM é '));
const PORT = 9333;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

async function start(file) {
  const program = spawn(exe, file ? [file] : [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` } });
  const ended = new Promise((r) => program.on('exit', r));
  let browser;
  for (let k = 0; !browser; k++) {
    assert.equal(program.exitCode, null, 'the program stopped by itself');
    assert.ok(k < 60, 'no window appeared');
    browser = await chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => wait(1000));
  }
  let page;
  for (let k = 0; !page && k < 30; k++) {
    page = browser.contexts()[0]?.pages()[0];
    if (!page) await wait(500);
  }
  assert.ok(page, 'the window has no page');
  page.setDefaultTimeout(15000);
  const button = (name) => page.getByRole('button', { name, exact: true });
  await button('Data').waitFor();
  const call = (cmd, args) => page.evaluate(([cmd, args]) => window.__TAURI_INTERNALS__.invoke('call', { cmd, args }), [cmd, args]);
  // Asks the window to close, as its X does.
  const close = () => execFileSync('powershell', ['-NoProfile', '-Command', `(Get-Process -Id ${program.pid}).CloseMainWindow()`]);
  const gone = () => Promise.race([ended, wait(15000).then(() => assert.fail('the window did not close'))]);
  return { page, button, call, close, gone, shot: (name) => page.screenshot({ path: path.join(out, `${name}.png`) }) };
}

const example = (p) => p.page.getByRole('button', { name: 'Open an example' }).click();

(async () => {
  let p = await start();
  await p.shot('1-start');
  await example(p);
  await p.page.locator('.examples label').first().waitFor();
  await p.button('Open').click();
  await p.page.locator('.node').first().waitFor();
  await p.shot('2-model');
  await p.button('Estimate').click();
  await p.page.locator('.tiles').waitFor();
  assert.match(await p.page.locator('.tiles').innerText(), /35\.63/);
  await p.page.keyboard.press('F1');
  await p.page.getByRole('heading', { name: 'Reading the fit' }).waitFor();
  await p.shot('3-results');
  console.log('An example was opened and estimated, and help opened.');

  // The window stays on its own page.
  const address = p.page.url();
  await p.page.evaluate(() => void (location.href = 'https://example.com/'));
  await wait(2000);
  assert.equal(p.page.url(), address, 'the window left its own page');

  // Leaving with unsaved work asks first.
  p.close();
  await p.page.getByRole('dialog').getByText('Save changes first?').waitFor();
  await p.button('Cancel').click();
  const project = path.join(folder, 'Étude 1.psem');
  await p.call('save_project', { path: project });
  for (const ext of ['pdf', 'png', 'svg']) await p.call('export_diagram', { id: 1, path: path.join(folder, `diagram.${ext}`) });
  for (const f of ['diagram.pdf', 'diagram.png', 'diagram.svg']) assert.ok(fs.statSync(path.join(folder, f)).size > 1000, f);
  p.close();
  await p.gone();
  console.log('It asked about unsaved work, saved, exported and closed.');

  p = await start(project);
  await p.page.locator('.tiles').waitFor();
  await p.page.getByText('Étude 1').first().waitFor();
  console.log('The project opened from its file, with its results.');

  // The same project in a second window, which shares the first one's web view and so its debugging port.
  const second = spawn(exe, [project], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}` } });
  let other;
  for (let k = 0; !other && k < 30; k++) {
    other = p.page.context().pages().find((x) => x !== p.page);
    if (!other) await wait(500);
  }
  assert.ok(other, 'no second window appeared');
  await other.getByText('This project is already open').waitFor({ timeout: 15000 });
  await other.screenshot({ path: path.join(out, '5-already-open.png') });
  second.kill();

  // A file that was changed meanwhile isn't written over unasked.
  const theirs = Buffer.concat([fs.readFileSync(project), Buffer.from('changed')]);
  fs.writeFileSync(project, theirs);
  await p.page.keyboard.press('Control+s');
  await p.page.getByRole('dialog').getByText('This project was saved somewhere else').waitFor();
  await p.button('Cancel').click();
  assert.deepEqual(fs.readFileSync(project), theirs, 'the file was written over');
  p.close();
  await p.gone();
  console.log('A second window and a file changed elsewhere were both noticed.');

  const data = path.join(folder, 'some data.csv');
  fs.writeFileSync(data, 'x,y\n' + Array.from({ length: 40 }, (_, k) => `${k % 7},${(k * 3) % 11}`).join('\n'));
  p = await start(data);
  await p.page.getByRole('button', { name: 'Add x to the diagram' }).waitFor();
  await p.shot('4-data-file');
  p.close();
  await p.page.getByRole('dialog').getByText('Save changes first?').waitFor();
  await p.button("Don't save").click();
  await p.gone();
  const copies = path.join(process.env.LOCALAPPDATA, 'io.github.jasonswrench-beep.prismsem', 'recovery');
  assert.deepEqual(fs.existsSync(copies) ? fs.readdirSync(copies) : [], [], 'a copy of unwanted work was kept');
  console.log('A data file opened on the Model screen.');
  process.exit(0);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
