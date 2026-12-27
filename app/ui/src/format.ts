// Numbers as APA style writes them, for the few places that show results outside the engine's own tables.

const MINUS = '\u2212';

export function num(v: number | null | undefined, decimals = 2): string {
  if (v === null || v === undefined || !Number.isFinite(v)) return '\u2014';
  const s = Math.abs(v).toFixed(decimals);
  return (v < 0 && Number(s) !== 0 ? MINUS : '') + s;
}

/** For values that can't pass 1, such as p, CFI and RMSEA. */
export const bare = (v: number | null | undefined, decimals = 3): string => num(v, decimals).replace(/^(\u2212?)0\./, '$1.');

export function pText(p: number | null | undefined): string {
  if (p === null || p === undefined || !Number.isFinite(p)) return '';
  return p < 0.001 ? 'p < .001' : `p = ${bare(p)}`;
}

export const count = (n: number): string => n.toLocaleString('en-US');

export const plural = (n: number, one: string, many = `${one}s`): string => `${count(n)} ${n === 1 ? one : many}`;

export function series(items: string[]): string {
  if (items.length < 3) return items.join(' and ');
  return `${items.slice(0, -1).join(', ')}, and ${items[items.length - 1]}`;
}

/** Splits a results paragraph into plain and *italic* pieces. */
export function italics(text: string): { text: string; italic: boolean }[] {
  return text
    .split('*')
    .map((t, k) => ({ text: t, italic: k % 2 === 1 }))
    .filter((p) => p.text);
}
