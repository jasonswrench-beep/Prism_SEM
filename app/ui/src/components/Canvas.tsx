// The diagram, drawn and changed by hand. Everything here also works from the keyboard: Tab goes from variable to
// variable and arrow to arrow, the arrow keys move a variable, Enter selects it (or, with the Path and Covariance tools,
// picks the arrow's ends), and Delete removes what is selected. Variables are rectangles and latent variables ovals.

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useApp } from '../context';
import { bounds, edgeLabel, inWords, isAbsent, labelSize, paramName, pathOf, routes, sameEdge, size, type DEdge, type DNode, type NodeKind, type Route } from '../diagram';
import { Modal } from './Modal';
import type { Selection } from './SelectedPanel';

export type Tool = 'select' | 'latent' | 'observed' | 'path' | 'covariance';
type Places = Record<string, [number, number]>;

interface Props {
  tool: Tool;
  hint: string;
  selected: Selection;
  assumed: [string, string][];
  variables: string[];
  onSelect: (s: Selection) => void;
  onConnect: (a: DNode, b: DNode) => void;
  onPlace: (name: string, kind: NodeKind, at?: [number, number]) => Promise<boolean>;
  onPlaceLatent: (at?: [number, number]) => void;
  onRemove: (s: Selection) => void;
  onDone: () => void;
}

const MARGIN = 70;

export function Canvas({ tool, hint, selected, assumed, variables, onSelect, onConnect, onPlace, onPlaceLatent, onRemove, onDone }: Props) {
  const { model, act } = useApp();
  // Where variables are while they are dragged, until the engine has their new places.
  const [moved, setMoved] = useState<Places>({});
  const [start, setStart] = useState<string | null>(null);
  const [zoom, setZoom] = useState<number | null>(null);
  const [picking, setPicking] = useState<[number, number] | null>(null);
  const [room, setRoom] = useState({ w: 800, h: 500 });
  const svg = useRef<SVGSVGElement>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const drag = useRef<{ names: string[]; from: Places; x: number; y: number; to: Places | null } | null>(null);
  // The click that ends a drag is not a click on the paper.
  const dragged = useRef(false);
  const nudge = useRef<number>(0);

  const nodes = useMemo(() => model.diagram.nodes.map((n) => (moved[n.name] ? { ...n, x: moved[n.name][0], y: moved[n.name][1] } : n)), [model.diagram.nodes, moved]);
  const edges = model.diagram.edges;
  // A covariance fixed at 0 is shown the way figures show it, by no arrow, except while it is the one selected.
  const isOn = (e: DEdge) => !!selected && 'edge' in selected && sameEdge(selected.edge, e);
  const drawn = edges.filter((e) => !isAbsent(e) || isOn(e));
  const absent = edges.length - drawn.length;
  const node = (name: string) => nodes.find((n) => n.name === name);
  useEffect(() => {
    if (!drag.current) setMoved({});
  }, [model.diagram]);
  useEffect(() => setStart(null), [tool]);

  useLayoutEffect(() => {
    const el = scroll.current;
    if (!el) return;
    const o = new ResizeObserver(() => setRoom({ w: el.clientWidth, h: el.clientHeight }));
    o.observe(el);
    return () => o.disconnect();
  }, []);

  // The paper: around everything drawn, and at least the size of the window. It keeps still during a drag.
  const box = useMemo(() => bounds(nodes), [nodes]);
  // Every line, and the covariances that are there by default.
  const shown = useMemo(() => {
    const own = drawn.map((edge) => ({ edge, label: edgeLabel(edge, edges, model.options.std_lv), assumed: false }));
    const more = assumed.map(([from, to]) => ({ edge: { from, to, kind: 'covariance' as const }, label: '', assumed: true })).filter((m) => !edges.some((e) => sameEdge(e, m.edge)));
    const lines = [...own, ...more];
    return routes(nodes, lines).flatMap((route, k) => (route ? [{ ...lines[k], route }] : []));
  }, [nodes, edges, selected, assumed, model.options.std_lv]);
  const paperNow = useMemo(() => {
    // Curves of covariances reach outside the variables.
    const reach = shown.filter((l) => l.route.bend).map((l) => l.route);
    const xs = reach.map((r) => (r.from[0] + 2 * r.bend![0] + r.to[0]) / 4);
    const ys = reach.map((r) => (r.from[1] + 2 * r.bend![1] + r.to[1]) / 4);
    const x0 = Math.min(box.x0, ...xs) - MARGIN;
    const y0 = Math.min(box.y0, ...ys) - MARGIN;
    return { x: x0, y: y0, w: Math.max(box.x1, ...xs) + MARGIN - x0, h: Math.max(box.y1, ...ys) + MARGIN - y0 };
  }, [shown, box]);
  // The view stays as it is while everything drawn is inside it, so that nothing jumps when a variable is added or moved.
  const [refit, setRefit] = useState(0);
  const view = useRef<{ key: string; scale: number; x: number; y: number; w: number; h: number } | null>(null);
  const key = [refit, zoom, room.w, room.h].join();
  const seen = view.current;
  const slack = MARGIN - 15;
  const inside = seen && paperNow.x + slack >= seen.x && paperNow.y + slack >= seen.y && paperNow.x + paperNow.w - slack <= seen.x + seen.w && paperNow.y + paperNow.h - slack <= seen.y + seen.h;
  if (!seen || (!drag.current && (seen.key !== key || !inside))) {
    const scale = zoom ?? Math.min(1.25, room.w / paperNow.w, room.h / paperNow.h);
    const w = Math.max(paperNow.w, room.w / scale);
    const h = Math.max(paperNow.h, room.h / scale);
    view.current = { key, scale, x: paperNow.x - (w - paperNow.w) / 2, y: paperNow.y - (h - paperNow.h) / 2, w, h };
  }
  const paper = view.current!;
  const scale = paper.scale;

  const at = useCallback((cx: number, cy: number): [number, number] => {
    const m = svg.current?.getScreenCTM();
    if (!m) return [cx, cy];
    const p = new DOMPoint(cx, cy).matrixTransform(m.inverse());
    return [Math.round(p.x), Math.round(p.y)];
  }, []);

  const settle = (places: Places) => void act('move', { id: model.id, places });

  const pick = (n: DNode) => {
    if (tool !== 'path' && tool !== 'covariance') return onSelect({ node: n.name });
    if (!start) return setStart(n.name);
    const a = node(start);
    setStart(null);
    if (a && a.name !== n.name) onConnect(a, n);
  };

  const onPaper = (e: React.MouseEvent) => {
    if (dragged.current) return void (dragged.current = false);
    if (e.target !== e.currentTarget && !(e.target as Element).classList.contains('paper')) return;
    const p = at(e.clientX, e.clientY);
    if (tool === 'latent') onPlaceLatent(p);
    else if (tool === 'observed') setPicking(p);
    else {
      onSelect(null);
      setStart(null);
    }
  };

  const nodeKey = (e: React.KeyboardEvent, n: DNode) => {
    const step = e.shiftKey ? 50 : 10;
    const by = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key];
    if (by && !e.ctrlKey && !e.metaKey) {
      e.preventDefault();
      const next: Places = { ...moved, [n.name]: [n.x + by[0], n.y + by[1]] };
      setMoved(next);
      // A run of key presses is one move, and one step to undo.
      clearTimeout(nudge.current);
      nudge.current = window.setTimeout(() => settle(next), 500);
    } else if (e.key === 'Delete' || e.key === 'Backspace') (e.preventDefault(), onRemove({ node: n.name }));
    else if (e.key === 'Enter' || e.key === ' ') (e.preventDefault(), pick(n));
    else if (e.key === 'Escape') (setStart(null), onDone());
  };

  const unused = variables.filter((v) => !node(v));
  const zoomBy = (f: number) => setZoom(Math.min(3, Math.max(0.2, scale * f)));

  return (
    <div className="canvas">
      <div className="paperbox" ref={scroll}>
        <svg
          ref={svg}
          className={`tool-${tool}`}
          role="group"
          aria-label="Path diagram"
          viewBox={`${paper.x} ${paper.y} ${paper.w} ${paper.h}`}
          width={paper.w * scale}
          height={paper.h * scale}
          onClick={onPaper}
          onPointerDownCapture={() => (dragged.current = false)}
          onPointerMove={(e) => {
            const d = drag.current;
            if (!d) return;
            const [x, y] = at(e.clientX, e.clientY);
            if (!d.to) {
              if (Math.hypot(x - d.x, y - d.y) < 4) return;
              dragged.current = true;
              e.currentTarget.setPointerCapture(e.pointerId);
            }
            d.to = Object.fromEntries(d.names.map((n) => [n, [d.from[n][0] + x - d.x, d.from[n][1] + y - d.y]]));
            setMoved(d.to);
          }}
          onPointerUp={() => {
            const d = drag.current;
            drag.current = null;
            if (d?.to) settle(d.to);
          }}
          onDragOver={(e) => e.preventDefault()}
          onDrop={(e) => {
            e.preventDefault();
            const name = e.dataTransfer.getData('text/plain');
            if (variables.includes(name)) void onPlace(name, 'observed', at(e.clientX, e.clientY));
          }}
        >
          <defs>
            {['arrow', 'arrow-on', 'arrow-soft'].map((id) => (
              <marker key={id} id={id} className={id} viewBox="0 0 10 10" refX="10" refY="5" markerWidth="9" markerHeight="9" markerUnits="userSpaceOnUse" orient="auto-start-reverse">
                <path d="M0,0 L10,5 L0,10 z" />
              </marker>
            ))}
          </defs>
          <rect className="paper" x={paper.x} y={paper.y} width={paper.w} height={paper.h} />
          {shown.map(({ edge, label, assumed, route }) =>
            assumed ? (
              <path key={`${paramName(edge)} by default`} className="assumed" d={pathOf(route)} markerStart="url(#arrow-soft)" markerEnd="url(#arrow-soft)">
                <title>{`${edge.from} and ${edge.to} covary by default`}</title>
              </path>
            ) : (
              <Arrow key={paramName(edge)} e={edge} d={pathOf(route)} label={label} on={isOn(edge)} onSelect={() => onSelect({ edge })} onRemove={() => onRemove({ edge })} />
            ),
          )}
          {/* After every line, so that none is drawn over a label. The arrow itself is what the keyboard reaches. */}
          {shown.map(({ edge, label, route }) => label && <Label key={paramName(edge)} text={label} at={route.label} onSelect={() => onSelect({ edge })} />)}
          {nodes.map((n) => {
            const s = size(n);
            const on = start === n.name || (!!selected && 'node' in selected && selected.node === n.name);
            const unknown = n.kind === 'observed' && variables.length > 0 && !variables.includes(n.name);
            return (
              <g
                key={n.name}
                className={`node ${n.kind}${on ? ' on' : ''}${unknown ? ' unknown' : ''}`}
                tabIndex={0}
                role="button"
                aria-pressed={on}
                aria-label={`${n.name}, ${n.kind === 'observed' ? 'observed' : 'latent'} variable${unknown ? ', not in the data' : ''}`}
                onPointerDown={(e) => {
                  if (tool !== 'select' || e.button !== 0) return;
                  const [x, y] = at(e.clientX, e.clientY);
                  const along = e.shiftKey ? edges.filter((x) => x.kind === 'loading' && x.from === n.name).map((x) => x.to) : [];
                  const names = [n.name, ...along];
                  drag.current = { names, from: Object.fromEntries(names.map((m) => [m, [node(m)!.x, node(m)!.y]])), x, y, to: null };
                }}
                onClick={(e) => (e.stopPropagation(), pick(n))}
                onKeyDown={(e) => nodeKey(e, n)}
              >
                {n.kind === 'observed' ? <rect x={n.x - s.w / 2} y={n.y - s.h / 2} width={s.w} height={s.h} /> : n.kind === 'latent' ? <ellipse cx={n.x} cy={n.y} rx={s.w / 2} ry={s.h / 2} /> : <polygon points={[[-2, 0], [-1, -2], [1, -2], [2, 0], [1, 2], [-1, 2]].map(([p, q]) => `${n.x + (p * s.w) / 4},${n.y + (q * s.h) / 4}`).join(' ')} />}
                <text x={n.x} y={n.y + 4.5}>
                  {n.name}
                </text>
              </g>
            );
          })}
        </svg>
        {!nodes.length && (
          <div className="invite">
            <p>
              <b>Draw your model</b>
            </p>
            <p>Add a latent variable, bring in the variables that measure it, and join them with paths. Or type the model in Syntax.</p>
            <button type="button" className="btn primary" onClick={() => onPlaceLatent()}>
              Add a latent variable
            </button>
          </div>
        )}
      </div>
      <div className="canvasfoot">
        <span aria-live="polite">{start ? `From ${start}: now choose the other end.` : absent ? `${absent === 1 ? 'One covariance is' : `${absent} covariances are`} fixed at 0 and not drawn. See List of paths.` : hint}</span>
        <span className="space" />
        <button type="button" className="btn" onClick={async () => (await act('auto_layout', { id: model.id }), setRefit((k) => k + 1))} disabled={!nodes.length}>
          Arrange
        </button>
        <button type="button" className="btn" aria-label="Smaller" onClick={() => zoomBy(1 / 1.2)}>
          −
        </button>
        <button type="button" className="btn percent" title="Show the whole diagram" onClick={() => (setZoom(null), setRefit((k) => k + 1))}>
          {Math.round(scale * 100)}%
        </button>
        <button type="button" className="btn" aria-label="Larger" onClick={() => zoomBy(1.2)}>
          +
        </button>
      </div>
      {picking && (
        <PickVariable
          names={unused}
          onClose={() => setPicking(null)}
          onPick={(name) => {
            void onPlace(name, 'observed', picking);
            setPicking(null);
          }}
        />
      )}
    </div>
  );
}

function Label({ text, at: [x, y], onSelect }: { text: string; at: Route['label']; onSelect: () => void }) {
  const { w, h } = labelSize(text);
  return (
    <g className="edgelabel" aria-hidden="true" onClick={(e) => (e.stopPropagation(), onSelect())}>
      <rect x={x - w / 2} y={y - h / 2} width={w} height={h} />
      <text x={x} y={y + 4.5}>
        {text}
      </text>
    </g>
  );
}

function Arrow({ e, d, label, on, onSelect, onRemove }: { e: DEdge; d: string; label: string; on: boolean; onSelect: () => void; onRemove: () => void }) {
  const end = `url(#${on ? 'arrow-on' : 'arrow'})`;
  return (
    <g
      className={`edge${on ? ' on' : ''}`}
      tabIndex={0}
      role="button"
      aria-pressed={on}
      aria-label={`${inWords(e)}${label ? `, ${label}` : ''}`}
      onClick={(x) => (x.stopPropagation(), onSelect())}
      onKeyDown={(x) => {
        if (x.key === 'Enter' || x.key === ' ') (x.preventDefault(), onSelect());
        else if (x.key === 'Delete' || x.key === 'Backspace') (x.preventDefault(), onRemove());
      }}
    >
      <path d={d} className="hit" />
      <path d={d} className="line" markerEnd={end} markerStart={e.kind === 'covariance' ? end : undefined} />
    </g>
  );
}

function PickVariable({ names, onPick, onClose }: { names: string[]; onPick: (name: string) => void; onClose: () => void }) {
  const [name, setName] = useState('');
  return (
    <Modal
      title="Add a variable"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" disabled={!name} onClick={() => onPick(name)}>
            Add
          </button>
        </>
      }
    >
      {names.length ? (
        <label className="field">
          Variable
          <select className="input" data-autofocus size={Math.min(12, Math.max(4, names.length))} value={name} onChange={(e) => setName(e.target.value)} onDoubleClick={() => name && onPick(name)}>
            {names.map((n) => (
              <option key={n}>{n}</option>
            ))}
          </select>
        </label>
      ) : (
        <p>There is no other variable to add. Open data first, or type the name in Syntax or List of paths.</p>
      )}
    </Modal>
  );
}
