// The groups of a multigroup model: which variable makes them, and what is held equal between them.

import { useState } from 'react';
import { useApp } from '../context';
import type { Options } from '../types';
import { Modal } from './Modal';

/** What can be held equal, in the order the steps of invariance take it. */
export const KINDS: { id: string; label: string; short: string; hint: string }[] = [
  { id: 'thresholds', label: 'Thresholds', short: 'thresholds', hint: 'Where the answers of ordinal items are cut (WLSMV only)' },
  { id: 'loadings', label: 'Loadings', short: 'loadings', hint: 'How strongly items relate to their factors' },
  { id: 'intercepts', label: 'Intercepts', short: 'intercepts', hint: 'Where items start. Frees the means of the latent variables' },
  { id: 'residuals', label: 'Residual variances', short: 'residual variances', hint: 'What items have of their own' },
  { id: 'residual.covariances', label: 'Residual covariances', short: 'residual covariances', hint: 'What pairs of items share beyond their factors' },
  { id: 'regressions', label: 'Regressions', short: 'regressions', hint: 'The paths from one variable to another' },
  { id: 'lv.variances', label: 'Latent variances', short: 'latent variances', hint: '' },
  { id: 'lv.covariances', label: 'Latent covariances', short: 'latent covariances', hint: '' },
  { id: 'means', label: 'Latent means', short: 'latent means', hint: '' },
];

export const equalWords = (equal: string[]) => (equal.length ? KINDS.filter((k) => equal.includes(k.id)).map((k) => k.short).join(', ') : 'nothing');

/** The variables that can make groups, and the one that does. */
export function GroupSelect() {
  const { model, state, act } = useApp();
  const o = model.options;
  const inModel = (n: string) => model.diagram.nodes.some((x) => x.name === n && x.kind === 'observed');
  const able = state.data?.kind === 'cases' ? state.data.variables.filter((v) => v.categories !== null && !inModel(v.name)) : [];
  return (
    <label className="field">
      Compare the groups of
      <select className="input" value={o.group ?? ''} disabled={!able.length && !o.group} onChange={(e) => act('set_options', { id: model.id, options: { ...o, group: e.target.value || null } })}>
        <option value="">No groups</option>
        {o.group && !able.some((v) => v.name === o.group) && <option value={o.group}>{o.group}</option>}
        {able.map((v) => (
          <option key={v.name} value={v.name}>
            {v.name} ({v.categories} groups)
          </option>
        ))}
      </select>
    </label>
  );
}

export function EqualDialog({ onClose }: { onClose: () => void }) {
  const { model, act } = useApp();
  const o = model.options;
  const [equal, setEqual] = useState(o.group_equal);
  const [partial, setPartial] = useState(o.group_partial.join('\n'));
  const wlsmv = o.estimator === 'wlsmv';
  const use = async () => {
    const options: Options = { ...o, group_equal: KINDS.map((k) => k.id).filter((k) => equal.includes(k)), group_partial: partial.split('\n').map((l) => l.trim()).filter(Boolean) };
    if (await act('set_options', { id: model.id, options })) onClose();
  };
  return (
    <Modal
      title="Held equal across groups"
      onClose={onClose}
      width={560}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" onClick={use}>
            Use these settings
          </button>
        </>
      }
    >
      <p>The model is estimated in every group at once. What you tick is given one value for all of them; the rest may differ.</p>
      <fieldset className="choices">
        <legend>The same in every group</legend>
        {KINDS.map((k) => (
          <label key={k.id} className="tick">
            <input type="checkbox" checked={equal.includes(k.id)} disabled={k.id === 'thresholds' && !wlsmv && !equal.includes(k.id)} onChange={() => setEqual(equal.includes(k.id) ? equal.filter((x) => x !== k.id) : [...equal, k.id])} />
            <span>
              {k.label}
              {k.hint && <span className="hint">{k.hint}</span>}
            </span>
          </label>
        ))}
      </fieldset>
      <label className="field">
        Except for
        <textarea className="input mono" rows={3} spellCheck={false} value={partial} onChange={(e) => setPartial(e.target.value)} placeholder={'item3 ~1\nfactor =~ item2'} />
        <span className="hint">One to a line, as the results name them: a loading (factor =~ item), an intercept (item ~1), a residual variance (item ~~ item) or a threshold (item | t1).</span>
      </label>
    </Modal>
  );
}
