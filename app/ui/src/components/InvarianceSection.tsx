// Testing measurement invariance, one step after another: what each step asks, whether it holds, what to let differ when
// it doesn't, and what may be compared afterwards.

import { useCallback, useEffect, useState } from 'react';
import { useApp } from '../context';
import { call } from '../bridge';
import { copyRich } from '../files';
import { bare, italics, num, pText, series } from '../format';
import type { Invariance } from '../types';
import { equalWords, GroupSelect } from './Groups';
import { Icon } from './Icon';
import { Checks, Tabled } from './ResultsScreen';

const STEPS: Record<string, { name: string; asks: string; then: string; equal: string[] }> = {
  configural: { name: 'Configural', asks: 'Do the same items measure the same factors in every group? Nothing is held equal yet.', then: 'This model is what the others are compared with.', equal: [] },
  thresholds: { name: 'Thresholds', asks: 'Are the answers cut at the same places, so that “agree” starts at the same point in every group?', then: 'The next steps can then be read.', equal: ['thresholds'] },
  metric: { name: 'Metric', asks: 'Do the items relate to their factors equally strongly?', then: 'Paths and covariances of the factors can then be compared.', equal: ['loadings'] },
  scalar: { name: 'Scalar', asks: 'Do people with the same standing on a factor answer its items the same, whichever group they are in?', then: 'The means of the factors can then be compared.', equal: ['loadings', 'intercepts'] },
  strict: { name: 'Strict', asks: 'Is what the items have of their own equally large?', then: 'Sums of the items can then be compared as well. Comparing the factors doesn’t need it.', equal: ['loadings', 'intercepts', 'residuals'] },
};

const VERDICTS: Record<string, { word: string; ok: boolean; why: string }> = {
  holds: { word: 'Holds', ok: true, why: 'The fit is not clearly worse.' },
  unclear: { word: 'Unclear', ok: false, why: 'The test and the change in CFI disagree. With many cases the test finds differences too small to matter; look at which items differ, and by how much.' },
  fails: { word: 'Does not hold', ok: false, why: 'Both the test and the change in CFI say the fit is worse.' },
};

/** A parameter in words. */
export function inPlainWords(name: string): string {
  let m = /^(\S+) =~ (\S+)$/.exec(name);
  if (m) return `the loading of ${m[2]} on ${m[1]}`;
  m = /^(\S+) ~1$/.exec(name);
  if (m) return `the intercept of ${m[1]}`;
  m = /^(\S+) \| t(\d+)$/.exec(name);
  if (m) return `threshold ${m[2]} of ${m[1]}`;
  m = /^(\S+) ~~ (\S+)$/.exec(name);
  if (m) return m[1] === m[2] ? `the residual variance of ${m[1]}` : `the covariance of ${m[1]} and ${m[2]}`;
  return name;
}

/** What a parameter is one of, as the steps name what they hold equal. */
export function kindOf(name: string): string {
  if (name.includes('=~')) return 'loadings';
  if (name.includes('~1')) return 'intercepts';
  if (name.includes('| t')) return 'thresholds';
  const m = /^(\S+) ~~ (\S+)$/.exec(name);
  return m && m[1] === m[2] ? 'residuals' : '';
}

export function InvarianceSection({ onModel }: { onModel: () => void }) {
  const { state, model, act, say, testInvariance } = useApp();
  const o = model.options;
  const [r, setR] = useState<Invariance | null>(null);
  const [step, setStep] = useState<string | null>(null);
  const [level, setLevel] = useState<string | null>(null);
  const load = useCallback(() => {
    call<Invariance | null>('invariance', { id: model.id }).then(setR, (e: Error) => say(e.message, true));
  }, [model.id, say]);
  useEffect(load, [load, model]);

  /** Lets parameters differ, or holds them equal again, and tests anew. */
  const release = async (partial: string[]) => {
    if (await act('set_options', { id: model.id, options: { ...o, group_partial: partial } })) await testInvariance();
  };
  const copy = async (what: string[]) => {
    try {
      const c = await call<{ html: string; text: string }>('copy', { ids: [model.id], tables: [], invariance: what });
      await copyRich(c.html, c.text);
      say('Copied. Paste it into Word.');
    } catch (e) {
      say((e as Error).message, true);
    }
  };

  const f = r?.bundle.fields ?? {};
  const n = (k: string) => (typeof f[k] === 'number' ? (f[k] as number) : null);
  const failed = r?.bundle.status.state === 'failed' ? r.bundle.status.reason : null;
  const steps = r && !failed ? Array.from({ length: n('steps') ?? 0 }, (_, k) => ({ k: k + 1, id: String(f[`step.${k + 1}.id`]), verdict: f[`step.${k + 1}.verdict`] as string | undefined })) : [];
  const firstBad = steps.find((s) => s.verdict && s.verdict !== 'holds');
  const lastGood = steps[(firstBad ? steps.indexOf(firstBad) : steps.length) - 1];
  const ordinal = n('ordinal') === 1;
  /** What a step holds equal between groups. */
  const equalAt = (id: string) => [...(ordinal && id !== 'configural' ? ['thresholds'] : []), ...STEPS[id].equal.filter((e) => e !== 'thresholds')];

  // The step whose items are looked at: the first that doesn't hold, unless another was chosen.
  const looked = steps.find((s) => s.id === step)?.id ?? firstBad?.id ?? null;
  const candidates = looked
    ? Array.from({ length: n(`release.${looked}.count`) ?? 0 }, (_, k) => {
        const at = `release.${looked}.${k + 1}`;
        return { name: String(f[`${at}.name`]), group: String(f[`${at}.group`]), fresh: n(`${at}.new`) === 1, chisq: n(`${at}.chisq`), p: n(`${at}.p`), epc: n(`${at}.epc`) };
      })
        .filter((c) => c.fresh)
        .slice(0, 6)
    : [];
  const table = (id: string) => r?.bundle.tables.find((t) => t.id === id);
  const use = steps.find((s) => s.id === level) ?? (lastGood && lastGood.id !== 'configural' ? lastGood : steps[1]);

  const makeModel = async () => {
    if (!use) return;
    const copied = await act('copy_model', { id: model.id });
    if (!copied) return;
    const id = copied.model.id;
    // As the steps were estimated: the variance of each factor is 1 in the first group.
    if (await act('set_options', { id, options: { ...copied.model.options, std_lv: true, group_equal: equalAt(use.id) } })) {
      await act('rename_model', { id, name: `${model.name}, ${STEPS[use.id].name.toLowerCase()}` });
      onModel();
      say(`This copy holds ${equalWords(equalAt(use.id))} equal across the groups. Estimate it to see its paths and means.`);
    }
  };

  if (state.data?.kind === 'matrix')
    return (
      <>
        <h2>Invariance across groups</h2>
        <p className="muted">Groups can be compared only with the cases themselves, not with a matrix.</p>
      </>
    );
  return (
    <>
      <div className="row spread">
        <h2>Invariance across groups</h2>
        {steps.length > 0 && (
          <button type="button" className="linklike" onClick={() => copy(['paragraph', 'invariance', 'latent_means'])}>
            Copy for Word
          </button>
        )}
      </div>
      <p>Before groups are compared on something measured by several items, the items should measure it the same way in each. Every step here holds more of the measurement equal and asks whether the model then fits worse.</p>
      <div className="row bottom">
        <GroupSelect />
        <button type="button" className="btn primary" disabled={!o.group} onClick={() => void testInvariance()}>
          {r ? 'Test again' : 'Test invariance'}
        </button>
      </div>
      {o.group_partial.length > 0 && (
        <div className="released">
          <h3>Left free to differ</h3>
          <ul>
            {o.group_partial.map((p) => (
              <li key={p}>
                {inPlainWords(p)}{' '}
                <button type="button" className="linklike" aria-label={`Hold ${inPlainWords(p)} equal again`} onClick={() => void release(o.group_partial.filter((x) => x !== p))}>
                  Hold equal again
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {r?.status === 'stale' && (
        <div className="banner" role="note">
          <Icon name="warn" />
          <span>This test is out of date: the model, the data or the method changed after it was made.</span>
        </div>
      )}
      {failed && <p className="note bad">{failed}</p>}
      {r && steps.length > 0 && (
        <>
          <p className="muted">
            {r.cases} Estimated by {r.method}.
          </p>
          <ol className="steps">
            {steps.map((s) => {
              const about = STEPS[s.id];
              const v = s.verdict ? VERDICTS[s.verdict] : null;
              const at = `step.${s.k}`;
              const free = r.partial.filter((p) => equalAt(s.id).includes(kindOf(p)));
              return (
                <li key={s.id} className={v ? (v.ok ? 'ok' : 'review') : undefined}>
                  <h3>
                    {about.name}
                    {v && (
                      <span className="verdict">
                        <Icon name={v.ok ? 'check' : 'warn'} /> {v.word}
                        {free.length > 0 && `, with ${free.length} left free`}
                      </span>
                    )}
                  </h3>
                  <p>
                    {about.asks} {(!v || v.ok) && about.then}
                  </p>
                  {free.length > 0 && <p>Partial invariance: {series(free.map(inPlainWords))} {free.length === 1 ? 'is' : 'are'} not held equal.</p>}
                  {v ? (
                    <p className="muted">
                      Δχ²({n(`${at}.ddf`)}) = {num(n(`${at}.dchisq`))}, {pText(n(`${at}.p`))}; CFI changes by {bare(n(`${at}.dcfi`), 3)}, RMSEA by {bare(n(`${at}.drmsea`), 3)}. {v.why}
                    </p>
                  ) : (
                    <p className="muted">
                      CFI = {bare(n(`${at}.cfi`), 3)}, RMSEA = {bare(n(`${at}.rmsea`), 3)}.
                    </p>
                  )}
                </li>
              );
            })}
          </ol>
          <Checks items={r.bundle.diagnostics.filter((d) => d.id === 'baseline')} />

          <h2 className="second">Where the groups differ</h2>
          <label className="field inline">
            At the step
            <select className="input" value={looked ?? ''} onChange={(e) => setStep(e.target.value)}>
              {!looked && <option value="">Choose a step</option>}
              {steps.slice(1).map((s) => (
                <option key={s.id} value={s.id}>
                  {STEPS[s.id].name}
                </option>
              ))}
            </select>
          </label>
          {!looked && <p className="muted">Every step holds, so nothing needs to be let go.</p>}
          {candidates.length > 0 && (
            <>
              <p>Each row is one thing this step holds equal, with a test of letting it differ. Let go of one at a time, largest first, where you can say why the groups would differ. Keep at least two items of every factor equal, and say in your report what you let go (Byrne, Shavelson &amp; Muthén, 1989).</p>
              <table className="apa left">
                <thead>
                  <tr>
                    <th scope="col">Held equal</th>
                    <th scope="col">Group</th>
                    <th scope="col">χ²(1)</th>
                    <th scope="col">p</th>
                    <th scope="col">Would move by</th>
                    <th scope="col">
                      <span className="sr">Actions</span>
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {candidates.map((c) => (
                    <tr key={`${c.name}|${c.group}`}>
                      <th scope="row">{inPlainWords(c.name)}</th>
                      <td>{c.group}</td>
                      <td>{num(c.chisq)}</td>
                      <td>{pText(c.p).replace(/^p = /, '').replace(/^p /, '')}</td>
                      <td>{num(c.epc)}</td>
                      <td className="acts">
                        <button type="button" className="linklike" disabled={r.status === 'stale' || o.group_partial.includes(c.name)} aria-label={`Let ${inPlainWords(c.name)} differ and test again`} onClick={() => void release([...o.group_partial, c.name])}>
                          Let it differ
                        </button>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </>
          )}

          {table('invariance') && <Tabled t={table('invariance')!} onCopy={() => copy(['invariance'])} />}
          {table('latent_means') && (
            <Tabled t={table('latent_means')!} onCopy={() => copy(['latent_means'])}>
              <p className="muted small">Each factor has a standard deviation of 1 in the first group, so a mean of −0.50 is half a standard deviation lower there.</p>
            </Tabled>
          )}

          {use && (
            <>
              <h2 className="second">Go on with</h2>
              <p>To see the paths, covariances and means with the measurement held equal, make a copy of the model that does so.</p>
              <div className="row">
                <label className="field inline">
                  Equal
                  <select className="input" value={use.id} onChange={(e) => setLevel(e.target.value)}>
                    {steps.slice(1).map((s) => (
                      <option key={s.id} value={s.id}>
                        {equalWords(equalAt(s.id))}
                      </option>
                    ))}
                  </select>
                </label>
                <button type="button" className="btn" onClick={makeModel}>
                  Make this model
                </button>
              </div>
            </>
          )}

          {r.paragraph && (
            <>
              <div className="row spread">
                <h2 className="second">Results paragraph</h2>
                <button type="button" className="linklike" onClick={() => copy(['paragraph'])}>
                  Copy
                </button>
              </div>
              <p className="paragraph">{italics(r.paragraph).map((p, k) => (p.italic ? <i key={k}>{p.text}</i> : p.text))}</p>
            </>
          )}
          <details>
            <summary>Every test, and how this was worked out</summary>
            <p>{r.bundle.method_note}</p>
            {r.bundle.tables
              .filter((t) => t.id.startsWith('score_'))
              .map((t) => (
                <Tabled key={t.id} t={t} onCopy={() => copy([t.id])} />
              ))}
          </details>
        </>
      )}
    </>
  );
}
