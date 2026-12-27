import { useState } from 'react';
import { useApp } from '../context';
import type { Options } from '../types';
import { OrdinalDialog } from './DataDialogs';
import { EqualDialog, equalWords, GroupSelect } from './Groups';
import { Modal } from './Modal';

/** How the model is estimated: the choices most people make here, the rest in a dialog. */
export function MethodPanel() {
  const { model, state, act } = useApp();
  const [open, setOpen] = useState<'more' | 'ordinal' | 'equal' | null>(null);
  const close = () => setOpen(null);
  const o = model.options;
  const set = (x: Partial<Options>) => act('set_options', { id: model.id, options: { ...o, ...x } });
  const matrix = state.data?.kind === 'matrix';
  const wlsmv = o.estimator === 'wlsmv';
  return (
    <section data-help="methods">
      <h2 className="second">Method</h2>
      <label className="field">
        Estimation
        <select className="input" value={o.estimator} onChange={(e) => set({ estimator: e.target.value as Options['estimator'], ...(e.target.value === 'mlm' || e.target.value === 'wlsmv' ? { missing: 'listwise' as const } : {}), ...(e.target.value === 'wlsmv' ? { bootstrap: 0, growth: false } : {}) })}>
          <option value="ml">Maximum likelihood (ML)</option>
          <option value="mlr" disabled={matrix}>
            Robust, for non-normal data (MLR)
          </option>
          <option value="mlm" disabled={matrix}>
            Robust, Satorra-Bentler (MLM)
          </option>
          <option value="wlsmv" disabled={matrix}>
            For ordinal variables (WLSMV)
          </option>
        </select>
      </label>
      <label className="tick">
        <input type="checkbox" checked={o.missing === 'fiml'} disabled={matrix || o.estimator === 'mlm' || wlsmv} onChange={(e) => set({ missing: e.target.checked ? 'fiml' : 'listwise' })} /> Use cases with missing values (full information)
      </label>
      {wlsmv && state.data?.kind === 'cases' && (
        <button type="button" className="btn" onClick={() => setOpen('ordinal')}>
          Ordinal variables…
        </button>
      )}
      <div data-help="groups">
        <GroupSelect />
        {o.group && (
          <>
            <p className="small">
              Held equal: {equalWords(o.group_equal)}
              {o.group_equal.length > 0 && o.group_partial.length > 0 && `, except ${o.group_partial.join(', ')}`}
            </p>
            <button type="button" className="btn" onClick={() => setOpen('equal')}>
              What is held equal…
            </button>
          </>
        )}
      </div>
      <button type="button" className="btn" onClick={() => setOpen('more')}>
        More settings…
      </button>
      {open === 'ordinal' && state.data && <OrdinalDialog data={state.data} onClose={close} />}
      {open === 'equal' && <EqualDialog onClose={close} />}
      {open === 'more' && (
        <Settings
          options={o}
          matrix={matrix}
          onClose={close}
          onSet={async (x) => {
            if (await set(x)) close();
          }}
        />
      )}
    </section>
  );
}

function Settings({ options, matrix, onSet, onClose }: { options: Options; matrix: boolean; onSet: (o: Options) => void; onClose: () => void }) {
  const [o, setO] = useState(options);
  const [boot, setBoot] = useState(String(options.bootstrap || 5000));
  const [draws, setDraws] = useState(String(options.monte_carlo || 20000));
  const [seed, setSeed] = useState(String(options.seed));
  const [how, setHow] = useState<'none' | 'mc' | 'boot'>(options.bootstrap ? 'boot' : options.monte_carlo ? 'mc' : 'none');
  const whole = (s: string) => Number(s.replace(/[,\s]/g, ''));
  const problem =
    how === 'boot' && !(Number.isInteger(whole(boot)) && whole(boot) >= 100 && whole(boot) <= 100000)
      ? 'Use between 100 and 100,000 bootstrap samples.'
      : how === 'mc' && !(Number.isInteger(whole(draws)) && whole(draws) >= 1000 && whole(draws) <= 1000000)
        ? 'Use between 1,000 and 1,000,000 draws.'
        : !(Number.isSafeInteger(whole(seed)) && whole(seed) >= 0)
          ? 'The seed is a whole number.'
          : null;
  const done = () => onSet({ ...o, bootstrap: how === 'boot' ? whole(boot) : 0, monte_carlo: how === 'mc' ? whole(draws) : 0, seed: whole(seed) });
  const wlsmv = options.estimator === 'wlsmv';
  const tick = (key: 'std_lv' | 'meanstructure' | 'growth' | 'bias_corrected', label: string, hint: string, disabled = false) => (
    <label className="tick">
      <input type="checkbox" disabled={disabled} checked={o[key]} onChange={(e) => setO({ ...o, [key]: e.target.checked })} />
      <span>
        {label}
        <span className="hint">{hint}</span>
      </span>
    </label>
  );
  return (
    <Modal
      title="Estimation settings"
      width={600}
      onClose={onClose}
      footer={
        <>
          <button type="button" className="btn" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="btn primary" disabled={!!problem} onClick={done}>
            Use these settings
          </button>
        </>
      }
    >
      <fieldset className="choices">
        <legend>The model</legend>
        {tick('std_lv', 'Give latent variables a variance of 1', 'Instead of fixing each first loading at 1.')}
        {tick('meanstructure', 'Estimate means and intercepts', matrix ? 'Needs the means to be entered with the matrix.' : wlsmv ? 'WLSMV has thresholds instead.' : 'Always done with full information or groups.', wlsmv)}
        {tick('growth', 'Latent growth model', 'Observed intercepts are fixed at 0 and the means of the latent variables are estimated.', wlsmv)}
      </fieldset>
      <fieldset className="choices">
        <legend>Confidence intervals of indirect effects</legend>
        <label>
          <input type="radio" name="how" checked={how === 'mc'} onChange={() => setHow('mc')} /> Monte Carlo (quick), with
          <input className="input short" aria-label="Monte Carlo draws" value={draws} disabled={how !== 'mc'} onChange={(e) => setDraws(e.target.value)} /> draws
        </label>
        <label>
          <input type="radio" name="how" checked={how === 'boot'} disabled={matrix || wlsmv} onChange={() => setHow('boot')} /> Bootstrap, with
          <input className="input short" aria-label="Bootstrap samples" value={boot} disabled={how !== 'boot'} onChange={(e) => setBoot(e.target.value)} /> samples
        </label>
        {how === 'boot' && tick('bias_corrected', 'Bias-corrected intervals', 'Instead of plain percentiles.')}
        <label>
          <input type="radio" name="how" checked={how === 'none'} onChange={() => setHow('none')} /> From their standard errors only
        </label>
        <label className="field side">
          Seed
          <input className="input short" value={seed} onChange={(e) => setSeed(e.target.value)} />
        </label>
        <span className="hint">The same seed gives the same intervals again.</span>
      </fieldset>
      <label className="field side">
        Confidence level
        <select className="input" value={o.level} onChange={(e) => setO({ ...o, level: Number(e.target.value) })}>
          <option value={0.9}>90%</option>
          <option value={0.95}>95%</option>
          <option value={0.99}>99%</option>
        </select>
      </label>
      {problem && <p className="note bad">{problem}</p>}
    </Modal>
  );
}
