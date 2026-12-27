// Guesses which variables belong together from their names, to have something to start a new model from.

import type { DEdge } from './diagram';

export interface ItemGroup {
  name: string;
  items: string[];
}

/** Variables called alike but for a number at the end: bel1, bel2 and bel3 make the group bel. */
export function byName(names: string[]): ItemGroup[] {
  const groups = new Map<string, string[]>();
  for (const n of names) {
    const stem = /^(.*?)[_.]?\d+$/.exec(n)?.[1];
    if (stem) groups.set(stem, [...(groups.get(stem) ?? []), n]);
  }
  return [...groups].filter(([, items]) => items.length > 1).map(([name, items]) => ({ name, items }));
}

/** The factors a model already has, each item with the first factor that it measures. */
export function fromModel(edges: DEdge[], observed: string[]): ItemGroup[] {
  const groups = new Map<string, string[]>();
  const loads = edges.filter((e) => e.kind === 'loading' && observed.includes(e.to));
  const size = (f: string) => loads.filter((e) => e.from === f).length;
  // A general factor measures the items of all the others: the narrower factors go first.
  for (const e of [...loads].sort((a, b) => size(a.from) - size(b.from))) {
    if (![...groups.values()].flat().includes(e.to)) groups.set(e.from, [...(groups.get(e.from) ?? []), e.to]);
  }
  return [...groups].filter(([, items]) => items.length > 1).map(([name, items]) => ({ name, items: observed.filter((o) => items.includes(o)) }));
}
