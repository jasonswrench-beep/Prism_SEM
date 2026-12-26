// The path diagram as the engine returns it, and the geometry the canvas draws it with. The syntax is the model: the
// engine reads the diagram from it and writes changes back into it. Sizes and curves follow the engine's own drawing
// (crates/prism-sem-engine/src/analysis/sem/diagram.rs), so an exported figure matches the screen.

export type NodeKind = 'observed' | 'latent' | 'composite';
export type EdgeKind = 'loading' | 'composite' | 'regression' | 'covariance';

export interface DNode {
  name: string;
  kind: NodeKind;
  x: number;
  y: number;
}

export interface DEdge {
  from: string;
  to: string;
  kind: EdgeKind;
  modifier?: string | null;
}

export interface Diagram {
  nodes: DNode[];
  edges: DEdge[];
  /** Lines the diagram doesn't draw: defined effects, constraints, means, variances. */
  extras: string[];
}

export function size(n: Pick<DNode, 'name' | 'kind'>): { w: number; h: number } {
  const text = Math.ceil([...n.name].length * 8);
  return n.kind === 'observed' ? { w: Math.max(76, text + 20), h: 36 } : { w: Math.max(104, text + 36), h: 60 };
}

/** The parameter an arrow is, as the results name it. */
export function paramName(e: DEdge): string {
  switch (e.kind) {
    case 'loading':
      return `${e.from} =~ ${e.to}`;
    case 'composite':
      return `${e.to} <~ ${e.from}`;
    case 'regression':
      return `${e.to} ~ ${e.from}`;
    default:
      return `${e.from} ~~ ${e.to}`;
  }
}

/** The same parameter in words, for people who don't read the syntax. */
export function inWords(e: DEdge): string {
  switch (e.kind) {
    case 'loading':
      return `${e.from} is measured by ${e.to}`;
    case 'composite':
      return `${e.to} is formed from ${e.from}`;
    case 'regression':
      return `${e.from} predicts ${e.to}`;
    default:
      return `${e.from} covaries with ${e.to}`;
  }
}

export const sameEdge = (a: DEdge, b: DEdge) => a.kind === b.kind && ((a.from === b.from && a.to === b.to) || (a.kind === 'covariance' && a.from === b.to && a.to === b.from));

/** A covariance fixed at 0, which a figure shows by drawing no arrow. */
export const isAbsent = (e: DEdge) => e.kind === 'covariance' && !!e.modifier?.trim() && Number(e.modifier) === 0;

/** What an arrow drawn from `a` to `b` means, from the kinds of its ends. */
export function inferKind(a: DNode, b: DNode): EdgeKind {
  if (a.kind === 'latent' && b.kind === 'observed') return 'loading';
  if (a.kind === 'observed' && b.kind === 'composite') return 'composite';
  return 'regression';
}

/** Where the line from a variable's center toward (tx, ty) leaves its outline. */
export function boundary(n: DNode, tx: number, ty: number): [number, number] {
  const dx = tx - n.x;
  const dy = ty - n.y;
  const { w, h } = size(n);
  const t = n.kind === 'observed' ? Math.min(Math.abs(dx) > 1e-9 ? w / 2 / Math.abs(dx) : Infinity, Math.abs(dy) > 1e-9 ? h / 2 / Math.abs(dy) : Infinity) : 1 / Math.sqrt((dx / (w / 2)) ** 2 + (dy / (h / 2)) ** 2);
  const s = Math.min(t, 1);
  return [n.x + dx * s, n.y + dy * s];
}

export interface Box {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

export function bounds(nodes: DNode[]): Box {
  const b = { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity };
  for (const n of nodes) {
    const { w, h } = size(n);
    b.x0 = Math.min(b.x0, n.x - w / 2);
    b.x1 = Math.max(b.x1, n.x + w / 2);
    b.y0 = Math.min(b.y0, n.y - h / 2);
    b.y1 = Math.max(b.y1, n.y + h / 2);
  }
  return Number.isFinite(b.x0) ? b : { x0: 0, y0: 0, x1: 0, y1: 0 };
}

/** The line of an arrow and the place of its label. A covariance bows away from the middle of the diagram. */
export function route(a: DNode, b: DNode, kind: EdgeKind, box: Box): { d: string; lx: number; ly: number } {
  if (kind !== 'covariance') {
    const [sx, sy] = boundary(a, b.x, b.y);
    const [ex, ey] = boundary(b, a.x, a.y);
    return { d: `M${sx},${sy} L${ex},${ey}`, lx: (sx + ex) / 2, ly: (sy + ey) / 2 };
  }
  const mx = (a.x + b.x) / 2;
  const my = (a.y + b.y) / 2;
  const len = Math.max(Math.hypot(b.x - a.x, b.y - a.y), 1e-9);
  const nx = -(b.y - a.y) / len;
  const ny = (b.x - a.x) / len;
  const extent = (n: DNode) => (Math.abs(nx) * size(n).w) / 2 + (Math.abs(ny) * size(n).h) / 2;
  const bow = 0.25 * len + 25 + Math.max(extent(a), extent(b));
  const side = nx * (mx - (box.x0 + box.x1) / 2) + ny * (my - (box.y0 + box.y1) / 2) >= 0 ? 1 : -1;
  const cx = mx + side * nx * bow;
  const cy = my + side * ny * bow;
  const [sx, sy] = boundary(a, cx, cy);
  const [ex, ey] = boundary(b, cx, cy);
  return { d: `M${sx},${sy} Q${cx},${cy} ${ex},${ey}`, lx: 0.25 * sx + 0.5 * cx + 0.25 * ex, ly: 0.25 * sy + 0.5 * cy + 0.25 * ey };
}

/** What stands before a variable in the syntax, taken apart: "0.5*a" is the label a on a value fixed at 0.5. */
export interface Modifier {
  label: string;
  value: 'free' | 'fixed';
  fixed: string;
  /** Parts the panel doesn't edit, such as start(0.5), kept as they are. */
  other: string[];
}

export function readModifier(m?: string | null): Modifier {
  const out: Modifier = { label: '', value: 'free', fixed: '', other: [] };
  for (const part of (m ?? '').split('*').map((p) => p.trim()).filter(Boolean)) {
    if (part === 'NA') continue;
    if (Number.isFinite(Number(part))) {
      out.value = 'fixed';
      out.fixed = part;
    } else if (/^[\p{L}_.][\p{L}\p{N}_.]*$/u.test(part)) out.label = part;
    else out.other.push(part);
  }
  return out;
}

/** Puts it together again. A loading that would be fixed by default needs NA to be free. */
export function writeModifier(m: Modifier, fixedByDefault: boolean): string | null {
  const parts = [...m.other];
  if (m.value === 'fixed') parts.push(m.fixed.trim() || '1');
  else if (fixedByDefault) parts.push('NA');
  if (m.label.trim()) parts.push(m.label.trim());
  return parts.join('*') || null;
}

/** Whether a loading is the one that sets its factor's scale: the first, unless the factors' variances are fixed. */
export function setsScale(e: DEdge, edges: DEdge[], stdLv: boolean): boolean {
  return !stdLv && e.kind === 'loading' && edges.find((x) => x.kind === 'loading' && x.from === e.from) === e;
}

/** What the diagram writes on an arrow. */
export function edgeLabel(e: DEdge, edges: DEdge[], stdLv: boolean): string {
  if (e.modifier) return e.modifier;
  return setsScale(e, edges, stdLv) ? '1' : '';
}
