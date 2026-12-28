// Choosing files. The desktop program uses the system's dialogs; in a browser the caller types a path instead.

import { inTauri } from './bridge';
import { isMac } from './keys';

export const DATA_EXTENSIONS = ['csv', 'tsv', 'txt', 'xlsx', 'xlsm', 'sav', 'zsav', 'dta', 'sas7bdat', 'jasp'];
export const TEXT_FILE = /\.(csv|tsv|txt)$/i;

export interface Kind {
  name: string;
  extensions: string[];
}
export const PROJECT: Kind = { name: 'Prism SEM project', extensions: ['psem'] };
export const DATA: Kind = { name: 'Data files', extensions: DATA_EXTENSIONS };

export type AskPath = (title: string, action: string, initial: string) => Promise<string | null>;

export async function pickToOpen(kind: Kind, title: string, ask: AskPath): Promise<string | null> {
  if (!inTauri()) return ask(title, 'Open', '');
  const { open } = await import('@tauri-apps/plugin-dialog');
  const picked = await open({ title, multiple: false, directory: false, filters: [kind] });
  return typeof picked === 'string' ? picked : null;
}

export async function pickToSave(kinds: Kind[], title: string, suggested: string, ask: AskPath): Promise<string | null> {
  const name = `${suggested.replace(/[\\/:*?"<>|]+/g, ' ').trim() || 'Untitled'}.${kinds[0].extensions[0]}`;
  if (!inTauri()) return ask(title, 'Save', name);
  const { save } = await import('@tauri-apps/plugin-dialog');
  return (await save({ title, defaultPath: name, filters: kinds })) ?? null;
}

/** Puts text on the clipboard with its formatting, for Word, and without, for anything else. */
export async function copyRich(what: Promise<{ html: string; text: string }>): Promise<void> {
  if (isMac) {
    // A Mac's web view lets a click write to the clipboard only at once, so it is given the text as a promise.
    const part = (kind: 'html' | 'text', type: string) => what.then((w) => new Blob([w[kind]], { type }));
    const written = navigator.clipboard.write([new ClipboardItem({ 'text/html': part('html', 'text/html'), 'text/plain': part('text', 'text/plain') })]);
    const ok = await written.then(() => true, () => false);
    // What went wrong while the text was made is the better thing to say.
    await what;
    if (ok) return;
  }
  const { html, text } = await what;
  try {
    await navigator.clipboard.write([new ClipboardItem({ 'text/html': new Blob([html], { type: 'text/html' }), 'text/plain': new Blob([text], { type: 'text/plain' }) })]);
    return;
  } catch {
    // Older web views refuse this; the copy event below works in all of them.
  }
  const onCopy = (e: ClipboardEvent) => {
    e.preventDefault();
    e.clipboardData?.setData('text/html', html);
    e.clipboardData?.setData('text/plain', text);
  };
  document.addEventListener('copy', onCopy, { once: true });
  const ok = document.execCommand('copy');
  document.removeEventListener('copy', onCopy);
  if (!ok) throw new Error('The clipboard is not available here.');
}
