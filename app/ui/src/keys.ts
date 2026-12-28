// Keyboard shortcuts, written the way this computer writes them.

export const isMac = typeof navigator !== 'undefined' && /Mac/.test(navigator.userAgent);

const MAC: [RegExp, string][] = [
  [/\bCtrl\+Y\b/g, '⇧⌘Z'],
  [/\bCtrl\+Shift\+(\w+)/g, '⇧⌘$1'],
  [/\bCtrl\+Enter\b/g, '⌘Return'],
  [/\bCtrl\+(\w+)/g, '⌘$1'],
  [/\bF1\b/g, '⌘?'],
];

/** Text that names shortcuts as Windows does, with a Mac's own in their place on a Mac: Ctrl+Shift+S is ⇧⌘S there. */
export const keys = (text: string, mac = isMac) => (mac ? MAC.reduce((t, [from, to]) => t.replace(from, to), text) : text);

/** Whether the key that shortcuts are made with is down. On a Mac, Ctrl with a letter moves the cursor in a text. */
export const withCommand = (e: { ctrlKey: boolean; metaKey: boolean }) => (isMac ? e.metaKey : e.ctrlKey || e.metaKey);
