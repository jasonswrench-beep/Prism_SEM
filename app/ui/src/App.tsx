// The window: the title bar with the project, the three screens, and what they share.

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import logo from './assets/Prism-SEM.svg';
import { AppContext, useApp, type AppApi, type Screen } from './context';
import { call, inTauri, onFileAsked, openedWith } from './bridge';
import { DataScreen, useOpenData } from './components/DataScreen';
import { ExampleDialog } from './components/ExampleDialog';
import { Icon } from './components/Icon';
import { QuestionDialog, TextDialog, type Question, type TextQuestion } from './components/Modal';
import { ModelScreen } from './components/ModelScreen';
import { Progress } from './components/Progress';
import { RecoveryDialog, type Lost } from './components/RecoveryDialog';
import { forgetChoices, openAtSummary, ResultsScreen } from './components/ResultsScreen';
import { plural } from './format';
import { isMac, keys, withCommand } from './keys';
import { HelpPanel, type Trail } from './help/HelpPanel';
import { PROJECT, pickToOpen, pickToSave } from './files';
import type { Answer, ModelView, ProjectState } from './types';

const SCREENS: { id: Screen; label: string }[] = [
  { id: 'data', label: 'Data' },
  { id: 'model', label: 'Model' },
  { id: 'results', label: 'Results' },
];

export function App() {
  const [state, setState] = useState<ProjectState | null>(null);
  const [model, setModel] = useState<ModelView | null>(null);
  const [screen, setScreen] = useState<Screen>('data');
  const [draft, setDraft] = useState<string | null>(null);
  const [message, setMessage] = useState<{ text: string; bad: boolean; key: number } | null>(null);
  const [question, setQuestion] = useState<Question | null>(null);
  const [textQuestion, setTextQuestion] = useState<TextQuestion | null>(null);
  const [lost, setLost] = useState<Lost[]>([]);
  /** Counts the projects opened, so that nothing chosen on the Results screen is carried from one to the next. */
  const [opened, setOpened] = useState(0);
  const [failure, setFailure] = useState<string | null>(null);

  const say = useCallback((text: string, bad = false) => setMessage({ text, bad, key: Date.now() }), []);
  useEffect(() => {
    if (!message || message.bad) return;
    const t = setTimeout(() => setMessage(null), 5000);
    return () => clearTimeout(t);
  }, [message]);

  const ask = useCallback((title: string, text: string, answers: { id: string; label: string }[]) => new Promise<string | null>((done) => setQuestion({ title, text, answers, resolve: (a) => (setQuestion(null), done(a)) })), []);
  const askText = useCallback((title: string, label: string, action: string, initial: string) => new Promise<string | null>((done) => setTextQuestion({ title, label, action, initial, resolve: (v) => (setTextQuestion(null), done(v)) })), []);
  const askPath = useCallback((title: string, action: string, initial: string) => askText(title, 'File path', action, initial), [askText]);

  // Commands go one after another, so their answers arrive in the order they were given. What is being typed goes first.
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const current = useRef(0);
  const typing = useRef<{ id: number; text: string; timer: number } | null>(null);
  const apply = useCallback((a: Answer, follow: boolean) => {
    setState(a.state);
    // A long estimation answers for the model it was started for, which may no longer be the one shown.
    if (follow || a.model.id === current.current) {
      current.current = a.model.id;
      setModel(a.model);
    }
  }, []);
  const send = useCallback(
    (cmd: string, args: Record<string, unknown>) => {
      const run = async (): Promise<Answer | null> => {
        try {
          let a = await call<Answer>(cmd, args);
          // Commands about the data answer with the first model; the one being shown stays.
          if (['open_data', 'open_matrix', 'set_missing', 'set_ordinal', 'undo_data', 'redo_data', 'save_project'].includes(cmd) && current.current && a.model.id !== current.current) a = { ...a, ...(await call<Answer>('model', { id: current.current })) };
          if (['new_project', 'open_project', 'open_example', 'recover'].includes(cmd)) {
            forgetChoices();
            setOpened((n) => n + 1);
          }
          if (cmd === 'delete_model') forgetChoices(args.id as number);
          apply(a, true);
          return a;
        } catch (e) {
          say((e as Error).message, true);
          return null;
        }
      };
      const next = queue.current.then(run);
      queue.current = next;
      return next;
    },
    [apply, say],
  );
  const flush = useCallback(async () => {
    const t = typing.current;
    if (!t) return;
    clearTimeout(t.timer);
    typing.current = null;
    await send('set_text', { id: t.id, text: t.text });
    // More may have been typed meanwhile; that is kept.
    if (!typing.current) setDraft(null);
  }, [send]);
  const type = useCallback(
    (text: string) => {
      setDraft(text);
      if (typing.current) clearTimeout(typing.current.timer);
      typing.current = { id: current.current, text, timer: window.setTimeout(() => void flush(), 350) };
    },
    [flush],
  );
  const act = useCallback(
    async (cmd: string, args: Record<string, unknown> = {}) => {
      setMessage((m) => (m?.bad ? null : m));
      await flush();
      return send(cmd, args);
    },
    [flush, send],
  );

  const choose = useCallback((id: number) => void act('model', { id }), [act]);

  // ---------------------------------------------------------------- the project

  const saveAs = useRef<() => Promise<boolean>>(async () => false);
  const save = useCallback(
    async (elsewhere = false): Promise<boolean> => {
      await flush();
      let path: string | null = null;
      if (elsewhere || !state?.path) {
        path = await pickToSave([PROJECT], 'Save project', state?.name ?? 'Untitled project', askPath);
        if (!path) return false;
      }
      const to = path ? { path } : {};
      let replace = false;
      if (await call<boolean>('changed_on_disk', to).catch(() => false)) {
        const answer = await ask('This project was saved somewhere else', `The file of ${state?.name ?? 'this project'} was changed after you opened it here, perhaps in another Prism SEM window. Replacing it loses those changes. Save under another name to keep both.`, [
          { id: 'replace', label: 'Replace it' },
          { id: 'elsewhere', label: 'Save as…' },
        ]);
        if (answer === 'elsewhere') return saveAs.current();
        if (answer !== 'replace') return false;
        replace = true;
      }
      const a = await act('save_project', { ...to, replace });
      if (a) say(`Saved ${a.state.name}.`);
      return !!a;
    },
    [act, ask, askPath, flush, say, state?.name, state?.path],
  );
  saveAs.current = () => save(true);
  /** Asks what to do with unsaved work. False: stay. */
  const mayLeave = useCallback(async () => {
    await flush();
    const now = await call<Answer>('state');
    if (!now.state.dirty) return true;
    const a = await ask('Save changes first?', `${now.state.name} has changes that have not been saved.`, [
      { id: 'discard', label: "Don't save" },
      { id: 'save', label: 'Save' },
    ]);
    return a === 'discard' || (a === 'save' && (await save()));
  }, [ask, flush, save]);
  const newProject = useCallback(async () => {
    if (!(await mayLeave())) return;
    current.current = 0;
    if (await act('new_project')) setScreen('data');
  }, [act, mayLeave]);
  const openProject = useCallback(
    async (path?: string) => {
      if (!(await mayLeave())) return;
      const p = path ?? (await pickToOpen(PROJECT, 'Open project', askPath));
      if (!p) return;
      if (await call<boolean>('open_elsewhere', { path: p }).catch(() => false)) {
        const name = p.split(/[\\/]/).pop();
        if (!(await ask('This project is already open', `${name} is open in another Prism SEM window. Changes made in one window don’t show in the other, so it is best to go on in that one.`, [{ id: 'open', label: 'Open it here too' }]))) return;
      }
      const before = current.current;
      current.current = 0;
      const a = await act('open_project', { path: p });
      if (a) setScreen(a.state.models.some((m) => m.status !== 'none') ? 'results' : a.state.data ? 'model' : 'data');
      else current.current = before;
    },
    [act, ask, askPath, mayLeave],
  );

  const [example, setExample] = useState<{ id?: string } | null>(null);
  const chooseExample = useCallback((id?: string) => setExample({ id }), []);
  const openExample = useCallback(
    async (id: string, models: boolean) => {
      setExample(null);
      if (!(await mayLeave())) return;
      const before = current.current;
      current.current = 0;
      if (await act('open_example', { id, models })) setScreen(models ? 'model' : 'data');
      else current.current = before;
    },
    [act, mayLeave],
  );

  // ---------------------------------------------------------------- help

  const [help, setHelp] = useState<{ open: boolean; trail: Trail }>({ open: false, trail: [] });
  const helped = useRef<HTMLElement | null>(null);
  /** Opens the page about the place that has the focus, or else about the screen. */
  const showHelp = useCallback(() => {
    const focus = document.activeElement as HTMLElement | null;
    if (focus?.closest('.help')) return;
    helped.current = focus;
    const place = focus?.closest<HTMLElement>('[data-help]') ?? document.querySelector<HTMLElement>('main[data-help]');
    const page = place?.dataset.help ?? 'start';
    setHelp((h) => ({ open: true, trail: h.trail.at(-1) === page ? [...h.trail] : [...h.trail, page] }));
  }, []);
  const closeHelp = useCallback(() => {
    setHelp((h) => ({ ...h, open: false }));
    const back = helped.current;
    (back?.isConnected && back !== document.body ? back : document.getElementById('helpbutton'))?.focus();
  }, []);

  // ---------------------------------------------------------------- starting and closing

  const openFile = useRef(async (_path: string) => {});
  openFile.current = async (path) => {
    if (/\.psem$/i.test(path)) return openProject(path);
    // A data file, from Prism Statistics or File Explorer: a new project with these data, ready to draw on.
    const { state: now } = await call<Answer>('state');
    if (now.data || now.dirty) {
      if (!(await mayLeave())) return;
      current.current = 0;
      if (!(await act('new_project'))) return;
    }
    if (await act('open_data', { path })) setScreen('model');
  };
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    (async () => {
      const first = await call<Answer>('state');
      apply(first, true);
      setLost(await call<Lost[]>('recovery_list'));
      // Opens the file the program was asked to open, once no dialog is in the way.
      const openAsked = async () => {
        while (document.querySelector('[role="dialog"][aria-modal="true"]')) await new Promise((r) => setTimeout(r, 300));
        const path = await openedWith();
        if (path) await openFile.current(path);
      };
      await onFileAsked(() => void openAsked().catch((e: Error) => say(e.message, true)));
      await openAsked();
    })().catch((e: Error) => setFailure(e.message));
  }, [apply, say]);

  const leave = useRef(mayLeave);
  leave.current = mayLeave;
  useEffect(() => {
    if (!inTauri()) return;
    let stop = () => {};
    void import('@tauri-apps/api/window').then(async ({ getCurrentWindow }) => {
      const w = getCurrentWindow();
      stop = await w.onCloseRequested(async (e) => {
        e.preventDefault();
        if (!(await leave.current())) return;
        // Saved, or not wanted: either way no recovery copy stays behind.
        await call('discard_changes');
        await w.destroy();
      });
    });
    return () => stop();
  }, []);

  // ---------------------------------------------------------------- estimating

  const [estimating, setEstimating] = useState<string | null>(null);
  const work = useCallback(
    async (cmd: string, title: string) => {
      await flush();
      if (!model || estimating !== null) return false;
      setMessage(null);
      setEstimating(title);
      try {
        apply(await call<Answer>(cmd, { id: model.id }), false);
        return true;
      } catch (e) {
        say((e as Error).message, true);
        return false;
      } finally {
        setEstimating(null);
      }
    },
    [apply, estimating, flush, model, say],
  );
  const estimate = useCallback(async () => {
    const first = state?.models.find((m) => m.id === model?.id)?.status === 'none';
    if (!(await work('estimate', `Estimating ${model?.name}`))) return;
    openAtSummary(first);
    setScreen('results');
  }, [model?.id, model?.name, state?.models, work]);
  const testInvariance = useCallback(() => work('test_invariance', `Testing invariance of ${model?.name}`), [model?.name, work]);

  const api = useMemo<AppApi | null>(() => (state && model ? { state, model, act, draft, type, say, testInvariance, choose, go: setScreen, ask, askText, askPath, openExample: chooseExample } : null), [state, model, act, draft, type, say, testInvariance, choose, ask, askText, askPath, chooseExample]);

  // ---------------------------------------------------------------- keys

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'F1') {
        e.preventDefault();
        if (!document.querySelector('[role="dialog"][aria-modal="true"]')) showHelp();
        return;
      }
      if (!withCommand(e) || e.altKey || document.querySelector('[role="dialog"][aria-modal="true"]')) return;
      const key = e.key.toLowerCase();
      const act1 = (f: () => unknown) => (e.preventDefault(), void f());
      if (isMac && (key === '?' || key === '/')) act1(showHelp);
      else if (key === 's') act1(() => save(e.shiftKey));
      else if (key === 'o') act1(() => openProject());
      else if (key === 'n') act1(newProject);
      else if (key === 'enter' && screen === 'model') act1(estimate);
      else if ('123'.includes(key)) act1(() => setScreen(SCREENS[Number(key) - 1].id));
      else if ((key === 'z' || key === 'y') && screen === 'model' && model && !(e.target as HTMLElement).closest('input')) act1(() => act(key === 'y' || e.shiftKey ? 'redo' : 'undo', { id: model.id }));
      else if ((key === 'z' || key === 'y') && screen === 'data' && !(e.target as HTMLElement).closest('input')) act1(() => act(key === 'y' || e.shiftKey ? 'redo_data' : 'undo_data'));
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [act, estimate, model, newProject, openProject, save, screen, showHelp]);

  if (failure)
    return (
      <main className="blank" role="alert">
        <h1>Prism SEM could not start</h1>
        <p>{failure}</p>
      </main>
    );
  if (!api || !state || !model) return null;

  return (
    <AppContext value={api}>
      <div className="app">
        <header className="titlebar">
          <img src={logo} alt="" />
          <b>Prism SEM</b>
          <span className="project">{state.name}</span>
          {state.dirty && <span className="unsaved">Not saved</span>}
          <ProjectMenu onNew={newProject} onOpen={() => openProject()} onSave={() => save()} onExample={() => chooseExample()} onSaveAs={() => save(true)} />
          <button type="button" id="helpbutton" className="barbutton" aria-expanded={help.open} title={keys('F1')} onClick={help.open ? closeHelp : showHelp}>
            Help
          </button>
        </header>
        <nav className="topbar" aria-label="Screens">
          {SCREENS.map((s) => (
            <button key={s.id} type="button" className="screen" aria-current={screen === s.id ? 'page' : undefined} onClick={() => setScreen(s.id)}>
              {s.label}
            </button>
          ))}
          <span className="space" />
          {screen === 'data' && <DataActions />}
          {screen === 'model' && (
            <>
              <button type="button" className="btn" disabled={!model.can_undo} title={keys('Ctrl+Z')} onClick={() => act('undo', { id: model.id })}>
                Undo
              </button>
              <button type="button" className="btn" disabled={!model.can_redo} title={keys('Ctrl+Y')} onClick={() => act('redo', { id: model.id })}>
                Redo
              </button>
              <button type="button" className="btn primary" disabled={estimating !== null} title={keys('Ctrl+Enter')} onClick={estimate}>
                Estimate
              </button>
            </>
          )}
          <span id="topactions" />
        </nav>
        <div className="work">
          <div className="workarea">
            {screen === 'data' && <DataScreen />}
            {screen === 'model' && <ModelScreen key={model.id} />}
            {screen === 'results' && <ResultsScreen key={opened} onEstimate={estimate} />}
          </div>
          {help.open && <HelpPanel trail={help.trail} onTrail={(trail) => setHelp({ open: true, trail })} onExample={chooseExample} onClose={closeHelp} />}
        </div>
        <footer className="statusbar">
          <span>{state.data ? state.data.source : 'No data yet'}</span>
          {state.data && <span>{plural(state.data.cases, 'case')}</span>}
          {state.data && <span>{plural(state.data.variables.length, 'variable')}</span>}
          <span>{plural(state.models.length, 'model')}</span>
        </footer>
        <div className={`toast${message ? ' show' : ''}${message?.bad ? ' bad' : ''}`} role={message?.bad ? 'alert' : 'status'}>
          {message && (
            <>
              <span>{message.text}</span>
              <button type="button" className="iconbtn" aria-label="Dismiss" onClick={() => setMessage(null)}>
                <Icon name="close" />
              </button>
            </>
          )}
        </div>
        {estimating !== null && <Progress title={estimating} />}
        {lost.length > 0 && !question && <RecoveryDialog copies={lost} onDone={(rest) => setLost(rest)} />}
        {example && <ExampleDialog first={example.id} onOpen={openExample} onClose={() => setExample(null)} />}
        {question && <QuestionDialog q={question} />}
        {textQuestion && <TextDialog q={textQuestion} />}
      </div>
    </AppContext>
  );
}

function DataActions() {
  const { state, act } = useApp();
  const { openData, enterMatrix } = useOpenData();
  return (
    <>
      {state.data && (
        <>
          <button type="button" className="btn" disabled={!state.can_undo_data} title={keys('Ctrl+Z')} onClick={() => act('undo_data')}>
            Undo
          </button>
          <button type="button" className="btn" disabled={!state.can_redo_data} title={keys('Ctrl+Y')} onClick={() => act('redo_data')}>
            Redo
          </button>
        </>
      )}
      <button type="button" className="btn" onClick={openData}>
        Open data…
      </button>
      <button type="button" className="btn" onClick={enterMatrix}>
        Enter a matrix…
      </button>
    </>
  );
}

function ProjectMenu({ onNew, onOpen, onExample, onSave, onSaveAs }: { onNew: () => void; onOpen: () => void; onExample: () => void; onSave: () => void; onSaveAs: () => void }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const items: [string, string, () => void][] = [
    ['New project', 'Ctrl+N', onNew],
    ['Open project…', 'Ctrl+O', onOpen],
    ['Open an example…', '', onExample],
    ['Save', 'Ctrl+S', onSave],
    ['Save as…', 'Ctrl+Shift+S', onSaveAs],
  ];
  const focus = (k: number) => box.current?.querySelectorAll<HTMLElement>('[role=menuitem]')[(k + items.length) % items.length]?.focus();
  useEffect(() => {
    if (!open) return;
    focus(0);
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    document.addEventListener('pointerdown', away);
    return () => document.removeEventListener('pointerdown', away);
  }, [open]);
  const close = () => {
    setOpen(false);
    box.current?.querySelector<HTMLElement>('button')?.focus();
  };
  return (
    <div className="menubox" ref={box}>
      <button type="button" className="barbutton" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        Project <Icon name="down" />
      </button>
      {open && (
        <div
          className="menu"
          role="menu"
          aria-label="Project"
          onKeyDown={(e) => {
            const at = [...e.currentTarget.children].indexOf(document.activeElement as Element);
            const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[e.key];
            if (to !== undefined) (e.preventDefault(), focus(to));
            else if (e.key === 'Escape') close();
            else if (e.key === 'Tab') setOpen(false);
          }}
        >
          {items.map(([label, shown, f]) => (
            <button key={label} type="button" role="menuitem" tabIndex={-1} onClick={() => (close(), f())}>
              {label} <kbd>{keys(shown)}</kbd>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

