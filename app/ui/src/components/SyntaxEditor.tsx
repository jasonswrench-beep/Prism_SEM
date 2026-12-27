import { useEffect, useRef } from 'react';
import { useApp } from '../context';

/** The model as text, with line numbers and the line of a mistake marked. */
export function SyntaxEditor() {
  const { model, draft, type } = useApp();
  const text = draft ?? model.text;
  const gutter = useRef<HTMLDivElement>(null);
  const area = useRef<HTMLTextAreaElement>(null);
  const bad = draft === null ? model.mistake?.line : null;
  useEffect(() => area.current?.focus(), []);
  return (
    <div className="syntax">
      <div className="editor">
        <div className="gutter" aria-hidden="true" ref={gutter}>
          {text.split('\n').map((_, k) => (
            <div key={k} className={bad === k + 1 ? 'bad' : undefined}>
              {k + 1}
            </div>
          ))}
        </div>
        <textarea
          ref={area}
          aria-label="Model syntax"
          aria-invalid={!!model.mistake}
          spellCheck={false}
          autoCapitalize="off"
          wrap="off"
          value={text}
          onChange={(e) => type(e.target.value)}
          onScroll={(e) => {
            if (gutter.current) gutter.current.scrollTop = e.currentTarget.scrollTop;
          }}
        />
      </div>
      <dl className="legend">
        <div>
          <dt>f =~ x1 + x2 + x3</dt>
          <dd>f is measured by x1, x2 and x3</dd>
        </div>
        <div>
          <dt>y ~ a*x + z</dt>
          <dd>x and z predict y; the path from x is called a</dd>
        </div>
        <div>
          <dt>x1 ~~ x2</dt>
          <dd>x1 and x2 covary</dd>
        </div>
        <div>
          <dt>indirect := a*b</dt>
          <dd>works out a new effect from named paths</dd>
        </div>
        <div>
          <dt>x ~~ 0*z</dt>
          <dd>a number fixes a value</dd>
        </div>
        <div>
          <dt># note</dt>
          <dd>a comment</dd>
        </div>
      </dl>
    </div>
  );
}
