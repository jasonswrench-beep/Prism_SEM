import { useEffect, useState } from 'react';
import { useApp } from '../context';
import { inWords, paramName, readModifier, sameEdge, setsScale, writeModifier, type DEdge } from '../diagram';

export type Selection = { node: string } | { edge: DEdge } | null;

interface Props {
  selected: Selection;
  onSelect: (s: Selection) => void;
  onEdit: (e: Record<string, unknown>) => Promise<unknown>;
  onRemove: (s: Selection) => void;
}

export function SelectedPanel(p: Props) {
  const { model } = useApp();
  const s = p.selected;
  if (s && 'edge' in s) {
    const e = model.diagram.edges.find((x) => sameEdge(x, s.edge));
    if (e) return <EdgePanel key={`${paramName(e)}|${e.modifier ?? ''}|${model.options.std_lv}`} edge={e} {...p} />;
  }
  if (s && 'node' in s) return <NodePanel key={s.node} name={s.node} {...p} />;
  return (
    <>
      <h2>Nothing selected</h2>
      <p className="muted small">Select an arrow to name it or fix its value, or a variable to rename or remove it.</p>
    </>
  );
}

function EdgePanel({ edge: e, onSelect, onEdit, onRemove }: Props & { edge: DEdge }) {
  const { model } = useApp();
  const { nodes, edges } = model.diagram;
  const scale = setsScale(e, edges, model.options.std_lv);
  const now = readModifier(e.modifier);
  // The first loading of a factor is fixed at 1 unless the syntax says otherwise.
  const implied = scale && now.value === 'free' && !(e.modifier ?? '').split('*').includes('NA') && !now.other.length;
  const [m, setM] = useState(implied ? { ...now, value: 'fixed' as const, fixed: '1' } : now);
  const put = async (next: typeof m) => {
    setM(next);
    if (next.value === 'fixed' && !Number.isFinite(Number(next.fixed.trim() || 'x'))) return;
    const leaveOut = implied && next.value === 'fixed' && Number(next.fixed) === 1;
    const text = leaveOut ? next.label.trim() || null : writeModifier(next, scale);
    if (text !== (e.modifier ?? null)) await onEdit({ do: 'set_modifier', from: e.from, to: e.to, kind: e.kind, modifier: text });
  };
  const kindOf = (n: string) => nodes.find((x) => x.name === n)?.kind;
  const either = kindOf(e.from) === 'latent' && e.kind !== 'covariance';
  return (
    <>
      <h2>{e.kind === 'covariance' ? 'Selected covariance' : 'Selected path'}</h2>
      <p className="muted small">
        {paramName(e)}
        <br />
        {inWords(e)}
      </p>
      <label className="field side">
        Label
        <input className="input" value={m.label} placeholder="none" onChange={(x) => setM({ ...m, label: x.target.value })} onBlur={() => put(m)} onKeyDown={(x) => x.key === 'Enter' && put(m)} />
      </label>
      <label className="field side">
        Value
        <select className="input" value={m.value} onChange={(x) => put({ ...m, value: x.target.value as 'free' | 'fixed', fixed: m.fixed || '1' })}>
          <option value="free">Free (estimated)</option>
          <option value="fixed">Fixed at</option>
        </select>
      </label>
      {m.value === 'fixed' && (
        <label className="field side">
          Fixed at
          <input className="input" inputMode="decimal" value={m.fixed} onChange={(x) => setM({ ...m, fixed: x.target.value })} onBlur={() => put(m)} onKeyDown={(x) => x.key === 'Enter' && put(m)} />
        </label>
      )}
      {scale && m.value === 'fixed' && <p className="muted small">This loading gives {e.from} its scale.</p>}
      {either && (
        <label className="field side">
          Meaning
          <select
            className="input"
            value={e.kind}
            onChange={async (x) => {
              const kind = x.target.value as DEdge['kind'];
              if (await onEdit({ do: 'set_kind', from: e.from, to: e.to, kind: e.kind, new: kind })) onSelect({ edge: { ...e, kind } });
            }}
          >
            <option value="loading">Measured by</option>
            <option value="regression">Predicts</option>
          </select>
        </label>
      )}
      <p className="muted small">Paths with the same label are held equal. Labels are also used to work out effects.</p>
      <button type="button" className="btn" onClick={() => onRemove({ edge: e })}>
        Remove
      </button>
    </>
  );
}

function NodePanel({ name, onSelect, onEdit, onRemove }: Props & { name: string }) {
  const { model, state } = useApp();
  const n = model.diagram.nodes.find((x) => x.name === name);
  const [value, setValue] = useState(name);
  useEffect(() => setValue(name), [name]);
  if (!n) return null;
  const v = state.data?.variables.find((x) => x.name === name);
  const rename = async () => {
    const to = value.trim();
    if (!to || to === name) return setValue(name);
    if (await onEdit({ do: 'rename', name, new: to })) onSelect({ node: to });
    else setValue(name);
  };
  return (
    <>
      <h2>{n.kind === 'latent' ? 'Selected latent variable' : 'Selected variable'}</h2>
      {n.kind === 'observed' ? (
        <p className="muted small">
          {name}
          {v?.label ? `: ${v.label}` : ''}
          {state.data && !v ? ' is not in the data.' : ''}
        </p>
      ) : null}
      {(n.kind !== 'observed' || (state.data && !v) || !state.data) && (
        <label className="field side">
          Name
          <input className="input" value={value} onChange={(e) => setValue(e.target.value)} onBlur={rename} onKeyDown={(e) => e.key === 'Enter' && rename()} />
        </label>
      )}
      <button type="button" className="btn" onClick={() => onRemove({ node: name })}>
        Remove from the model
      </button>
    </>
  );
}
