import { useState } from 'react';
import { useApp } from '../context';
import { edgeLabel, inWords, paramName, type DEdge, type EdgeKind } from '../diagram';

const RELATIONS: { kind: EdgeKind; label: string }[] = [
  { kind: 'loading', label: 'is measured by' },
  { kind: 'regression', label: 'predicts' },
  { kind: 'covariance', label: 'covaries with' },
];

/** The whole model as a table: everything the diagram shows, and a way to draw it without a mouse. */
export function PathList({ variables, onSelect, onAdd, onRemove }: { variables: string[]; onSelect: (e: DEdge) => void; onAdd: (from: string, to: string, kind: EdgeKind) => Promise<unknown>; onRemove: (e: DEdge) => void }) {
  const { model, say } = useApp();
  const { nodes, edges, extras } = model.diagram;
  const names = [...new Set([...nodes.map((n) => n.name), ...variables])];
  const [f, setF] = useState<{ from: string; kind: EdgeKind; to: string }>({ from: '', kind: 'loading', to: '' });
  const add = async () => {
    const from = f.from.trim();
    const to = f.to.trim();
    if (await onAdd(from, to, f.kind)) {
      say(`Added: ${inWords({ from, to, kind: f.kind })}.`);
      setF({ ...f, to: '' });
    }
  };
  return (
    <div className="paths">
      <table className="apa left">
        <thead>
          <tr>
            <th scope="col">From</th>
            <th scope="col">Relation</th>
            <th scope="col">To</th>
            <th scope="col">Label or value</th>
            <th scope="col">
              <span className="sr">Actions</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {edges.map((e) => (
            <tr key={paramName(e)}>
              <th scope="row">{e.from}</th>
              <td>{e.kind === 'composite' ? 'helps form' : RELATIONS.find((r) => r.kind === e.kind)!.label}</td>
              <td>{e.to}</td>
              <td>{edgeLabel(e, edges, model.options.std_lv)}</td>
              <td className="acts">
                <button type="button" className="linklike" aria-label={`Change ${inWords(e)}`} onClick={() => onSelect(e)}>
                  Change
                </button>
                <button type="button" className="linklike" aria-label={`Remove ${inWords(e)}`} onClick={() => onRemove(e)}>
                  Remove
                </button>
              </td>
            </tr>
          ))}
          {!edges.length && (
            <tr>
              <td colSpan={5} className="muted">
                No paths yet.
              </td>
            </tr>
          )}
        </tbody>
      </table>
      {extras.length > 0 && (
        <p className="muted">
          Also in the syntax: <code>{extras.join('; ')}</code>
        </p>
      )}
      <fieldset className="addpath">
        <legend>Add a path</legend>
        <datalist id="names">
          {names.map((n) => (
            <option key={n} value={n} />
          ))}
        </datalist>
        <input className="input" aria-label="From" placeholder="From" list="names" value={f.from} onChange={(e) => setF({ ...f, from: e.target.value })} />
        <select className="input" aria-label="Relation" value={f.kind} onChange={(e) => setF({ ...f, kind: e.target.value as EdgeKind })}>
          {RELATIONS.map((r) => (
            <option key={r.kind} value={r.kind}>
              {r.label}
            </option>
          ))}
        </select>
        <input className="input" aria-label="To" placeholder="To" list="names" value={f.to} onChange={(e) => setF({ ...f, to: e.target.value })} onKeyDown={(e) => e.key === 'Enter' && f.from && f.to && void add()} />
        <button type="button" className="btn" disabled={!f.from.trim() || !f.to.trim()} onClick={add}>
          Add
        </button>
      </fieldset>
      <p className="muted small">A name that isn’t in your data becomes a latent variable when something measures it.</p>
    </div>
  );
}
