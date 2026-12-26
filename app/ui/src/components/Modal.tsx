import { useId, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Icon } from './Icon';

export function Modal({ title, children, footer, onClose, width = 480 }: { title: string; children: ReactNode; footer: ReactNode; onClose: () => void; width?: number }) {
  const id = useId();
  return createPortal(
    <div className="overlay" onKeyDown={(e) => e.key === 'Escape' && (e.stopPropagation(), onClose())}>
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby={id} style={{ width: `min(${width}px,100%)` }}>
        <header>
          <h2 id={id}>{title}</h2>
          <button type="button" className="iconbtn" aria-label="Close" onClick={onClose}>
            <Icon name="close" />
          </button>
        </header>
        <div className="dbody">{children}</div>
        <footer>{footer}</footer>
      </div>
    </div>,
    document.body,
  );
}

export interface Question {
  title: string;
  text: string;
  /** Buttons from left to right; the last is the main one. */
  answers: { id: string; label: string }[];
  resolve: (answer: string | null) => void;
}

export function QuestionDialog({ q }: { q: Question }) {
  return (
    <Modal
      title={q.title}
      onClose={() => q.resolve(null)}
      footer={
        <>
          <button type="button" className="btn" onClick={() => q.resolve(null)}>
            Cancel
          </button>
          {q.answers.map((a, k) => (
            <button key={a.id} type="button" className={k === q.answers.length - 1 ? 'btn primary' : 'btn'} data-autofocus={k === q.answers.length - 1 || undefined} onClick={() => q.resolve(a.id)}>
              {a.label}
            </button>
          ))}
        </>
      }
    >
      <p>{q.text}</p>
    </Modal>
  );
}

export interface TextQuestion {
  title: string;
  label: string;
  action: string;
  initial: string;
  resolve: (value: string | null) => void;
}

/** One line of text: a name, or in a browser the path of a file. */
export function TextDialog({ q }: { q: TextQuestion }) {
  const [value, setValue] = useState(q.initial);
  const done = () => value.trim() && q.resolve(value.trim());
  return (
    <Modal
      title={q.title}
      onClose={() => q.resolve(null)}
      footer={
        <>
          <button type="button" className="btn" onClick={() => q.resolve(null)}>
            Cancel
          </button>
          <button type="button" className="btn primary" disabled={!value.trim()} onClick={done}>
            {q.action}
          </button>
        </>
      }
    >
      <label className="field">
        {q.label}
        <input className="input" data-autofocus value={value} onFocus={(e) => e.target.select()} onChange={(e) => setValue(e.target.value)} onKeyDown={(e) => e.key === 'Enter' && (e.preventDefault(), done())} />
      </label>
    </Modal>
  );
}
