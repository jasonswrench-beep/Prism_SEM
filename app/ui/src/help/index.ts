// The help pages, in reading order. Each is a Markdown file in `pages`, named after its id.

export const GROUPS: { title: string; pages: string[] }[] = [
  { title: 'Learn', pages: ['start', 'first-model'] },
  { title: 'Data and model', pages: ['data', 'matrix', 'drawing', 'building', 'syntax', 'methods', 'ordinal', 'ready'] },
  { title: 'Results', pages: ['fit', 'estimates', 'effects', 'reliability', 'misfit', 'comparing', 'groups', 'growth', 'report'] },
  { title: 'Look up', pages: ['projects', 'keyboard', 'words', 'accuracy'] },
];
export const ORDER = GROUPS.flatMap((g) => g.pages);

export interface Page {
  id: string;
  title: string;
  text: string;
}

export const titleOf = (text: string) => /^# (.+)/.exec(text)?.[1].trim() ?? '';

/** The words of a page without its markup, for searching and for the lines shown with what was found. */
export const plain = (text: string) =>
  text
    .replace(/^#{1,4} .*$/gm, (h) => `${h.replace(/^#+ /, '')}.`)
    .replace(/^```$|^\|[\s:|-]+\|$/gm, '')
    .replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
    .replace(/\*\*|`|(?<!\w)\*(?=\S)|(?<=\S)\*(?!\w)/g, '')
    .replace(/^\s*(- |\d+\. )/gm, '')
    .replace(/\|/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();

export interface Found {
  page: Page;
  around: string;
}

/** The pages that hold every word asked for, those with the words in their title first, then those that use them most. */
export function search(pages: Page[], query: string): Found[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return pages
    .map((page) => {
      const body = plain(page.text);
      const low = body.toLowerCase();
      if (!words.every((w) => low.includes(w))) return null;
      const titled = words.filter((w) => page.title.toLowerCase().includes(w)).length;
      const uses = words.reduce((n, w) => n + low.split(w).length - 1, 0);
      const at = low.indexOf(words[0], page.title.length);
      const from = at < 50 ? 0 : low.indexOf(' ', at - 50) + 1;
      const around = `${from ? '… ' : ''}${body.slice(from, from + 130).trim()} …`;
      return { page, around, rank: titled * 1000 + uses };
    })
    .filter((x) => x !== null)
    .sort((a, b) => b.rank - a.rank);
}
