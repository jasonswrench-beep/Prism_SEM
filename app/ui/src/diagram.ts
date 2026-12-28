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

type Point = [number, number];
type Piece = [Point, Point];
/** A box by its middle and its size. */
type Area = [Point, number, number];

export interface Route {
  from: Point;
  /** The control point of a covariance's curve. */
  bend?: Point;
  to: Point;
  /** The middle of the label. */
  label: Point;
}

const along = (r: Route, t: number): Point => {
  const u = 1 - t;
  const c = r.bend;
  const at = (k: 0 | 1) => (c ? u * u * r.from[k] + 2 * u * t * c[k] + t * t * r.to[k] : u * r.from[k] + t * r.to[k]);
  return [at(0), at(1)];
};
/** The line as straight pieces. */
const pieces = (r: Route): Piece[] => {
  const n = r.bend ? 12 : 1;
  return Array.from({ length: n }, (_, k) => [along(r, k / n), along(r, (k + 1) / n)]);
};
const cross = (a: Piece, b: Piece) => {
  const turn = (p: Point, q: Point, r: Point) => (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
  return turn(a[0], a[1], b[0]) * turn(a[0], a[1], b[1]) < 0 && turn(b[0], b[1], a[0]) * turn(b[0], b[1], a[1]) < 0;
};
const overlap = (a: Area, b: Area) => Math.abs(a[0][0] - b[0][0]) < (a[1] + b[1]) / 2 && Math.abs(a[0][1] - b[0][1]) < (a[2] + b[2]) / 2;
/** Whether a straight piece passes through a box. */
const through = ([p, q]: Piece, [m, w, h]: Area) => {
  let t0 = 0;
  let t1 = 1;
  for (const [k, half] of [
    [0, w / 2],
    [1, h / 2],
  ] as const) {
    const d = q[k] - p[k];
    if (Math.abs(d) < 1e-9) {
      if (Math.abs(p[k] - m[k]) >= half) return false;
    } else {
      const a = (m[k] - half - p[k]) / d;
      const b = (m[k] + half - p[k]) / d;
      t0 = Math.max(t0, Math.min(a, b));
      t1 = Math.min(t1, Math.max(a, b));
    }
  }
  return t0 < t1;
};

export const labelSize = (label: string) => ({ w: [...label].length * 8 + 8, h: 18 });

/** Where along its line a label may go, best first. */
const PLACES = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.2, 0.8];

/** The lines of these arrows, in the same order; null for one without both its ends. A covariance bows away from the
 * middle of the diagram, or to the other side when it meets fewer arrows there. A label stands in the middle of its
 * arrow, or as near to it as leaves every one to be read. The engine draws the same ones (`routes` in diagram.rs). */
export function routes(nodes: DNode[], edges: { edge: DEdge; label: string }[]): (Route | null)[] {
  const areas = nodes.map((n): Area => [[n.x, n.y], size(n).w, size(n).h]);
  const box = bounds(nodes);
  const byName = new Map(nodes.map((n) => [n.name, n]));
  const ends = edges.map(({ edge }) => [byName.get(edge.from), byName.get(edge.to)] as const);
  const straight = (a: DNode, b: DNode): Route => ({ from: boundary(a, b.x, b.y), to: boundary(b, a.x, a.y), label: [0, 0] });
  const lines = edges.flatMap(({ edge }, k): Piece[] => {
    const [a, b] = ends[k];
    if (edge.kind === 'covariance' || !a || !b) return [];
    const r = straight(a, b);
    return [[r.from, r.to]];
  });
  const out = edges.map(({ edge }, k): Route | null => {
    const [a, b] = ends[k];
    if (!a || !b) return null;
    if (edge.kind !== 'covariance') return straight(a, b);
    const mx = (a.x + b.x) / 2;
    const my = (a.y + b.y) / 2;
    const len = Math.max(Math.hypot(b.x - a.x, b.y - a.y), 1e-9);
    const nx = -(b.y - a.y) / len;
    const ny = (b.x - a.x) / len;
    const extent = (n: DNode) => (Math.abs(nx) * size(n).w) / 2 + (Math.abs(ny) * size(n).h) / 2;
    // Enough to clear the variables' own extent, so two stacked boxes get a visible curve beside them.
    const bow = 0.25 * len + 25 + Math.max(extent(a), extent(b));
    const side = nx * (mx - (box.x0 + box.x1) / 2) + ny * (my - (box.y0 + box.y1) / 2) >= 0 ? 1 : -1;
    const curve = (side: number): Route => {
      const c: Point = [mx + side * nx * bow, my + side * ny * bow];
      return { from: boundary(a, ...c), bend: c, to: boundary(b, ...c), label: [0, 0] };
    };
    const met = (r: Route) => {
      const p = pieces(r);
      return lines.filter((l) => p.some((q) => cross(q, l))).length + 3 * nodes.filter((n, j) => n !== a && n !== b && p.some((q) => through(q, areas[j]))).length;
    };
    const [this_, other] = [curve(side), curve(-side)];
    return met(other) < met(this_) ? other : this_;
  });
  const all = out.map((r) => (r ? pieces(r) : []));
  const placed: (Area | null)[] = out.map(() => null);
  // Twice, so that the first labels also make way for the last.
  for (let round = 0; round < 2; round++)
    out.forEach((r, k) => {
      if (!r) return;
      r.label = along(r, 0.5);
      if (!edges[k].label) return;
      const { w, h } = labelSize(edges[k].label);
      let least = Infinity;
      for (const t of PLACES) {
        const here: Area = [along(r, t), w, h];
        const cost = 20 * placed.filter((p, j) => j !== k && p && overlap(p, here)).length + 20 * areas.filter((n) => overlap(n, here)).length + all.filter((p, j) => j !== k && p.some((q) => through(q, here))).length;
        if (cost < least) [least, r.label] = [cost, here[0]];
      }
      placed[k] = [r.label, w, h];
    });
  return out;
}

/** An arrow's line for the page. */
export const pathOf = ({ from, bend, to }: Route) => `M${from} ${bend ? `Q${bend} ` : 'L'}${to}`;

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
