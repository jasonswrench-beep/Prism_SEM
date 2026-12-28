// The one door between the window and the engine.
//
// In the desktop program it calls invoke('call', { cmd, args }); in a browser it posts to the development server
// (crates/prism-sem-app/examples/serve.rs). Both reach the same command layer, so what is tested in a browser is what
// ships. A failure throws an Error whose message can be shown as it is.

export function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function call<T>(cmd: string, args: unknown = {}): Promise<T> {
  if (inTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    try {
      return (await invoke('call', { cmd, args })) as T;
    } catch (e) {
      throw new Error(typeof e === 'string' ? e : String((e as { message?: string })?.message ?? e));
    }
  }
  const token = document.querySelector<HTMLMetaElement>('meta[name="prism-token"]')?.content ?? '';
  let response: Response;
  try {
    response = await fetch(`/api/${cmd}`, { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Prism-Token': token }, body: JSON.stringify(args) });
  } catch {
    throw new Error('The development server is not running.');
  }
  const body = (await response.json()) as { ok?: T; error?: string };
  if (body.error !== undefined) throw new Error(body.error);
  return body.ok as T;
}

/** The file the program was asked to open, if any. It is given out once. */
export async function openedWith(): Promise<string | null> {
  if (!inTauri()) return null;
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<string | null>('opened_with');
}

/** Runs `tell` when a file is opened from Finder while the program is running. Only a Mac does that. */
export async function onFileAsked(tell: () => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen('file-asked', tell);
}
